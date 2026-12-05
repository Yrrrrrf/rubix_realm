use std::{
    collections::VecDeque,
    ops::Range,
    time::{Duration, Instant},
};

use super::{Amount, Cube, Turn};

#[derive(Clone, Copy)]
pub(crate) struct AnimatedTurn {
    pub(crate) turn: Turn,
    pub(crate) angle: f64,
}

struct Sequence {
    turns: Vec<Turn>,
    range: Range<usize>,
    guide: Option<Guide>,
    slow: bool,
}

enum Guide {
    Case(&'static str),
    Solution { id: u64, ends: Vec<usize> },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum GuideId {
    Case(&'static str),
    Solution(u64),
}

impl Guide {
    fn id(&self) -> GuideId {
        match self {
            Self::Case(id) => GuideId::Case(id),
            Self::Solution { id, .. } => GuideId::Solution(*id),
        }
    }

    fn end(&self, position: usize, len: usize) -> usize {
        match self {
            Self::Case(_) => len,
            Self::Solution { ends, .. } => ends
                .iter()
                .copied()
                .find(|&end| end > position)
                .unwrap_or(len),
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct GuideProgress {
    id: GuideId,
    end: usize,
    pub(crate) next: usize,
    pub(crate) affected: [bool; 26],
}

struct Checkpoint {
    cube: Cube,
    guidance: Option<GuideProgress>,
}

struct ActiveSequence {
    sequence: Sequence,
    before: Checkpoint,
    guidance: Option<GuideProgress>,
    position: usize,
    started: Instant,
}

impl ActiveSequence {
    fn turn(&self) -> Turn {
        self.sequence.turns[self.position]
    }

    fn duration(&self) -> Duration {
        let millis = if self.turn().amount == Amount::Half {
            360
        } else {
            250
        };
        Duration::from_millis(if self.sequence.slow {
            millis * 2
        } else {
            millis
        })
    }

    fn update_guidance(&mut self, cube: &Cube) {
        if let Some(guide) = &mut self.guidance {
            guide.next = self.position;
            if guide.next == guide.end && guide.next < self.sequence.turns.len() {
                guide.end = self
                    .sequence
                    .guide
                    .as_ref()
                    .unwrap()
                    .end(guide.next, self.sequence.turns.len());
                guide.affected = cube.changed_cubies(&self.sequence.turns[guide.next..guide.end]);
            }
        }
    }
}

#[derive(Default)]
pub(crate) struct Playback {
    pub(crate) cube: Cube,
    queue: VecDeque<Sequence>,
    active: Option<ActiveSequence>,
    guidance: Option<GuideProgress>,
    history: Vec<Checkpoint>,
}

impl Playback {
    pub(crate) fn enqueue(&mut self, turns: impl IntoIterator<Item = Turn>, now: Instant) {
        let turns: Vec<_> = turns.into_iter().collect();
        let range = 0..turns.len();
        self.queue_sequence(
            Sequence {
                turns,
                range,
                guide: None,
                slow: false,
            },
            now,
        );
    }

    pub(crate) fn enqueue_case(
        &mut self,
        case_id: &'static str,
        turns: Vec<Turn>,
        range: Range<usize>,
        slow: bool,
        now: Instant,
    ) {
        self.queue_sequence(
            Sequence {
                turns,
                range,
                guide: Some(Guide::Case(case_id)),
                slow,
            },
            now,
        );
    }

    pub(crate) fn enqueue_solution(
        &mut self,
        id: u64,
        turns: Vec<Turn>,
        ends: Vec<usize>,
        range: Range<usize>,
        slow: bool,
        now: Instant,
    ) {
        self.queue_sequence(
            Sequence {
                turns,
                range,
                guide: Some(Guide::Solution { id, ends }),
                slow,
            },
            now,
        );
    }

    fn queue_sequence(&mut self, sequence: Sequence, now: Instant) {
        if sequence.range.is_empty() {
            return;
        }
        self.queue.push_back(sequence);
        if self.active.is_none() {
            self.start_next(now);
        }
    }

    fn start_next(&mut self, started: Instant) {
        self.active = self.queue.pop_front().map(|sequence| {
            let position = sequence.range.start;
            let guidance = sequence.guide.as_ref().map(|guide| {
                let id = guide.id();
                let end = guide.end(position, sequence.turns.len());
                let previous = self.guidance.filter(|guide| {
                    position > 0 && guide.id == id && guide.next == position && guide.end == end
                });
                let affected = previous.map_or_else(
                    || self.cube.changed_cubies(&sequence.turns[position..end]),
                    |guide| guide.affected,
                );
                GuideProgress {
                    id,
                    end,
                    affected,
                    next: position,
                }
            });
            ActiveSequence {
                sequence,
                before: Checkpoint {
                    cube: self.cube.clone(),
                    guidance: self.guidance,
                },
                guidance,
                position,
                started,
            }
        });
    }

    pub(crate) fn advance(&mut self, now: Instant) {
        while let Some(active) = &mut self.active {
            let end = active.started + active.duration();
            if now < end {
                break;
            }
            self.cube.apply(active.turn());
            active.position += 1;
            active.update_guidance(&self.cube);
            self.guidance = active.guidance;
            if active.position == active.sequence.range.end {
                let finished = self.active.take().unwrap();
                self.history.push(finished.before);
                self.start_next(end);
            } else {
                active.started = end;
            }
        }
    }

    pub(crate) fn animation(&self, now: Instant) -> Option<AnimatedTurn> {
        let active = self.active.as_ref()?;
        let fraction = (now.saturating_duration_since(active.started).as_secs_f64()
            / active.duration().as_secs_f64())
        .min(1.0);
        let eased = fraction * fraction * (3.0 - 2.0 * fraction);
        let turn = active.turn();
        Some(AnimatedTurn {
            turn,
            angle: f64::from(turn.quarters()) * std::f64::consts::FRAC_PI_2 * eased,
        })
    }

    pub(crate) fn pending(&self) -> usize {
        let active = self
            .active
            .as_ref()
            .map_or(0, |active| active.sequence.range.end - active.position);
        active
            + self
                .queue
                .iter()
                .map(|sequence| sequence.range.len())
                .sum::<usize>()
    }

    pub(crate) fn active_guidance(&self) -> Option<GuideProgress> {
        self.active.as_ref()?.guidance
    }

    pub(crate) fn live_moves(&self) -> Option<(&[Turn], usize)> {
        let active = self.active.as_ref()?;
        Some((&active.sequence.turns, active.position))
    }

    pub(crate) fn active_case_id(&self) -> Option<&'static str> {
        match self.active_guidance()?.id {
            GuideId::Case(id) => Some(id),
            GuideId::Solution(_) => None,
        }
    }

    pub(crate) fn playing_solution(&self, id: u64) -> bool {
        self.active_guidance()
            .is_some_and(|guide| guide.id == GuideId::Solution(id))
    }

    pub(crate) fn case_progress(&self, id: &'static str) -> Option<GuideProgress> {
        self.progress(GuideId::Case(id))
    }

    pub(crate) fn solution_progress(&self, id: u64) -> Option<GuideProgress> {
        self.progress(GuideId::Solution(id))
    }

    fn progress(&self, id: GuideId) -> Option<GuideProgress> {
        self.active_guidance()
            .or(self.guidance)
            .filter(|guide| guide.id == id)
    }

    pub(crate) fn stop(&mut self) {
        self.queue.clear();
        if let Some(active) = self.active.take()
            && active.position > active.sequence.range.start
        {
            self.history.push(active.before);
        }
    }

    pub(crate) fn can_undo(&self) -> bool {
        self.active.is_some() || !self.history.is_empty()
    }

    pub(crate) fn undo(&mut self) {
        self.queue.clear();
        let checkpoint = self
            .active
            .take()
            .map(|active| active.before)
            .or_else(|| self.history.pop());
        if let Some(checkpoint) = checkpoint {
            self.cube = checkpoint.cube;
            self.guidance = checkpoint.guidance;
        }
    }

    pub(crate) fn replace_cube(&mut self, cube: Cube) {
        *self = Self {
            cube,
            ..Self::default()
        };
    }
}

#[cfg(test)]
mod tests {
    use crate::cube::notation::parse;

    use super::*;

    #[test]
    fn interpolates_then_commits_and_preserves_queue_order() {
        let now = Instant::now();
        let moves = parse("R U2 R'").unwrap();
        let mut playback = Playback::default();
        playback.enqueue(moves.iter().copied(), now);
        let midpoint = now + Duration::from_millis(125);
        playback.advance(midpoint);
        assert_eq!(playback.cube, Cube::default());
        assert_eq!(
            playback.animation(midpoint).unwrap().angle,
            -std::f64::consts::FRAC_PI_4
        );
        let halfway_through_double = now + Duration::from_millis(430);
        playback.advance(halfway_through_double);
        assert_eq!(playback.pending(), 2);
        assert_eq!(
            playback.animation(halfway_through_double).unwrap().turn,
            moves[1]
        );
        let mut expected = Cube::default();
        expected.apply(moves[0]);
        assert_eq!(playback.cube, expected);
        playback.advance(now + Duration::from_secs(2));
        for turn in &moves[1..] {
            expected.apply(*turn);
        }
        assert_eq!(playback.cube, expected);
        assert_eq!(playback.pending(), 0);
        assert!(playback.animation(now).is_none());
    }

    #[test]
    fn undo_during_a_case_restores_its_start_and_drops_queued_turns() {
        let now = Instant::now();
        let mut playback = Playback::default();
        playback.enqueue(parse("R").unwrap(), now);
        let case_start = now + Duration::from_millis(260);
        playback.advance(case_start);
        let before = playback.cube.clone();

        let case = parse("U F U'").unwrap();
        let expected = before.changed_cubies(&case);
        playback.enqueue_case("test-case", case, 0..3, false, case_start);
        playback.enqueue(parse("L").unwrap(), case_start);
        playback.advance(case_start + Duration::from_millis(270));
        assert_ne!(playback.cube, before);
        let progress = playback.active_guidance().unwrap();
        assert_eq!(progress.next, 1);
        assert_eq!(progress.affected, expected);

        playback.undo();
        playback.advance(case_start + Duration::from_secs(2));
        assert_eq!(playback.pending(), 0);
        assert!(playback.case_progress("test-case").is_none());
        assert_eq!(playback.cube, before);
        playback.undo();
        assert_eq!(playback.cube, Cube::default());
    }
}
