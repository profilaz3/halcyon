//! One bounded timeline for the outline and a separate one for card height.
//! Reversing direction starts at the current position and has no inertia.
use crate::transition::easing::{Curve, Segment};
use std::time::{Duration, Instant};

const OPEN: Duration = Duration::from_millis(265);
const CLOSE: Duration = Duration::from_millis(215);
const RESIZE: Duration = Duration::from_millis(212);

#[derive(Debug)]
pub struct Motion {
    pub value: f32,
    change: Segment,
    last: Instant,
    pixels: bool,
}

impl Motion {
    pub fn new(now: Instant) -> Self {
        Self {
            value: 0.,
            change: Segment::reveal(0., false, now, CLOSE),
            last: now,
            pixels: false,
        }
    }
    pub fn pixels(value: f32, now: Instant) -> Self {
        Self {
            value,
            change: Segment::new(value, value, now, RESIZE, Curve::Reflow),
            last: now,
            pixels: true,
        }
    }
    pub fn active(&self) -> bool {
        self.value != self.change.to
    }
    pub fn target(&self) -> f32 {
        self.change.to
    }
    pub fn retarget(&mut self, target: f32, animate: bool, now: Instant) {
        self.advance(now);
        let target = target.max(0.);
        if !animate {
            self.value = target;
            self.change = Segment::new(target, target, self.last, Duration::ZERO, Curve::Reflow);
        } else if target != self.target() {
            self.change = if self.pixels {
                Segment::new(self.value, target, self.last, RESIZE, Curve::Reflow)
            } else {
                let open = target > 0.;
                Segment::reveal(self.value, open, self.last, if open { OPEN } else { CLOSE })
            };
        }
    }
    pub fn advance(&mut self, now: Instant) {
        if now >= self.last {
            self.last = now;
            self.value = self.change.at(now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    #[test]
    fn reversal_starts_at_the_same_position_and_moves_back_immediately() {
        let t = Instant::now();
        let mut m = Motion::new(t);
        m.retarget(1., true, t);
        m.advance(t + Duration::from_millis(90));
        let before = m.value;
        m.retarget(0., true, t + Duration::from_millis(90));
        assert_eq!(m.value, before);
        m.advance(t + Duration::from_millis(106));
        assert!(m.value > 0. && m.value < before);
        m.advance(t + Duration::from_millis(90) + CLOSE);
        assert!(!m.active());
        assert_eq!(m.value, 0.);
    }
    #[test]
    fn loading_repeated_targets_and_old_frames_cannot_restart_a_resize() {
        let t = Instant::now();
        let mut m = Motion::pixels(187., t);
        m.retarget(410., true, t);
        m.retarget(410., true, t + RESIZE / 2);
        let shown = m.value;
        assert!(shown > 187. && shown < 410.);
        m.advance(t);
        assert_eq!(m.value, shown);
        m.advance(t + RESIZE);
        assert_eq!(m.value, 410.);
        assert!(!m.active());
        m.retarget(70., true, t + RESIZE);
        m.advance(t + RESIZE + RESIZE / 3);
        m.retarget(70., false, t);
        assert_eq!(m.value, 70.);
        assert!(!m.active());
    }
    #[test]
    fn settles_independently_of_refresh_rate() {
        for hz in [30, 60, 120, 144, 240] {
            let t = Instant::now();
            let mut m = Motion::new(t);
            m.retarget(1., true, t);
            let mut previous = 0.;
            for frame in 1..=hz {
                m.advance(t + Duration::from_secs_f32(frame as f32 / hz as f32));
                assert!(m.value >= previous && m.value <= 1.);
                previous = m.value;
            }
            assert!(!m.active());
            assert_eq!(m.value, 1.);
        }
    }
    #[test]
    fn reduced_motion_and_resume_do_not_keep_frames_alive() {
        let t = Instant::now();
        let mut m = Motion::new(t);
        m.retarget(1., false, t);
        assert_eq!(m.value, 1.);
        assert!(!m.active());
        m.retarget(0., true, t);
        m.advance(t + Duration::from_secs(7200));
        assert_eq!(m.value, 0.);
        assert!(!m.active());
    }
}
