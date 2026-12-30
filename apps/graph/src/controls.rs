use gpui::{
    ClickEvent, Context, Div, FontWeight, KeyDownEvent, ScrollDelta, ScrollEvent, Window, div,
    prelude::*, rgb,
};
use gwa_canvas::{CanvasHost, viewport};
use gwa_ui::{app_root, dp};

use crate::{
    GraphApp,
    graph::{GROUPS, Id},
    paint::COLORS,
};

const TEXT: u32 = 0xe7ebf6;
const MUTED: u32 = 0x9aa8c2;
fn row() -> Div {
    div().flex().items_center().gap(dp(7.)).flex_wrap()
}
fn caption(label: impl Into<String>) -> Div {
    div()
        .text_size(dp(11.))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(MUTED))
        .child(label.into())
}

fn button(
    id: &'static str,
    label: impl Into<String>,
    action: impl Fn(&mut GraphApp) + 'static,
    cx: &Context<GraphApp>,
) -> impl IntoElement {
    action_button(id, label, move |app, _| action(app), cx)
}

fn action_button(
    id: &'static str,
    label: impl Into<String>,
    action: impl Fn(&mut GraphApp, &mut Context<GraphApp>) + 'static,
    cx: &Context<GraphApp>,
) -> impl IntoElement {
    div()
        .id(id)
        .debug_selector(move || id.into())
        .tab_index(0)
        .px(dp(12.))
        .py(dp(7.))
        .rounded(dp(7.))
        .bg(rgb(0x292f41))
        .text_size(dp(13.))
        .cursor_pointer()
        .hover(|s| s.bg(rgb(0x414965)))
        .focus_visible(|s| s.bg(rgb(0x514688)))
        .child(label.into())
        .on_click(cx.listener(move |app, _: &ClickEvent, window, cx| {
            if matches!(id, "open-folder" | "demo") {
                app.clear_search(window, cx);
            }
            action(app, cx);
            app.focus.focus(window, cx);
            cx.notify();
        }))
}

impl GraphApp {
    fn matches(&self, cx: &Context<Self>) -> Vec<Id> {
        let needle = self.search.read(cx).text().trim().to_lowercase();
        if needle.is_empty() {
            return vec![];
        }
        let mut ids: Vec<_> = self
            .graph
            .nodes
            .iter()
            .enumerate()
            .filter_map(|(i, n)| n.label.to_lowercase().contains(&needle).then_some(i))
            .collect();
        ids.sort_by_key(|&i| {
            !self.graph.nodes[i]
                .label
                .to_lowercase()
                .starts_with(&needle)
        });
        ids
    }
    pub(super) fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search
            .update(cx, |field, cx| field.set_text(String::new(), window, cx));
        self.focus.focus(window, cx);
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let stroke = &event.keystroke;
        let key = stroke.key.as_str();
        if self.search.read(cx).focus_handle().is_focused(window) {
            if self.search.read(cx).composing() {
                return;
            }
            match key {
                "escape" => self.clear_search(window, cx),
                "enter" => {
                    if let Some(&i) = self.matches(cx).first() {
                        self.reveal(i);
                        self.clear_search(window, cx);
                    }
                }
                _ => return,
            }
        } else {
            let m = stroke.modifiers;
            if m.control || m.platform || m.alt || !self.focus.is_focused(window) {
                return;
            }
            match key {
                "/" => self.search.read(cx).focus_handle().focus(window, cx),
                "escape" => {
                    if self.primary_active() {
                        self.primary_end(None);
                    } else if self.local.is_some() {
                        self.global();
                    } else {
                        self.selected = None;
                    }
                }
                "f" => self.fit(),
                "p" => self.toggle_pin(),
                "t" => self.labels = !self.labels,
                "space" => self.paused = !self.paused,
                "r" => {
                    self.revision += 1;
                    self.layout.wake();
                    self.paused = false;
                }
                "l" => {
                    if self.local.is_some() {
                        self.global()
                    } else if let Some(i) = self.selected {
                        self.localize(i, 1)
                    }
                }
                _ => return,
            }
        }
        cx.stop_propagation();
        cx.notify();
    }

    fn link(&self, section: &'static str, i: Id, cx: &Context<Self>) -> impl IntoElement {
        let node = &self.graph.nodes[i];
        div()
            .id((section, i))
            .tab_index(0)
            .flex()
            .items_center()
            .gap(dp(9.))
            .px(dp(6.))
            .py(dp(5.))
            .rounded(dp(5.))
            .cursor_pointer()
            .hover(|s| s.bg(rgb(0x282e40)))
            .focus_visible(|s| s.bg(rgb(0x383e55)))
            .child(
                div()
                    .size(dp(8.))
                    .rounded_full()
                    .bg(rgb(COLORS[node.group])),
            )
            .child(node.label.clone())
            .on_click(cx.listener(move |app, _: &ClickEvent, window, cx| {
                app.reveal(i);
                app.clear_search(window, cx);
                cx.notify();
            }))
    }

    // Only build the visible links, even when a selected hub has hundreds of
    // neighbors and the viewport redraws on every pointer sample.
    fn connections(&self, i: Id, cx: &Context<Self>) -> impl IntoElement {
        let count = self.graph.nodes[i].degree() + 2;
        gpui::uniform_list(
            ("connections", i),
            count,
            cx.processor(move |app, range: std::ops::Range<usize>, _, cx| {
                let node = &app.graph.nodes[i];
                let split = node.incoming.len() + 1;
                range
                    .map(|row| {
                        let (title, links, index) = if row < split {
                            ("INCOMING", &node.incoming, row)
                        } else {
                            ("OUTGOING", &node.outgoing, row - split)
                        };
                        let item = if index == 0 {
                            caption(format!("{title}   {}", links.len()))
                                .mt(dp(8.))
                                .into_any_element()
                        } else {
                            app.link(title, links[index - 1], cx).into_any_element()
                        };
                        div().w_full().h(dp(32.)).overflow_hidden().child(item)
                    })
                    .collect()
            }),
        )
        .w_full()
        .flex_1()
        .min_h_0()
    }

    fn depth_control(&self, cx: &Context<Self>) -> impl IntoElement {
        let depth = self.neighborhood_depth();
        let description = match depth {
            0 => "All nodes",
            1 => "Direct neighbors",
            2 => "Within 2 links",
            _ => "Within 3 links",
        };
        div()
            .id("depth")
            .debug_selector(|| "depth".into())
            .flex()
            .flex_col()
            .gap(dp(6.))
            .flex_none()
            .child(caption("NEIGHBORHOOD DEPTH"))
            .child(div().flex().gap(dp(4.)).children((0..=3).map(|value| {
                div()
                    .id(("hop", value))
                    .debug_selector(move || format!("depth-{value}"))
                    .tab_index(0)
                    .flex_1()
                    .flex()
                    .justify_center()
                    .rounded(dp(6.))
                    .py(dp(5.))
                    .cursor_pointer()
                    .bg(rgb(if depth == value { 0x594b99 } else { 0x292f41 }))
                    .hover(|s| s.bg(rgb(0x514688)))
                    .focus_visible(|s| s.bg(rgb(0x7160bb)))
                    .child(value.to_string())
                    .on_click(cx.listener(move |app, _: &ClickEvent, window, cx| {
                        app.depth_scroll = 0.;
                        app.set_depth(value);
                        app.focus.focus(window, cx);
                        cx.notify();
                    }))
            })))
            .child(
                div()
                    .text_size(dp(12.))
                    .text_color(rgb(MUTED))
                    .child(description),
            )
            .on_scroll(cx.listener(|app, event: &ScrollEvent, _, cx| {
                cx.stop_propagation();
                // Wheel notches change one level. Accumulate fine trackpad motion.
                let delta = match event.delta {
                    ScrollDelta::Lines(d) if d.y != 0. => d.y.signum(),
                    ScrollDelta::Lines(_) => return,
                    ScrollDelta::Pixels(d) => f32::from(d.y) / 40.,
                };
                if app.depth_scroll * delta < 0. {
                    app.depth_scroll = 0.;
                }
                app.depth_scroll += delta;
                if app.depth_scroll.abs() >= 1. {
                    let level = (app.neighborhood_depth() as i32 + app.depth_scroll.signum() as i32)
                        .clamp(0, 3) as usize;
                    app.depth_scroll = 0.;
                    if level != app.neighborhood_depth() {
                        app.set_depth(level);
                        cx.notify();
                    }
                }
            }))
    }

    fn sidebar(&self, cx: &Context<Self>) -> impl IntoElement {
        let mut body = div().id("inspector").flex_1().min_h_0().text_size(dp(13.));
        if !self.search.read(cx).text().trim().is_empty() {
            let ids = self.matches(cx);
            body = body
                .overflow_y_scroll()
                .child(caption(format!("RESULTS   {}", ids.len())))
                .when(ids.is_empty(), |s| s.child("No matching topics"))
                .children(ids.into_iter().map(|i| self.link("topic", i, cx)));
        } else if let Some(i) = self.selected {
            let node = &self.graph.nodes[i];
            body = body
                .flex()
                .flex_col()
                .gap(dp(6.))
                .child(caption(if self.graph.vault.is_some() {
                    node.path.clone().unwrap_or_else(|| "UNRESOLVED".into())
                } else {
                    GROUPS[node.group].to_uppercase()
                }))
                .child(
                    div()
                        .text_size(dp(22.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(COLORS[node.group]))
                        .child(node.label.clone()),
                )
                .child(
                    row()
                        .mt(dp(10.))
                        .child(button(
                            "local",
                            "Local graph",
                            move |a| a.localize(i, 1),
                            cx,
                        ))
                        .child(button(
                            "pin",
                            if self.layout.bodies[i].pinned {
                                "Unpin"
                            } else {
                                "Pin"
                            },
                            Self::toggle_pin,
                            cx,
                        )),
                );
            body = body.child(self.connections(i, cx));
        } else {
            body = body.overflow_y_scroll();
            if self.graph.vault.is_some() {
                let mut hubs: Vec<_> = (0..self.graph.nodes.len()).collect();
                hubs.sort_by_key(|&i| std::cmp::Reverse(self.graph.nodes[i].degree()));
                body = body
                    .child(caption("MOST CONNECTED").mb(dp(8.)))
                    .children(hubs.into_iter().take(8).map(|i| self.link("topic", i, cx)))
                    .child(
                        div()
                            .text_color(rgb(MUTED))
                            .mt(dp(12.))
                            .child("Hollow nodes are unresolved links."),
                    );
            } else {
                body = body.child(caption("EXPLORE BY TOPIC").mb(dp(8.)));
                for (group, name) in GROUPS.iter().enumerate() {
                    let hub = self
                        .graph
                        .nodes
                        .iter()
                        .position(|n| n.group == group)
                        .unwrap();
                    body = body.child(
                        row()
                            .justify_between()
                            .child(self.link("hub", hub, cx))
                            .child(div().text_color(rgb(MUTED)).text_size(dp(11.)).child(*name)),
                    );
                }
            }
            body =
                body.child(caption("NAVIGATION").mt(dp(25.)).mb(dp(10.)))
                    .child(div().text_color(rgb(MUTED)).child(
                        "Select a node to explore its links. Drag it to rearrange the network.",
                    ))
                    .child(
                        div().mt(dp(12.)).text_color(rgb(MUTED)).child(
                            "Drag the background to pan. Pinch or Ctrl/Cmd + scroll to zoom.",
                        ),
                    );
        }
        div()
            .flex()
            .flex_col()
            .gap(dp(18.))
            .w(dp(248.))
            .max_w(gpui::relative(0.38))
            .min_h_0()
            .px(dp(8.))
            .py(dp(6.))
            .child(self.search.clone())
            .when(self.local.is_some() || self.selected.is_some(), |panel| {
                panel.child(self.depth_control(cx))
            })
            .child(body)
    }
}

impl Render for GraphApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.animate(window, cx);
        let links = self
            .graph
            .edges
            .iter()
            .filter(|&&(a, b)| self.visible[a] && self.visible[b])
            .count();
        let status = if self.paused {
            "Paused"
        } else if self.layout.awake() {
            "Running"
        } else {
            "Settled"
        };
        let mut toolbar = row().child(
            div()
                .text_size(dp(22.))
                .font_weight(FontWeight::BOLD)
                .mr(dp(12.))
                .child("Graph"),
        );
        if let Some(local) = &self.local {
            let root = local.root;

            toolbar = toolbar
                .child(button("global", "← Global", Self::global, cx))
                .child(self.graph.nodes[root].label.clone());
        } else {
            toolbar = toolbar.child(caption(
                self.graph
                    .vault
                    .clone()
                    .unwrap_or_else(|| "WORKSPACE".into()),
            ));
        }
        let mut tools = row();
        if self.graph.vault.is_some() {
            tools = tools.child(button(
                "demo",
                "Demo",
                |a| {
                    let graph = crate::graph::Graph::demo();
                    let layout = crate::layout::Layout::new(&graph);
                    a.replace_graph(graph, layout);
                },
                cx,
            ));
        }

        let tools = tools
            .child(action_button(
                "open-folder",
                if self.loading {
                    "Loading…"
                } else {
                    "Open folder"
                },
                Self::open_folder,
                cx,
            ))
            .child(button("fit", "Fit", Self::fit, cx))
            .child(button(
                "labels",
                if self.labels {
                    "Hide labels"
                } else {
                    "Show labels"
                },
                |a| a.labels = !a.labels,
                cx,
            ))
            .child(button(
                "pause",
                if self.paused { "Resume" } else { "Pause" },
                |a| a.paused = !a.paused,
                cx,
            ))
            .child(button(
                "reheat",
                "Reheat",
                |a| {
                    a.paused = false;
                    a.revision += 1;
                    a.layout.wake()
                },
                cx,
            ));
        app_root(&self.focus, cx)
            .on_key_down(cx.listener(Self::key))
            .flex()
            .flex_col()
            .gap(dp(14.))
            .p(dp(18.))
            .bg(rgb(0x191d2a))
            .text_color(rgb(TEXT))
            .text_size(dp(14.))
            .child(row().justify_between().child(toolbar).child(tools))
            .children(
                self.error
                    .clone()
                    .map(|e| div().text_color(rgb(0xffac93)).child(e)),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .gap(dp(12.))
                    .child(viewport::element(self, cx))
                    .child(self.sidebar(cx)),
            )
            .child(
                row()
                    .justify_between()
                    .text_size(dp(12.))
                    .text_color(rgb(MUTED))
                    .child(format!(
                        "{} nodes   ·   {links} links   ·   {status}   ·   {:.0}%",
                        self.visible_count(),
                        self.viewport.camera.zoom_percent()
                    ))
                    .child("/  Search      F  Fit      L  Local      P  Pin      Space  Pause"),
            )
    }
}
