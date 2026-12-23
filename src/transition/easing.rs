//! Bounded timing for visible changes. Each frame samples a clock, so a slow
//! refresh skips ahead without changing the travel time or the destination.
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug)]
pub(crate) enum Curve {
    Open,
    Close,
    Reflow,
    Release,
    Fade,
}

impl Curve {
    pub(crate) fn progress(self, elapsed: Duration, duration: Duration) -> f32 {
        if elapsed >= duration {
            return 1.;
        }
        if elapsed.is_zero() {
            return 0.;
        }
        let x = (elapsed.as_secs_f64() / duration.as_secs_f64()) as f32;
        // A fast response to a press, a gentler departure, and an even
        // crossfade. A released drag already has a direction and starts fast.
        let [x1, y1, x2] = match self {
            Self::Open => [0.21, 0.68, 0.19],
            Self::Close => [0.34, 0.09, 0.31],
            Self::Reflow => [0.26, 0.08, 0.22],
            Self::Release => [0.18, 0.82, 0.27],
            Self::Fade => return x * x * (3. - 2. * x),
        };
        // Solve the time axis of cubic-bezier(x1, y1, x2, 1). Positive
        // controls and a flat exit keep the result within both endpoints.
        let (mut low, mut high) = (0., 1.);
        for _ in 0..18 {
            let t = (low + high) * 0.5;
            let s = 1. - t;
            if t * (3. * s * (s * x1 + t * x2) + t * t) < x {
                low = t;
            } else {
                high = t;
            }
        }
        let s = 1. - (low + high) * 0.5;
        1. - s * s * (s + 3. * (1. - s) * (1. - y1))
    }
}

/// One scalar change. Reversals take less time when there is less ground
/// to cover. Repeated requests for the same end state need no new segment.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Segment {
    from: f32,
    pub(crate) to: f32,
    start: Instant,
    duration: Duration,
    curve: Curve,
}

impl Segment {
    pub(crate) fn new(
        from: f32,
        to: f32,
        start: Instant,
        duration: Duration,
        curve: Curve,
    ) -> Self {
        Self {
            from,
            to,
            start,
            duration,
            curve,
        }
    }

    pub(crate) fn reveal(from: f32, open: bool, start: Instant, duration: Duration) -> Self {
        let (to, curve) = if open {
            (1., Curve::Open)
        } else {
            (0., Curve::Close)
        };
        let distance = (to - from).abs().min(1.);
        Self::new(from, to, start, duration.mul_f32(distance.sqrt()), curve)
    }

    /// The same change, beginning at `start`.
    pub(crate) fn starting(self, start: Instant) -> Self {
        Self { start, ..self }
    }

    pub(crate) fn active(&self, now: Instant) -> bool {
        self.from != self.to && now.saturating_duration_since(self.start) < self.duration
    }

    pub(crate) fn at(&self, now: Instant) -> f32 {
        if !self.active(now) {
            return self.to;
        }
        let t = self
            .curve
            .progress(now.saturating_duration_since(self.start), self.duration);
        self.from + (self.to - self.from) * t
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curves_are_bounded_monotone_and_finish_on_time() {
        let duration = Duration::from_millis(245);
        for curve in [
            Curve::Open,
            Curve::Close,
            Curve::Reflow,
            Curve::Release,
            Curve::Fade,
        ] {
            assert_eq!(curve.progress(Duration::ZERO, duration), 0.);
            assert_eq!(curve.progress(Duration::ZERO, Duration::ZERO), 1.);
            let mut last = 0.;
            for step in 1..=1_000 {
                let next = curve.progress(duration * step / 1000, duration);
                assert!(
                    (last..=1.).contains(&next),
                    "{curve:?} at {step}: {last} → {next}"
                );
                last = next;
            }
            assert_eq!(last, 1.);
            assert_eq!(curve.progress(duration * 8, duration), 1.);
        }
    }

    #[test]
    fn a_short_reversal_has_a_shorter_trip_and_exact_endpoints() {
        let start = Instant::now();
        let duration = Duration::from_millis(220);
        let reversed = Segment::reveal(0.25, false, start, duration);
        assert_eq!(reversed.at(start), 0.25);
        assert!(reversed.at(start + duration / 3) < 0.25);
        assert_eq!(reversed.at(start + duration / 2), 0.);
        assert!(!reversed.active(start + duration / 2));
    }
}
