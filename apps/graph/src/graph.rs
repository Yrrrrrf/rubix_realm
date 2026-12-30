//! IDs index the immutable dataset. Filtering never renumbers nodes.
use std::collections::VecDeque;

pub type Id = usize;
pub const GROUPS: [&str; 6] = [
    "Language",
    "Interface",
    "Graphics",
    "Mathematics",
    "Networks",
    "Puzzle",
];
const TOPICS: [[&str; 9]; 6] = [
    [
        "Rust",
        "Ownership",
        "Traits",
        "Cargo",
        "Lifetimes",
        "Generics",
        "Iterators",
        "Enums",
        "Concurrency",
    ],
    [
        "GPUI",
        "Window",
        "Entity",
        "Context",
        "Focus",
        "Actions",
        "Rendering",
        "Tasks",
        "SDK",
    ],
    [
        "Canvas",
        "Camera",
        "Bézier",
        "Projection",
        "Zoom",
        "Clipping",
        "Viewport",
        "Control points",
        "Paths",
    ],
    [
        "Geometry",
        "Vectors",
        "Matrices",
        "Rotations",
        "Tangents",
        "Calculus",
        "Distance",
        "Interpolation",
        "Transforms",
    ],
    [
        "Graph",
        "Nodes",
        "Links",
        "Traversal",
        "Neighbors",
        "Springs",
        "Layout",
        "Repulsion",
        "Simulation",
    ],
    [
        "Rubik", "CFOP", "Cross", "F2L", "OLL", "PLL", "Notation", "Playback", "Cubies",
    ],
];

pub struct Node {
    pub label: String,
    pub path: Option<String>,
    pub group: usize,
    pub incoming: Vec<Id>,
    pub outgoing: Vec<Id>,
}

impl Node {
    pub fn neighbors(&self) -> impl Iterator<Item = Id> + '_ {
        self.incoming.iter().chain(&self.outgoing).copied()
    }
    pub fn degree(&self) -> usize {
        self.incoming.len() + self.outgoing.len()
    }
}

pub struct Graph {
    pub vault: Option<String>,
    pub nodes: Vec<Node>,
    pub edges: Vec<(Id, Id)>,
}

impl Graph {
    pub fn demo() -> Self {
        let mut nodes = Vec::new();
        let mut edges = Vec::new();
        for (group, topics) in TOPICS.iter().enumerate() {
            let hub = nodes.len();
            for &label in topics {
                if nodes.len() != hub {
                    edges.push((nodes.len(), hub));
                }
                nodes.push(Node {
                    label: label.into(),
                    path: None,
                    group,
                    incoming: vec![],
                    outgoing: vec![],
                });
            }
        }
        let id = |name: &str| {
            nodes
                .iter()
                .position(|n| n.label == name)
                .expect("demo node")
        };
        for (source, target) in [
            ("Ownership", "Lifetimes"),
            ("Generics", "Traits"),
            ("Iterators", "Traits"),
            ("GPUI", "Rust"),
            ("SDK", "Cargo"),
            ("Tasks", "Concurrency"),
            ("Entity", "Context"),
            ("Window", "Focus"),
            ("Focus", "Actions"),
            ("Rendering", "Window"),
            ("Canvas", "GPUI"),
            ("Viewport", "Camera"),
            ("Viewport", "Clipping"),
            ("Camera", "Projection"),
            ("Zoom", "Camera"),
            ("Bézier", "Control points"),
            ("Bézier", "Paths"),
            ("Paths", "Rendering"),
            ("Projection", "Matrices"),
            ("Bézier", "Tangents"),
            ("Control points", "Interpolation"),
            ("Tangents", "Calculus"),
            ("Transforms", "Matrices"),
            ("Rotations", "Transforms"),
            ("Distance", "Vectors"),
            ("Graph", "Canvas"),
            ("Graph", "GPUI"),
            ("Links", "Nodes"),
            ("Neighbors", "Links"),
            ("Traversal", "Neighbors"),
            ("Layout", "Simulation"),
            ("Simulation", "Springs"),
            ("Simulation", "Repulsion"),
            ("Springs", "Distance"),
            ("Repulsion", "Vectors"),
            ("Rubik", "Rust"),
            ("Rubik", "Rotations"),
            ("Cubies", "Matrices"),
            ("Playback", "Notation"),
            ("CFOP", "Cross"),
            ("Cross", "F2L"),
            ("F2L", "OLL"),
            ("OLL", "PLL"),
            ("CFOP", "Traversal"),
        ] {
            edges.push((id(source), id(target)));
        }
        for &(a, b) in &edges {
            nodes[a].outgoing.push(b);
            nodes[b].incoming.push(a);
        }
        Self {
            nodes,
            edges,
            vault: None,
        }
    }

    pub fn neighborhood(&self, root: Id, depth: usize) -> Vec<bool> {
        let mut seen = vec![false; self.nodes.len()];
        seen[root] = true;
        let mut queue = VecDeque::from([(root, 0)]);
        while let Some((id, d)) = queue.pop_front() {
            if d == depth {
                continue;
            }
            for next in self.nodes[id].neighbors() {
                if !seen[next] {
                    seen[next] = true;
                    queue.push_back((next, d + 1));
                }
            }
        }
        seen
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn neighborhood_includes_both_directions_and_stops_at_depth() {
        let g = Graph::demo();
        let id = |s: &str| g.nodes.iter().position(|n| n.label == s).unwrap();
        let one = g.neighborhood(id("Canvas"), 1);
        assert!(one[id("GPUI")] && one[id("Graph")] && !one[id("Rust")]);
        assert!(g.neighborhood(id("Canvas"), 2)[id("Rust")]);
        assert_eq!(
            g.nodes.iter().map(Node::degree).sum::<usize>(),
            2 * g.edges.len()
        );
    }
}
