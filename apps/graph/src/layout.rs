//! Fixed-step damped springs for the small bundled network. A sleeping layout needs no ticks.
use crate::graph::{GROUPS, Graph, Id};
use gwa_canvas::WorldPoint as P;
use std::f64::consts::TAU;

#[derive(Clone, Copy)]
pub struct Body {
    pub pos: P,
    velocity: P,
    pub pinned: bool,
}

#[derive(Clone)]
pub struct Layout {
    pub bodies: Vec<Body>,
    remaining: usize,
    quiet: usize,
}

impl Layout {
    pub fn new(graph: &Graph) -> Self {
        let mut counts = [0; GROUPS.len()];
        let bodies = graph
            .nodes
            .iter()
            .map(|n| {
                let angle = TAU * n.group as f64 / GROUPS.len() as f64;
                let i = counts[n.group];
                counts[n.group] += 1;
                let theta = 2.4 * i as f64;
                let r = 42. * (i as f64).sqrt();
                Body {
                    pos: P::new(
                        254. * angle.cos() + r * theta.cos(),
                        202. * angle.sin() + r * theta.sin(),
                    ),
                    velocity: P::default(),
                    pinned: false,
                }
            })
            .collect();
        let mut layout = Self {
            bodies,
            remaining: 480,
            quiet: 0,
        };
        // Open on a readable arrangement even before the first animation frame.
        for _ in 0..(5400 / graph.nodes.len().max(1)).min(100) {
            layout.step(graph, None);
        }
        layout
    }
    pub fn awake(&self) -> bool {
        self.remaining > 0
    }
    pub fn wake(&mut self) {
        self.remaining = 480;
        self.quiet = 0;
    }
    pub fn place(&mut self, id: Id, pos: P) {
        self.bodies[id].pos = pos;
        self.bodies[id].velocity = P::default();
        self.wake();
    }
    pub fn step(&mut self, graph: &Graph, held: Option<Id>) {
        if !self.awake() {
            return;
        }
        let mut forces: Vec<_> = self
            .bodies
            .iter()
            .map(|b| P::new(-0.002 * b.pos.x, -0.002 * b.pos.y))
            .collect();
        let mut pair = |i: Id, j: Id, spring: bool| {
            let a = self.bodies[i].pos;
            let b = self.bodies[j].pos;
            let (mut x, y) = (b.x - a.x, b.y - a.y);
            if x == 0. && y == 0. {
                x = 0.1;
            }
            let d = x.hypot(y);
            let k = if spring {
                0.032 * (d - 78.)
            } else {
                -32. / d.max(8.) - 0.18 * (40. - d).max(0.)
            };
            let (fx, fy) = (k * x / d, k * y / d);
            forces[i].x += fx;
            forces[i].y += fy;
            forces[j].x -= fx;
            forces[j].y -= fy;
        };
        for i in 0..self.bodies.len() {
            for j in 0..i {
                pair(i, j, false);
            }
        }
        for &(a, b) in &graph.edges {
            pair(a, b, true);
        }
        let mut speed: f64 = 0.;
        for (i, (body, f)) in self.bodies.iter_mut().zip(forces).enumerate() {
            if body.pinned || held == Some(i) {
                body.velocity = P::default();
                continue;
            }
            let v = &mut body.velocity;
            v.x = (0.78 * (v.x + f.x)).clamp(-10., 10.);
            v.y = (0.78 * (v.y + f.y)).clamp(-10., 10.);
            body.pos.x += v.x;
            body.pos.y += v.y;
            speed = speed.max(v.x.hypot(v.y));
        }
        self.quiet = if speed < 0.045 { self.quiet + 1 } else { 0 };
        self.remaining = if self.quiet >= 12 {
            0
        } else {
            self.remaining - 1
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settles_reproducibly_and_respects_constraints() {
        let g = Graph::demo();
        let mut l = Layout::new(&g);
        assert_eq!(l.bodies[3].pos, Layout::new(&g).bodies[3].pos);
        l.bodies[0].pinned = true;
        let p = l.bodies[0].pos;
        l.place(1, p);
        l.place(2, p);
        for _ in 0..500 {
            l.step(&g, Some(1));
        }
        assert!(!l.awake());
        assert_eq!(l.bodies[0].pos, p);
        assert_eq!(l.bodies[1].pos, p);
        assert_ne!(l.bodies[2].pos, p);
        assert!(
            l.bodies
                .iter()
                .all(|b| b.pos.x.is_finite() && b.pos.y.is_finite())
        );
        l.place(2, P::default());
        assert!(l.awake());
    }
}
