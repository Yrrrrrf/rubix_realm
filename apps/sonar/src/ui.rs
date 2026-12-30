use super::*;
use crate::protocol::{Checksum, Correction, Packet};
use crate::realtime::{BANDS, COLUMNS, STEP_HZ, Spectrum};
use gpui::{
    ClipboardItem, Div, KeyDownEvent, PathBuilder, Stateful, canvas, div, fill, point, px,
    relative, rgb, size,
};
use gwa_ui::{app_root, dp};

const BG: u32 = 0x0b111c;
const SURFACE: u32 = 0x131e2e;
const RAISED: u32 = 0x213149;
const EDGE: u32 = 0x293c53;
const INK: u32 = 0xe6eef9;
const MUTED: u32 = 0xa2b3cb;
const CYAN: u32 = 0x65dfed;
const GREEN: u32 = 0x82e6bc;
const GOLD: u32 = 0xffbd70;
const RED: u32 = 0xff9087;

fn row() -> Div {
    div().flex().items_center().gap(dp(8.))
}
fn col() -> Div {
    div().flex().flex_col().gap(dp(10.))
}
fn card() -> Div {
    col()
        .bg(rgb(SURFACE))
        .rounded(dp(14.))
        .p(dp(18.))
        .border_1()
        .border_color(rgb(EDGE))
        .flex_none()
}
fn label(text: impl Into<String>) -> Div {
    div()
        .text_color(rgb(MUTED))
        .text_size(dp(12.))
        .child(text.into())
}
fn title(text: impl Into<String>) -> Div {
    div()
        .text_size(dp(15.))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .child(text.into())
}
fn tag(text: impl Into<String>, color: u32) -> Div {
    label(text)
        .text_color(rgb(color))
        .font_weight(gpui::FontWeight::SEMIBOLD)
}
fn button(
    cx: &mut Context<Console>,
    name: impl Into<String>,
    selected: bool,
    enabled: bool,
    action: impl Fn(&mut Console, &mut Window, &mut Context<Console>) + 'static,
) -> Stateful<Div> {
    let name = name.into();
    let selector = name.clone();
    div()
        .id(gpui::SharedString::from(name.clone()))
        .debug_selector(move || selector.clone())
        .h(dp(33.))
        .px(dp(11.))
        .rounded(dp(7.))
        .flex()
        .items_center()
        .justify_center()
        .whitespace_nowrap()
        .text_size(dp(12.))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .bg(rgb(if selected { CYAN } else { RAISED }))
        .text_color(rgb(if selected { BG } else { INK }))
        .when(enabled, |b| {
            b.cursor_pointer()
                .hover(move |v| v.bg(rgb(if selected { 0x94f0fa } else { 0x324965 })))
                .on_click(cx.listener(move |s, _, w, cx| {
                    action(s, w, cx);
                    cx.notify();
                }))
        })
        .when(!enabled, |b| b.opacity(0.52))
        .child(name)
}

fn choices<T: Copy + PartialEq + 'static>(
    cx: &mut Context<Console>,
    current: T,
    values: &[(&'static str, T)],
    enabled: bool,
    apply: fn(&mut Console, T),
) -> Div {
    let mut line = row().gap(dp(5.));
    for &(name, value) in values {
        line = line.child(
            button(cx, name, value == current, enabled, move |s, _, _| {
                apply(s, value);
                s.last_trace = false;
                s.byte = 0;
            })
            .px(dp(6.))
            .flex_1(),
        );
    }
    line
}

fn scope(samples: Vec<f32>, byte: Option<u8>) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |b, _, w, _| {
            w.paint_quad(fill(b, rgb(0x08121e)).corner_radii(px(7.)));
            let step = b.size.width / 10.;
            let mut grid = PathBuilder::stroke(px(1.));
            for i in 1..10 {
                let x = b.left() + step * i as f32;
                grid.move_to(point(x, b.top()));
                grid.line_to(point(x, b.bottom()));
            }
            for i in 1..6 {
                let y = b.top() + b.size.height * (i as f32 / 6.);
                grid.move_to(point(b.left(), y));
                grid.line_to(point(b.right(), y));
            }
            if let Ok(path) = grid.build() {
                w.paint_path(path, rgb(0x1c3144));
            }
            if samples.len() < 2 {
                return;
            }
            for part in 0..10 {
                let mut line = PathBuilder::stroke(px(1.6));
                let start = part * samples.len() / 10;
                let end = ((part + 1) * samples.len() / 10).min(samples.len() - 1);
                for (index, &v) in samples.iter().enumerate().take(end + 1).skip(start) {
                    let x = b.left() + b.size.width * (index as f32 / (samples.len() - 1) as f32);
                    let p = point(x, b.center().y - b.size.height * (0.36 * v.clamp(-1., 1.)));
                    if index == start {
                        line.move_to(p)
                    } else {
                        line.line_to(p)
                    }
                }
                let color = match byte {
                    None => GREEN,
                    Some(_) if part == 0 || part == 9 => GOLD,
                    Some(v) if (v >> (part - 1)) & 1 == 1 => CYAN,
                    _ => 0x819fff,
                };
                if let Ok(path) = line.build() {
                    w.paint_path(path, rgb(color));
                }
            }
        },
    )
    .w_full()
    .h(dp(if byte.is_some() { 114. } else { 76. }))
    .flex_none()
}

fn waterfall(history: VecDeque<Spectrum>) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |b, _, w, _| {
            w.paint_quad(fill(b, rgb(0x08121e)));
            let width = b.size.width / COLUMNS as f32;
            let height = b.size.height / BANDS as f32;
            let colors = [
                0x102239, 0x17314c, 0x1b4462, 0x1d5c77, 0x24778a, 0x28959e, 0x32b6ae, 0x60d5bd,
                0x96edc5, 0xffdc80, 0xff9857,
            ];
            for (i, bands) in history.iter().rev().enumerate() {
                let x = b.right() - width * (i + 1) as f32;
                for (j, &amplitude) in bands.iter().enumerate() {
                    let db = 20. * amplitude.max(0.00001).log10();
                    let intensity = ((db + 66.) / 6.).clamp(0., 10.) as usize;
                    let y = b.bottom() - height * (j + 1) as f32;
                    w.paint_quad(fill(
                        gpui::Bounds::new(point(x, y), size(width, height)),
                        rgb(colors[intensity]),
                    ));
                }
            }
            for hz in [1200, 2400] {
                let y = b.bottom() - height * (hz / STEP_HZ) as f32;
                w.paint_quad(fill(
                    gpui::Bounds::new(point(b.left(), y), size(b.size.width, px(1.))),
                    gpui::rgba(0xc3e3ff44),
                ));
            }
        },
    )
    .w_full()
    .h(dp(92.))
    .flex_none()
}

impl Console {
    fn streaming(&self) -> bool {
        self.running(Job::Test) || self.running(Job::Listen) || self.running(Job::Send)
    }

    fn stream_inspector(&self, cx: &mut Context<Self>) -> Div {
        let m = &self.monitor;
        let listening = self.running(Job::Listen);
        let playing = self.running(Job::Send);
        let mut top = row()
            .flex_wrap()
            .justify_between()
            .child(title(if listening {
                "Microphone input"
            } else if playing {
                "Speaker output"
            } else if !self.streaming() {
                "Last trace"
            } else {
                "Simulated receiver"
            }));
        if !self.streaming() {
            top = top.child(button(cx, "Inspect bytes", false, true, |s, _, _| {
                s.last_trace = false
            }));
        }
        let Some(snapshot) = &m.latest else {
            return card()
                .child(top)
                .child(scope(vec![], None))
                .child(label(if listening {
                    "Waiting for input to settle…"
                } else {
                    "Preparing signal…"
                }));
        };
        let db = 20. * snapshot.peak.max(0.00001).log10();
        let gain = if listening {
            (0.92 / snapshot.peak.max(0.001)).clamp(1., 32.)
        } else {
            1.
        };
        let signal = snapshot.samples.iter().map(|x| x * gain).collect();
        let state = if !self.streaming() {
            if snapshot.progress == Some(1.) {
                "Complete"
            } else {
                "Stopped"
            }
        } else if playing {
            "Playing"
        } else if snapshot.locked {
            "Signal lock"
        } else {
            "Searching"
        };
        let mut stats = row()
            .flex_wrap()
            .child(tag(state, if snapshot.locked { GREEN } else { CYAN }))
            .child(label(format!("{:.2} s", snapshot.elapsed)))
            .child(label(format!("Peak {db:.1} dBFS")))
            .when(gain > 1., |r| r.child(label(format!("View ×{gain:.1}"))));
        if !self.live || listening {
            stats = stats.child(label(format!(
                "{} B decoded   ·   {} rejected",
                snapshot.bytes, snapshot.rejected
            )));
        }
        card()
            .child(top)
            .child(stats)
            .child(scope(signal, None))
            .child(
                row()
                    .justify_between()
                    .child(label("Frequency history   ·   2.5 s"))
                    .child(label("150 – 3600 Hz")),
            )
            .child(
                row()
                    .child(
                        col()
                            .gap_0()
                            .h(dp(92.))
                            .justify_between()
                            .child(label("3.6k"))
                            .child(label("2.4k"))
                            .child(label("1.2k"))
                            .child(label("0")),
                    )
                    .child(div().flex_1().child(waterfall(m.history.clone()))),
            )
            .when_some(snapshot.progress, |v, t| {
                v.child(
                    div().bg(rgb(BG)).rounded(dp(4.)).h(dp(5.)).child(
                        div()
                            .bg(rgb(if playing { GOLD } else { CYAN }))
                            .h_full()
                            .w(relative(t.clamp(0., 1.)))
                            .rounded(dp(4.)),
                    ),
                )
            })
    }

    fn header(&self, cx: &mut Context<Self>) -> Div {
        let idle = self.active.is_none();
        let mut mark = row().gap(dp(3.));
        for height in [8., 18., 28., 15., 23., 10.] {
            mark = mark.child(div().bg(rgb(CYAN)).w(dp(3.)).h(dp(height)).rounded(dp(3.)));
        }
        row()
            .flex_wrap()
            .px(dp(22.))
            .py(dp(14.))
            .bg(rgb(SURFACE))
            .flex_none()
            .child(mark)
            .child(title("Sonar").text_size(dp(22.)).mr(dp(12.)))
            .child(button(cx, "Simulate", !self.live, idle, |s, _, _| {
                s.set_mode(false)
            }))
            .child(button(cx, "Live audio", self.live, idle, |s, _, _| {
                s.set_mode(true)
            }))
            .child(div().flex_1())
            .child(tag(
                if self.running(Job::Listen) {
                    "●  MICROPHONE"
                } else if self.running(Job::Send) {
                    "●  PLAYBACK"
                } else if self.active.is_some() {
                    "●  TESTING"
                } else if self.live {
                    "○  STANDBY"
                } else {
                    "○  SILENT"
                },
                if self.live { GOLD } else { GREEN },
            ))
    }

    fn composer(&self, text: &str, packet: Option<&Packet>, cx: &mut Context<Self>) -> Div {
        let idle = self.active.is_none() && !self.scanning;
        let valid = packet.is_some();
        let mut actions = row().flex_wrap();
        let editable = self.editable();
        if self.streaming() {
            actions =
                actions.child(button(cx, "Stop", true, true, |s, _, _| s.stop()).bg(rgb(RED)));
            if self.running(Job::Listen) {
                actions = actions.child(
                    button(cx, "Send & resume", false, valid && editable, |s, _, cx| {
                        s.reply(cx)
                    })
                    .bg(rgb(GOLD))
                    .text_color(rgb(BG)),
                );
            } else if let Some(progress) = self.monitor.latest.as_ref().and_then(|v| v.progress) {
                actions = actions.child(label(format!("{:.0}%", progress * 100.)));
            }
            actions = actions.child(label("Esc to stop"));
        } else if self.live {
            actions = actions
                .child(
                    button(cx, "Send once", true, idle && valid, |s, _, cx| {
                        s.start(Job::Send, cx)
                    })
                    .bg(rgb(GOLD)),
                )
                .child(button(cx, "Start listening", false, idle, |s, _, cx| {
                    s.start(Job::Listen, cx)
                }));
        } else {
            actions = actions
                .child(button(cx, "Run test", true, idle && valid, |s, _, cx| {
                    s.start(Job::Test, cx)
                }))
                .child(button(cx, "Loop", false, idle && valid, |s, _, cx| {
                    s.monitor = Monitor::default();
                    s.looping = true;
                    s.start(Job::Test, cx);
                }))
                .child(button(
                    cx,
                    "Compare modems",
                    false,
                    idle && valid,
                    |s, _, cx| s.start(Job::Compare, cx),
                ));
        }
        if let Some(p) = packet
            && !self.running(Job::Listen)
            && !self.looping
        {
            actions = actions.child(div().flex_1()).child(label(format!(
                "{} B frame   ·   {:.2} s on air",
                p.frame.len(),
                p.seconds
            )));
        }
        card()
            .child(row().justify_between().child(title("Message")).child(tag(
                format!("{} / {MAX_PAYLOAD} bytes", text.len()),
                if text.len() > MAX_PAYLOAD { RED } else { MUTED },
            )))
            .child(
                row()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .when(editable, |r| r.child(self.draft.clone()))
                            .when(!editable, |r| {
                                r.child(
                                    div()
                                        .track_focus(&self.draft.read(cx).focus_handle())
                                        .bg(rgb(BG))
                                        .p(dp(9.))
                                        .rounded(dp(6.))
                                        .truncate()
                                        .child(text.to_owned()),
                                )
                            }),
                    )
                    .child(button(
                        cx,
                        "Clear",
                        false,
                        editable && !text.is_empty(),
                        |s, w, cx| s.set_text(String::new(), w, cx),
                    )),
            )
            .when(!valid, |c| {
                c.child(
                    label(if text.is_empty() {
                        "Type a message or reuse one from this session."
                    } else {
                        "Shorten your message. Some characters use more than one byte."
                    })
                    .text_color(rgb(GOLD)),
                )
            })
            .child(actions)
            .child(label(self.status.clone()).text_color(rgb(if self.error { RED } else { GREEN })))
    }

    fn inspector(&self, packet: Option<&Packet>, cx: &mut Context<Self>) -> Div {
        if self.streaming() || self.last_trace {
            return self.stream_inspector(cx);
        }
        let Some(packet) = packet else {
            return card().child(title("Signal preview")).child(label(
                "Enter up to 255 bytes to inspect the encoded waveform.",
            ));
        };
        let frame = &packet.frame;
        let index = self.byte.min(frame.len() - 1);
        let byte = frame[index];
        let mut bits = row().gap_0();
        for n in 0..10 {
            let (txt, color) = match n {
                0 => ("Start".into(), GOLD),
                9 => ("Stop".into(), GOLD),
                _ => {
                    let bit = byte >> (n - 1) & 1;
                    (bit.to_string(), if bit == 1 { CYAN } else { 0x91adff })
                }
            };
            bits = bits.child(tag(txt, color).text_center().flex_1());
        }
        let start = index.saturating_sub(3).min(frame.len().saturating_sub(8));
        let mut bytes = row().gap(dp(5.)).flex_wrap();
        for (i, value) in frame.iter().enumerate().skip(start).take(8) {
            bytes = bytes.child(
                button(
                    cx,
                    format!("{value:02X}"),
                    i == index,
                    true,
                    move |s, _, _| s.byte = i,
                )
                .id(("octet", i))
                .debug_selector(move || format!("octet-{i}"))
                .w(dp(40.))
                .px_0(),
            );
        }
        card()
            .child(
                row()
                    .flex_wrap()
                    .justify_between()
                    .child(title("Signal preview"))
                    .child(label(format!(
                        "{}   /   300 baud   /   33.3 ms",
                        self.settings.name()
                    ))),
            )
            .when(self.monitor.latest.is_some(), |v| {
                v.child(button(cx, "Last trace", false, true, |s, _, _| {
                    s.last_trace = true
                }))
            })
            .child(scope(self.settings.trace(byte), Some(byte)))
            .child(bits)
            .child(
                row()
                    .flex_wrap()
                    .child(button(cx, "‹", false, index > 0, move |s, _, _| {
                        s.byte = index.saturating_sub(1)
                    }))
                    .child(bytes)
                    .child(button(
                        cx,
                        "›",
                        false,
                        index + 1 < frame.len(),
                        move |s, _, _| s.byte = index + 1,
                    ))
                    .child(div().flex_1())
                    .child(label(format!("Byte {} of {}", index + 1, frame.len()))),
            )
            .child(label(
                "Select a hex byte to inspect its clean signal. Data bits run lowest first.",
            ))
    }

    fn devices(&self, input: bool, cx: &mut Context<Self>) -> Div {
        let (list, selected) = if input {
            (&self.inputs, &self.input)
        } else {
            (&self.outputs, &self.output)
        };
        let mut group =
            col()
                .gap(dp(5.))
                .child(label(if input { "Microphone" } else { "Speaker" }));
        let id = if input { "input" } else { "output" };
        let enabled = self.active.is_none() && !self.scanning;
        group = group.child(
            button(
                cx,
                "System default",
                selected.is_none(),
                enabled,
                move |s, _, _| {
                    if input {
                        s.input = None
                    } else {
                        s.output = None
                    }
                },
            )
            .id((id, 0usize)),
        );
        if selected
            .as_ref()
            .is_some_and(|id| !list.iter().any(|d| &d.id == id))
        {
            group = group
                .child(label("Selected device missing. Choose a device.").text_color(rgb(RED)));
        }
        for (i, d) in list.iter().enumerate() {
            let key = d.id.clone();
            group = group.child(
                button(
                    cx,
                    format!("{}   ·   {} Hz", d.name, d.rate),
                    selected.as_ref() == Some(&key),
                    enabled,
                    move |s, _, _| {
                        if input {
                            s.input = Some(key.clone())
                        } else {
                            s.output = Some(key.clone())
                        }
                    },
                )
                .id((id, i + 1))
                .whitespace_normal()
                .h_auto()
                .py(dp(7.)),
            );
        }
        group
    }

    fn panel(&self, cx: &mut Context<Self>) -> Div {
        let idle = self.active.is_none();
        let settings = self.settings;
        let modulation = choices(
            cx,
            settings.modulation,
            &[("FSK", Modulation::Fsk), ("DBPSK", Modulation::Dbpsk)],
            idle,
            |s, v| s.settings.modulation = v,
        );
        let check = choices(
            cx,
            settings.checksum,
            &[
                ("CRC-8", Checksum::Eight),
                ("CRC-16", Checksum::Sixteen),
                ("CRC-32", Checksum::ThirtyTwo),
            ],
            idle,
            |s, v| s.settings.checksum = v,
        );
        let fec = choices(
            cx,
            settings.correction,
            &[
                ("Off", Correction::Off),
                ("Hamming", Correction::Hamming),
                ("3 copies", Correction::Repeat),
            ],
            idle,
            |s, v| s.settings.correction = v,
        );
        let setup = card()
            .child(
                row()
                    .justify_between()
                    .child(title("Link settings"))
                    .child(button(cx, "CLI defaults", false, idle, |s, _, _| {
                        s.settings = Settings::default();
                        s.last_trace = false;
                        s.byte = 0;
                    })),
            )
            .child(label("Modulation"))
            .child(modulation)
            .child(label(match settings.modulation {
                Modulation::Fsk => "Two tones at 1,200 and 2,400 Hz.",
                Modulation::Dbpsk => "Phase changes on a 1,200 Hz tone.",
            }))
            .child(label("Error detection").mt(dp(5.)))
            .child(check)
            .child(label("Error correction").mt(dp(5.)))
            .child(fec)
            .child(label(match settings.correction {
                Correction::Off => "Shortest transmission. No repairs.",
                Correction::Hamming => "Hamming (7,4) repairs single-bit errors per codeword.",
                Correction::Repeat => "Three copies with majority voting. Longer airtime.",
            }));
        let channel = if self.live {
            card()
                .child(title("Audio devices"))
                .child(label("Playback volume"))
                .child(choices(
                    cx,
                    self.volume,
                    &[("10%", 10), ("20%", 20), ("40%", 40), ("60%", 60)],
                    idle,
                    |s, v| s.volume = v,
                ))
                .child(label("Start low. Send once plays audible tones."))
                .child(button(
                    cx,
                    if self.scanning {
                        "Scanning…"
                    } else {
                        "Refresh devices"
                    },
                    false,
                    idle && !self.scanning,
                    |s, _, cx| s.scan(cx),
                ))
                .child(self.devices(false, cx))
                .child(self.devices(true, cx))
        } else {
            card().child(title("Simulated room"))
                .child(label("Noise amplitude"))
                .child(choices(cx,self.noise,&[("0",0),("0.3",30),("0.6",60),("1.0",100),("2.0",200)],idle||self.looping,|s,v|s.noise=v))
                .child(label("The signal amplitude is 0.5. Each test uses the same noise sequence for a fair comparison."))
        };
        let tip = if self.live {
            "Match settings on both devices. Listen first. Send & resume pauses the microphone, plays your reply, then listens again. Messages are audible and unencrypted."
        } else {
            "Run a test at 300 baud. Loop repeats silently while you edit the message or noise. Compare modems runs both tests at full speed."
        };
        col().gap(dp(12.)).child(setup).child(channel).child(
            card()
                .child(tag(
                    if self.live {
                        "TWO DEVICES"
                    } else {
                        "GET STARTED"
                    },
                    if self.live { GOLD } else { CYAN },
                ))
                .child(label(tip)),
        )
    }

    fn history(&self, cx: &mut Context<Self>) -> Div {
        let mut card = card().child(
            row()
                .justify_between()
                .child(title(format!("Session   ·   {}", self.history.len())))
                .child(button(
                    cx,
                    "Clear log",
                    false,
                    !self.history.is_empty(),
                    |s, _, _| s.history.clear(),
                )),
        );
        if self.history.is_empty() {
            return card.child(label(
                "Test results and live messages will appear here. This session stays in memory.",
            ));
        }
        let limit = if self.streaming() {
            6
        } else {
            self.history.len()
        };
        if self.history.len() > limit {
            card = card.child(label(
                "Showing the latest six messages. Stop to view the full session.",
            ));
        }
        for (i, item) in self.history.iter().take(limit).enumerate() {
            let copy = item.text.clone();
            let reuse = copy.clone();
            card = card.child(
                col()
                    .gap(dp(6.))
                    .border_t_1()
                    .border_color(rgb(EDGE))
                    .pt(dp(9.))
                    .child(
                        row()
                            .flex_wrap()
                            .child(tag(
                                item.title,
                                if !item.ok {
                                    RED
                                } else if item.title == "Played" {
                                    GOLD
                                } else {
                                    GREEN
                                },
                            ))
                            .child(label(item.details.clone()))
                            .child(div().flex_1())
                            .child(
                                button(cx, "Copy", false, true, move |_, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()))
                                })
                                .id(("copy", i)),
                            )
                            .child(
                                button(cx, "Reuse", false, self.editable(), move |s, w, cx| {
                                    s.set_text(reuse.clone(), w, cx)
                                })
                                .id(("reuse", i)),
                            ),
                    )
                    .child(div().w_full().child(item.text.clone())),
            );
        }
        card
    }
}

impl Render for Console {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let text = self.draft.read(cx).text().to_owned();
        let packet = self.settings.packet(&text).ok();
        let narrow = window.viewport_size().width < window.rem_size() * 58.;
        let main = col()
            .gap(dp(12.))
            .min_w_0()
            .child(self.composer(&text, packet.as_ref(), cx))
            .child(self.inspector(packet.as_ref(), cx));
        let history = self.history(cx);
        let panel = self.panel(cx);
        let content = if narrow {
            main.child(history).child(panel).into_any_element()
        } else {
            row()
                .gap(dp(14.))
                .items_start()
                .child(main.flex_1().child(history))
                .child(panel.w(dp(326.)).flex_none())
                .into_any_element()
        };
        app_root(&self.focus, cx)
            .bg(rgb(BG))
            .text_color(rgb(INK))
            .text_size(dp(14.))
            .line_height(relative(1.4))
            .flex()
            .flex_col()
            .overflow_hidden()
            .on_key_down(cx.listener(|s, event: &KeyDownEvent, _, cx| {
                if s.draft.read(cx).composing() {
                    return;
                }
                if event.keystroke.key == "escape" {
                    s.stop();
                } else if event.keystroke.key == "enter" && !s.live {
                    s.start(Job::Test, cx);
                } else {
                    return;
                }
                cx.stop_propagation();
                cx.notify();
            }))
            .child(self.header(cx))
            .child(
                div()
                    .id("workspace")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p(dp(16.))
                    .child(content),
            )
    }
}
