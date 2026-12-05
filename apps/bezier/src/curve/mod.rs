//! A chain of Bézier segments with matching tangents and independent degrees.

mod flatten;

pub use flatten::flatten;
pub use gwa_canvas::{WorldBounds, WorldPoint as Vertex};

pub const MIN_POINTS: usize = 3;
pub const MAX_POINTS: usize = 16;

pub struct Chain {
    // Each committed endpoint is followed by the next segment's generated handle.
    points: Vec<Vertex>,
    ends: Vec<usize>,
    selected_count: usize,
    active_count: Option<usize>,
}

impl Default for Chain {
    fn default() -> Self {
        Self {
            points: Vec::new(),
            ends: Vec::new(),
            selected_count: MIN_POINTS,
            active_count: None,
        }
    }
}

impl Chain {
    pub fn add(&mut self, point: Vertex) {
        let target = *self.active_count.get_or_insert(self.selected_count);
        self.points.push(point);
        if self.draft().len() == target {
            self.ends.push(self.points.len() - 1);
            self.active_count = None;
            let handle = self.continuation_handle();
            self.points.extend(handle);
        }
    }

    pub fn clear(&mut self) {
        self.points.clear();
        self.ends.clear();
        self.active_count = None;
    }

    pub fn select_count(&mut self, count: usize) {
        self.selected_count = count.clamp(MIN_POINTS, MAX_POINTS);

        if self.active_count.is_none()
            && let Some(handle) = self.continuation_handle()
        {
            *self.points.last_mut().unwrap() = handle;
        }
    }

    fn continuation_handle(&self) -> Option<Vertex> {
        let mut ends = self.ends.iter().rev().copied();
        let end = ends.next()?;
        let start = ends.next().unwrap_or(0);
        let endpoint = self.points[end];
        let previous_handle = self.points[end - 1];
        // A Bézier endpoint derivative is its adjacent control edge times the degree.
        // Match derivatives even when the two segments have different degrees.
        let ratio = (end - start) as f64 / (self.selected_count - 1) as f64;
        Some(Vertex {
            x: endpoint.x + (endpoint.x - previous_handle.x) * ratio,
            y: endpoint.y + (endpoint.y - previous_handle.y) * ratio,
        })
    }

    pub fn selected_count(&self) -> usize {
        self.selected_count
    }

    pub fn current_count(&self) -> usize {
        self.active_count.unwrap_or(self.selected_count)
    }

    pub fn placed_count(&self) -> usize {
        self.points.len() - self.ends.len()
    }

    pub fn segment_count(&self) -> usize {
        self.ends.len()
    }

    pub fn segments(&self) -> impl Iterator<Item = &[Vertex]> {
        self.ends.iter().scan(0, |start, &end| {
            let segment = &self.points[*start..=end];
            *start = end;
            Some(segment)
        })
    }

    pub fn placed_points(&self) -> impl Iterator<Item = (Vertex, bool)> {
        self.points
            .iter()
            .copied()
            .enumerate()
            .filter_map(|(index, vertex)| {
                if index > 0 && self.ends.binary_search(&(index - 1)).is_ok() {
                    return None;
                }
                let anchor = index == 0 || self.ends.binary_search(&index).is_ok();
                Some((vertex, anchor))
            })
    }

    pub fn draft(&self) -> &[Vertex] {
        &self.points[self.ends.last().copied().unwrap_or(0)..]
    }

    pub fn points_to_next_segment(&self) -> usize {
        self.current_count() - self.draft().len()
    }

    pub fn ready_to_preview(&self) -> bool {
        self.points_to_next_segment() == 1
    }

    /// Conservative world-space bounds enclosing all committed segment control hulls
    /// and all explicitly placed draft points.
    pub fn bounds(&self) -> Option<WorldBounds> {
        let committed = self.segments().flatten().copied();
        let placed = self.placed_points().map(|(vertex, _)| vertex);
        WorldBounds::from_points(committed.chain(placed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn points<const N: usize>() -> [Vertex; N] {
        std::array::from_fn(|index| Vertex {
            x: index as f64 / N as f64,
            y: (index % 2) as f64,
        })
    }

    #[test]
    fn cubic_segments_share_the_endpoint_and_reflect_the_previous_handle() {
        let points = points::<8>();
        let mut chain = Chain::default();
        chain.select_count(4);
        assert_eq!(chain.points_to_next_segment(), 4);
        for point in points {
            chain.add(point);
        }
        let segments: Vec<_> = chain.segments().collect();
        let reflected = |end: Vertex, handle: Vertex| Vertex {
            x: end.x * 2. - handle.x,
            y: end.y * 2. - handle.y,
        };
        assert_eq!(
            segments,
            [
                &points[0..4],
                &[
                    points[3],
                    reflected(points[3], points[2]),
                    points[4],
                    points[5]
                ],
                &[
                    points[5],
                    reflected(points[5], points[4]),
                    points[6],
                    points[7]
                ],
            ]
        );
        assert_eq!(chain.points_to_next_segment(), 2);
        assert_eq!(chain.placed_count(), points.len());
        for ((placed, anchor), (index, expected)) in
            chain.placed_points().zip(points.into_iter().enumerate())
        {
            assert_eq!(placed, expected);
            assert_eq!(anchor, [0, 3, 5, 7].contains(&index));
        }
        chain.clear();
        assert_eq!(chain.placed_count(), 0);
        assert_eq!(chain.points_to_next_segment(), 4);
    }

    #[test]
    fn mixed_degrees_keep_completed_and_started_segments_fixed() {
        let points = points::<6>();
        let mut chain = Chain::default();
        chain.add(points[0]);
        assert!(!chain.ready_to_preview());
        chain.add(points[1]);
        assert!(chain.ready_to_preview());
        chain.select_count(5);
        assert_eq!((chain.current_count(), chain.selected_count()), (3, 5));
        chain.add(points[2]);
        assert_eq!(chain.current_count(), 5);
        assert_eq!(chain.draft()[0], points[2]);
        let check_derivative = |next: &[Vertex], next_degree: f64| {
            let incoming = [
                (points[2].x - points[1].x) * 2.,
                (points[2].y - points[1].y) * 2.,
            ];
            let outgoing = [
                (next[1].x - next[0].x) * next_degree,
                (next[1].y - next[0].y) * next_degree,
            ];
            assert!((incoming[0] - outgoing[0]).abs() < 1e-12);
            assert!((incoming[1] - outgoing[1]).abs() < 1e-12);
        };
        check_derivative(chain.draft(), 4.);
        chain.select_count(3);
        assert!(chain.ready_to_preview());
        check_derivative(chain.draft(), 2.);
        chain.select_count(5);
        check_derivative(chain.draft(), 4.);

        for &point in &points[3..5] {
            chain.add(point);
        }
        assert!(chain.ready_to_preview());
        let mut preview = chain.draft().to_vec();
        preview.push(points[5]);
        chain.add(points[5]);
        assert_eq!(
            chain.segments().collect::<Vec<_>>(),
            [&points[0..3], &preview]
        );
        assert!(!chain.ready_to_preview());

        chain.select_count(usize::MAX);
        assert_eq!(chain.current_count(), MAX_POINTS);
        chain.select_count(0);
        assert_eq!(chain.current_count(), MIN_POINTS);
        chain.clear();
        assert_eq!(chain.points_to_next_segment(), 3);
    }
}
