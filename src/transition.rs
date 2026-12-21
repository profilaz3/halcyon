//! Shared timing for one-shot desktop and Settings edits.
//! No clocks live here. A caller owns the frame subscription only while active.
pub(crate) mod easing;
use crate::drawer::Widget;
use easing::Curve;
use std::time::{Duration, Instant};

const ARRANGE: Duration = Duration::from_millis(184);

pub(crate) struct Transition<T> {
    pub(crate) start: Instant,
    duration: Duration,
    from: T,
    pub(crate) shown: T,
    to: T,
}

impl<T: Copy + PartialEq> Transition<T> {
    pub(crate) fn retarget(
        track: &mut Option<Box<Self>>,
        from: T,
        to: T,
        start: Instant,
        duration: Duration,
    ) {
        if from == to || track.as_ref().is_some_and(|edit| edit.to == to) {
            return;
        }
        // Resume from the last presented frame, even if a slider or
        // repeated arrow keys get ahead of the next draw.
        let from = track.as_ref().map_or(from, |edit| edit.shown);
        *track = (from != to).then(|| {
            Box::new(Self {
                start,
                duration,
                from,
                to,
                shown: from,
            })
        });
    }

    pub(crate) fn advance(
        track: &mut Option<Box<Self>>,
        now: Instant,
        curve: Curve,
        sample: impl FnOnce(&T, &T, f32) -> T,
    ) {
        let Some(edit) = track else { return };
        let elapsed = now.saturating_duration_since(edit.start);
        if elapsed >= edit.duration {
            *track = None;
        } else {
            let t = curve.progress(elapsed, edit.duration);
            edit.shown = sample(&edit.from, &edit.to, t);
        }
    }
}

// Position and size of a visible card in Arrange. Hidden cards never
// interpolate from or to a placeholder origin on another display.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BoxOnScreen {
    pub at: [f32; 2],
    pub size: [f32; 2],
}

pub(crate) type Positions = [Option<BoxOnScreen>; Widget::ALL.len()];

fn between(from: &Positions, to: &Positions, t: f32) -> Positions {
    let pair = |a: [f32; 2], b: [f32; 2]| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t);
    std::array::from_fn(|i| match (from[i], to[i]) {
        (Some(a), Some(b)) => Some(BoxOnScreen {
            at: pair(a.at, b.at),
            size: pair(a.size, b.size),
        }),
        _ => to[i],
    })
}

#[derive(Default)]
pub(crate) struct Movement {
    track: Option<Box<Transition<Positions>>>,
}
impl Movement {
    pub(crate) fn active(&self) -> bool {
        self.track.is_some()
    }

    pub(crate) fn advance(&mut self, now: Instant) {
        Transition::advance(&mut self.track, now, Curve::Reflow, between);
    }

    #[cfg(test)]
    pub(crate) fn at_fraction(&self, part: u32) -> Instant {
        self.track.as_ref().unwrap().start + ARRANGE / part
    }
    pub(crate) fn shown(&self, w: Widget) -> Option<BoxOnScreen> {
        let motion = self.track.as_ref()?;
        let i = w as usize;
        (motion.from[i] != motion.to[i] && motion.to[i].is_some())
            .then_some(motion.shown[i])
            .flatten()
    }

    pub(crate) fn move_cards(&mut self, before: Positions, after: Positions, now: Instant) {
        if !before
            .iter()
            .zip(&after)
            .any(|(a, b)| a.is_some() && b.is_some() && a != b)
        {
            return;
        }
        Transition::retarget(&mut self.track, before, after, now, ARRANGE);
    }

    pub(crate) fn stop_moving(&mut self) {
        self.track = None;
    }
}
