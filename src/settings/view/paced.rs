//! A change whose clock starts once its first frame is on screen. Opening a
//! page or a picture can take several frames' time to prepare, and that must
//! not swallow the movement.
use crate::transition::easing::Segment;
use std::time::Instant;

#[derive(Clone, Copy, Debug)]
enum Clock {
    Waiting,
    /// Being drawn for the first time, in the frame of this instant.
    Appearing(Instant),
    Running,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Paced {
    segment: Segment,
    from: f32,
    clock: Clock,
}

impl Paced {
    /// `segment` starts at `from`, which shows until its clock runs.
    pub(super) fn new(from: f32, segment: Segment) -> Self {
        Self {
            segment,
            from,
            clock: Clock::Waiting,
        }
    }

    /// Call for every frame, before it is drawn, with the instant of its
    /// redraw event. The same frame may ask more than once.
    pub(super) fn frame(&mut self, now: Instant) {
        match self.clock {
            Clock::Waiting => self.clock = Clock::Appearing(now),
            Clock::Appearing(first) if first != now => {
                self.segment = self.segment.starting(now);
                self.clock = Clock::Running;
            }
            Clock::Appearing(_) | Clock::Running => (),
        }
    }

    fn running(&self) -> bool {
        matches!(self.clock, Clock::Running)
    }

    pub(super) fn at(&self, now: Instant) -> f32 {
        if self.running() {
            self.segment.at(now)
        } else {
            self.from
        }
    }

    pub(super) fn active(&self, now: Instant) -> bool {
        !self.running() || self.segment.active(now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transition::easing::Curve;
    use std::time::Duration;

    #[test]
    fn a_slow_first_frame_does_not_use_up_the_movement() {
        let start = Instant::now();
        let time = Duration::from_millis(160);
        let mut change = Paced::new(1., Segment::new(1., 0., start, time, Curve::Open));
        // One frame can deliver its redraw event several times.
        change.frame(start);
        change.frame(start);
        assert_eq!(change.at(start + time), 1.);
        // The first frame took longer than the whole movement.
        let shown = start + time * 2;
        assert!(change.active(shown));
        change.frame(shown);
        assert_eq!(change.at(shown), 1.);
        change.frame(shown + time / 2);
        assert!((0.01..0.99).contains(&change.at(shown + time / 2)));
        assert!(!change.active(shown + time));
        assert_eq!(change.at(shown + time), 0.);
    }
}
