//! Read-only, one-shot Markdown index. Links only address indexed files.
use crate::graph::{GROUPS, Graph, Id, Node};
use percent_encoding::percent_decode_str;
use pulldown_cmark::{Event, LinkType, Options, Parser, Tag};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};
use walkdir::WalkDir;

const LIMIT: usize = 512;
const TOO_LARGE: &str = "This graph exceeds 512 nodes. Open a smaller folder.";

fn links(text: &str) -> impl Iterator<Item = (String, bool)> + '_ {
    Parser::new_ext(text, Options::ENABLE_WIKILINKS).filter_map(|event| {
        let (kind, url) = match event {
            Event::Start(
                Tag::Link {
                    link_type,
                    dest_url,
                    ..
                }
                | Tag::Image {
                    link_type,
                    dest_url,
                    ..
                },
            ) => (link_type, dest_url),
            _ => return None,
        };
        let wiki = matches!(kind, LinkType::WikiLink { .. });
        let name = url.split('#').next()?.trim();
        if name.is_empty() || name.contains(':') || name.starts_with("//") {
            return None;
        }
        let decoded = percent_decode_str(name).decode_utf8().ok()?;
        let is_md = decoded.to_ascii_lowercase().ends_with(".md");
        if !wiki && !is_md {
            return None;
        }
        let name = if is_md {
            &decoded[..decoded.len() - 3]
        } else {
            &decoded
        };
        (!name.is_empty() && !name.contains(['\r', '\n'])).then(|| (name.to_owned(), wiki))
    })
}

fn relative(source: &str, target: &str) -> Option<String> {
    let mut parts: Vec<_> = source.split('/').collect();
    parts.pop();
    if target.starts_with('/') {
        parts.clear();
    }
    for part in target.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

pub fn load(root: &Path) -> Result<Graph, String> {
    let mut files = Vec::new();
    let mut bytes = 0;
    let entries = WalkDir::new(root)
        .sort_by_file_name()
        .into_iter()
        .filter_entry(|e| {
            let name = e.file_name().to_string_lossy();
            e.depth() == 0
                || (!name.starts_with('.') && !matches!(name.as_ref(), "node_modules" | "target"))
        });
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        if !entry.file_type().is_file()
            || !entry
                .path()
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("md"))
        {
            continue;
        }
        if files.len() >= LIMIT {
            return Err(TOO_LARGE.into());
        }
        bytes += entry.metadata().map_err(|e| e.to_string())?.len();
        if bytes > 32 * 1024 * 1024 {
            return Err("Markdown exceeds 32 MiB. Open a smaller folder.".into());
        }
        let name = entry
            .path()
            .strip_prefix(root)
            .unwrap()
            .with_extension("")
            .to_string_lossy()
            .replace('\\', "/");
        let text = std::fs::read_to_string(entry.path()).map_err(|e| format!("{name}: {e}"))?;
        files.push((name, text));
    }
    index(
        root.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into(),
        files,
    )
}

fn index(title: String, files: Vec<(String, String)>) -> Result<Graph, String> {
    if files.is_empty() {
        return Err("No Markdown notes found.".into());
    }
    let mut graph = Graph {
        vault: Some(title),
        nodes: Vec::new(),
        edges: Vec::new(),
    };
    let mut by_path = HashMap::new();
    let mut by_name: HashMap<&str, Option<Id>> = HashMap::new();
    let mut groups = HashMap::new();
    for (i, (path, _)) in files.iter().enumerate() {
        by_path.insert(path.as_str(), i);
        let (folder, base) = path.rsplit_once('/').unwrap_or(("", path));
        let label = if base == "SKILL" && !folder.is_empty() {
            folder.rsplit('/').next().unwrap()
        } else {
            base
        };
        by_name
            .entry(label)
            .and_modify(|v| *v = None)
            .or_insert(Some(i));
        let next = groups.len() % GROUPS.len();
        let group = *groups
            .entry(folder.split('/').next().unwrap())
            .or_insert(next);
        graph.nodes.push(Node {
            label: label.replace(['\n', '\r'], " "),
            path: Some(format!("{path}.md")),
            group,
            incoming: vec![],
            outgoing: vec![],
        });
    }
    for node in &mut graph.nodes {
        if by_name.get(node.label.as_str()) == Some(&None) {
            node.label = node.path.as_ref().unwrap().replace(['\n', '\r'], " ");
        }
    }
    let mut missing = HashMap::new();
    for (i, (path, text)) in files.iter().enumerate() {
        let mut used = HashSet::new();
        for (target, wiki) in links(text) {
            let Some(local) = relative(path, &target) else {
                continue;
            };
            let resolved = by_path.get(local.as_str()).copied().or_else(|| {
                if !wiki {
                    return None;
                }
                by_path
                    .get(target.as_str())
                    .copied()
                    .or_else(|| by_name.get(target.as_str()).copied().flatten())
            });
            let j = if let Some(id) = resolved {
                id
            } else {
                let name = if wiki && !target.starts_with('.') {
                    target
                } else {
                    local
                };
                *missing.entry(name.clone()).or_insert_with(|| {
                    let id = graph.nodes.len();
                    graph.nodes.push(Node {
                        label: name,
                        path: None,
                        group: graph.nodes[i].group,
                        incoming: vec![],
                        outgoing: vec![],
                    });
                    id
                })
            };
            if graph.nodes.len() > LIMIT {
                return Err(TOO_LARGE.into());
            }
            if j == i || !used.insert(j) {
                continue;
            }
            graph.edges.push((i, j));
            graph.nodes[i].outgoing.push(j);
            graph.nodes[j].incoming.push(i);
        }
    }
    Ok(graph)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn same_folder_wins_and_ambiguous_names_stay_unresolved() {
        let g = index(
            "Notes".into(),
            vec![
                ("A/Start".into(), "[[Index]] [[B/Index]]".into()),
                ("A/Index".into(), String::new()),
                ("B/Index".into(), String::new()),
                ("End".into(), "[[Index]]".into()),
            ],
        )
        .unwrap();
        assert_eq!(g.nodes[0].outgoing, [1, 2]);
        assert_ne!(g.nodes[1].label, g.nodes[2].label);
        assert_eq!(g.nodes[3].outgoing, [4]);
        assert!(g.nodes[4].path.is_none());
    }

    #[test]
    fn resolves_notes_and_preserves_missing_targets() {
        let g=index("Test".into(),vec![
            ("nested/A".into(),"[[B#Title|alias]] [[B]] [[Missing]] [C](../C%20D.md) `[[ignored]]`\n```\n[[example]]\n```".into()),
            ("B".into(),"[[nested/A]] [[Missing]]".into()),("C D".into(),"".into())
        ]).unwrap();
        assert_eq!(g.nodes.len(), 4);
        assert_eq!(g.nodes[3].label, "Missing");
        assert_eq!(g.nodes[3].incoming, [0, 1]);
        assert_eq!(g.nodes[0].outgoing, [1, 3, 2]);
        assert_eq!(g.nodes[0].incoming, [1]);
    }
}
