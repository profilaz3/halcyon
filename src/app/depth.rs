//! Runtime ownership for the prepared Clock frame. Observations and raster
//! completions are fenced independently from ordinary widget/provider updates.
//! A picture nobody has analysed yet shows the plain clock; once the scene
//! model is installed, it is analysed once and the clock is drawn again.
use super::*;
use crate::desktop::wallpaper::{BgEntry, BgSource, media::worker};
use cosmic::iced::widget::image::{Handle, Image};
use tokio::sync::watch;

#[derive(Default)]
pub(super) struct State {
    observed: Option<(u64, String)>,
    pub entry: Option<BgEntry>,
    watched_picture: Option<std::path::PathBuf>,
    id: u64,
    key: Option<Vec<u8>>,
    cancel: Option<watch::Sender<bool>>,
    pub image: Option<Handle>,
    /// The same cut clock as pixels, for behind the rain glass.
    pub pixels: Option<std::sync::Arc<crate::desktop::wallpaper::media::Pixels>>,
    /// The picture being analysed, by content, and how to stop it.
    analysing: Option<(String, watch::Sender<bool>)>,
    /// Pictures whose analysis failed, and when to try each again.
    failed: std::collections::HashMap<String, Retry>,
    /// The observation whose cut clock stays shown across a wallpaper
    /// change, until the new picture's clock is drawn.
    holding: Option<(u64, String)>,
    /// The shown cut clock is the old wallpaper's, kept until the next
    /// render for the new one completes.
    held: bool,
    /// The request in flight: its picture's stamp and verdict basis.
    asked: Option<(u64, Asked)>,
    /// What the last answer found for its picture file, so the next
    /// minute's worker neither reads and hashes the picture again nor
    /// judges the same day twice.
    seen: Option<(Asked, crate::depth::Found)>,
    /// The last request without its time, so a new minute keeps showing the
    /// cut clock until the next one is drawn.
    shape: Option<Vec<u8>>,
    /// The wallpaper is being looked up.
    observing: bool,
}

/// How long a failed analysis waits before each new try. After the last,
/// the picture is not tried again until restart.
const RETRY_AFTER: [Duration; 3] = [
    Duration::from_secs(60),
    Duration::from_secs(5 * 60),
    Duration::from_secs(30 * 60),
];

/// A picture whose analysis failed.
#[derive(Clone, Copy, Debug)]
struct Retry {
    failures: usize,
    /// When to try again; `None` is not again until restart.
    next: Option<Instant>,
}
impl Retry {
    fn due(&self, now: Instant) -> bool {
        self.next.is_some_and(|next| now >= next)
    }
}

/// The picture file a request named, by stamp, and its verdict basis.
#[derive(Clone, PartialEq)]
struct Asked {
    stamp: crate::depth::Stamp,
    basis: Vec<u8>,
}

/// What the app tells the worker about `request`'s picture, and whether
/// the worker is needed at all: an answer judged today, for this same
/// file, frame and style, without a cut clock stays without one until
/// something changes.
fn seen_for(
    seen: Option<&(Asked, crate::depth::Found)>,
    asked: &Asked,
) -> (Option<crate::depth::Found>, bool) {
    use crate::depth::Found;
    let Some((before, found)) = seen.filter(|(before, _)| before.stamp == asked.stamp) else {
        return (None, true);
    };
    match found {
        Found::Judged { judgement, .. } if before.basis == asked.basis => (
            Some(found.clone()),
            judgement.verdict == crate::depth::scene::Verdict::Works,
        ),
        // Another frame, style or day: the picture is the same, the
        // verdict is judged again.
        Found::Judged { key, .. } => (Some(Found::Unknown { key: key.clone() }), true),
        found => (Some(found.clone()), true),
    }
}
fn trace(message: impl std::fmt::Display) {
    if std::env::var_os("HALCYON_DEPTH_TRACE").is_some()
        && std::env::var_os("DESKTOP_CARDS_DESKTOP_ROOT").is_some()
    {
        eprintln!("Depth probe: {message}");
    }
}
fn full_output_scale(screen: [f32; 2], logical: (i32, i32), pixels: (i32, i32)) -> Option<f32> {
    // xdg-output rounds logical dimensions to integers, while the measured
    // layer area retains fractional scale precision. `screen` is the whole
    // output (panel space added back by `clock_spot`); permit only that
    // rounding.
    if (screen[0] - logical.0 as f32).abs() >= 1. || (screen[1] - logical.1 as f32).abs() >= 1. {
        return None;
    }
    [1., 1.5, 2.].into_iter().find(|scale| {
        (pixels.0 as f32 - screen[0] * scale).abs() <= 1.
            && (pixels.1 as f32 - screen[1] * scale).abs() <= 1.
    })
}
impl State {
    fn cancel(&mut self) {
        self.restart(false);
        self.shape = None;
    }
    /// Stops the render in flight. `keep` leaves the clock shown until the
    /// next one arrives, for a request that changed only its time.
    fn restart(&mut self, keep: bool) {
        if let Some(sender) = self.cancel.take() {
            sender.send_replace(true);
        }
        self.id = self.id.wrapping_add(1);
        self.key = None;
        if !keep {
            self.image = None;
            self.pixels = None;
            self.held = false;
        }
    }
    pub fn invalidate(&mut self) {
        self.cancel();
        self.observed = None;
        self.entry = None;
        self.observing = false;
        self.holding = None;
    }
    /// The wallpaper changed: look it up again, but keep the cut clock
    /// shown, so the plain clock never flashes in front of the scene. The
    /// new picture's clock replaces it, or a plain one when it has none.
    pub fn wallpaper_changed(&mut self) {
        let holding = self.observed.take().filter(|_| self.image.is_some());
        let kept = (self.image.take(), self.pixels.take());
        self.invalidate();
        if let Some(observation) = holding {
            self.holding = Some(observation);
            (self.image, self.pixels) = kept;
        }
    }
    /// Starts looking up the wallpaper for `observation`. A clock held for
    /// the same output and display layout stays until the new one is drawn.
    fn start_observing(&mut self, observation: (u64, String)) {
        let keep = self.holding.take().as_ref() == Some(&observation);
        let kept = keep.then(|| (self.image.take(), self.pixels.take()));
        self.invalidate();
        if let Some((image, pixels)) = kept {
            self.image = image;
            self.pixels = pixels;
            self.held = self.image.is_some();
        }
        self.observed = Some(observation);
        self.observing = true;
    }
    /// Whether a cut clock is on its way and none is shown yet.
    pub fn waiting(&self) -> bool {
        self.pixels.is_none() && (self.observing || self.cancel.is_some())
    }
    pub fn observe(&mut self, id: u64, entry: Option<BgEntry>) {
        trace(format!(
            "observe {id}/{} present={}",
            self.id,
            entry.is_some()
        ));
        if id == self.id {
            self.observing = false;
            self.watched_picture = entry.as_ref().and_then(|e| match &e.source {
                BgSource::Path(p) => Some(p.clone()),
                _ => None,
            });
            self.entry = entry;
        }
    }
    /// Shows a finished render. Returns a picture to analyse when it is one
    /// nobody has analysed yet.
    pub fn complete(
        &mut self,
        id: u64,
        rendered: Option<crate::depth::Rendered>,
    ) -> Option<String> {
        self.complete_at(id, rendered, Instant::now())
    }
    fn complete_at(
        &mut self,
        id: u64,
        rendered: Option<crate::depth::Rendered>,
        now: Instant,
    ) -> Option<String> {
        trace(format!(
            "ready {id}/{} pixels={}",
            self.id,
            rendered.as_ref().is_some_and(|r| r.pixels.is_some())
        ));
        if id != self.id {
            return None;
        }
        self.cancel = None;
        self.held = false;
        if let (Some((asked_id, asked)), Some(rendered)) = (self.asked.take(), rendered.as_ref())
            && asked_id == id
        {
            self.seen = Some((asked, rendered.found.clone()));
        }
        let rendered = rendered.unwrap_or(crate::depth::Rendered {
            found: crate::depth::Found::Ridge,
            pixels: None,
        });
        self.pixels = rendered.pixels.map(std::sync::Arc::new);
        self.image = self
            .pixels
            .as_ref()
            .map(|p| Handle::from_rgba(p.width, p.height, p.rgba.clone()));
        match rendered.found {
            crate::depth::Found::Unknown { key }
                if self.failed.get(&key).is_none_or(|retry| retry.due(now))
                    && self.analysing.as_ref().is_none_or(|(k, _)| *k != key) =>
            {
                Some(key)
            }
            // In use, so pruning keeps it.
            crate::depth::Found::Judged { key, .. } => {
                if let Some(root) = crate::depth::cache::root() {
                    crate::depth::cache::touch(&root, &key);
                }
                None
            }
            _ => None,
        }
    }
    /// An analysis ended. Returns whether the clock should be drawn again.
    pub fn analysed(
        &mut self,
        key: &str,
        result: Result<(), crate::depth::analyse::Failure>,
    ) -> bool {
        self.analysed_at(key, result, Instant::now())
    }
    /// A failure is tried again after a while (`RETRY_AFTER`), unless the
    /// picture is one this can never read.
    fn analysed_at(
        &mut self,
        key: &str,
        result: Result<(), crate::depth::analyse::Failure>,
        now: Instant,
    ) -> bool {
        if self.analysing.as_ref().is_none_or(|(k, _)| k != key) {
            return false;
        }
        self.analysing = None;
        if let Err(failure) = result {
            if self.failed.len() >= 64 && !self.failed.contains_key(key) {
                self.failed.clear();
            }
            let failures = self.failed.get(key).map_or(0, |retry| retry.failures) + 1;
            let next = (failure != crate::depth::analyse::Failure::Picture)
                .then(|| RETRY_AFTER.get(failures - 1).map(|wait| now + *wait))
                .flatten();
            trace(format!(
                "analysis of {key} failed ({failure:?}), retry {next:?}"
            ));
            self.failed.insert(key.to_owned(), Retry { failures, next });
            return false;
        }
        self.failed.remove(key);
        self.key = None;
        true
    }
    pub fn picture(&self) -> Option<std::path::PathBuf> {
        self.watched_picture.clone()
    }
    /// The picture file the clock is drawn over.
    fn scene_picture(&self) -> Option<std::path::PathBuf> {
        match &self.entry.as_ref()?.source {
            BgSource::Path(path) => Some(path.clone()),
            _ => None,
        }
    }
}
impl Cards {
    pub(super) fn depth_sync(&mut self) -> Task<Message> {
        if !self.output_known
            || self.layout_editor.active
            || !self.config.widget_visible(Widget::Clock)
            || !crate::depth::eligible(&self.config)
            || !self.widget_available(Widget::Clock)
        {
            self.depth.invalidate();
            return Task::none();
        }
        let Some(output) = self
            .widget_output(Widget::Clock)
            .and_then(|o| o.name())
            .map(str::to_owned)
        else {
            self.depth.invalidate();
            return Task::none();
        };
        let observation = (self.display_generation, output.clone());
        if self.depth.observed.as_ref() != Some(&observation) {
            self.depth.start_observing(observation);
            let id = self.depth.id;
            return cosmic::task::future(async move {
                let (send, receive) = tokio::sync::oneshot::channel();
                worker::prepare_static(move || {
                    let _ = send.send(crate::depth::observe(&output));
                })
                .await;
                Message::DepthObserved(id, receive.await.ok().flatten())
            });
        }
        let Some(entry) = self.depth.entry.clone() else {
            return Task::none();
        };
        // The wallpaper covers the whole output, so the clock is cut where it
        // lies on the whole output: panels that keep space move the area
        // widgets use off its corner.
        let Some((output, full, inset)) = self.clock_spot() else {
            self.depth.cancel();
            return Task::none();
        };
        let Some(scale) = output.info.logical_size.and_then(|logical| {
            let mode = output.info.modes.iter().find(|m| m.current)?;
            let mut pixels = mode.dimensions;
            use cosmic::cctk::sctk::reexports::client::protocol::wl_output::Transform;
            if matches!(
                output.info.transform,
                Transform::_90 | Transform::_270 | Transform::Flipped90 | Transform::Flipped270
            ) {
                pixels = (pixels.1, pixels.0);
            }
            full_output_scale(full, logical, pixels)
        }) else {
            self.depth.cancel();
            return Task::none();
        };
        let placed = self.placed_position(Widget::Clock).map(f32::round);
        let frame = crate::depth::Frame {
            screen: full,
            origin: [inset[0] + placed[0], inset[1] + placed[1]],
            size: self.widget_size(Widget::Clock),
            scale,
        };
        let Some(mut request) =
            crate::depth::Request::new(&self.config, frame, entry, self.clock_at.naive_local())
                .map(|r| r.with_scenes(crate::depth::cache::root()))
        else {
            self.depth.cancel();
            return Task::none();
        };
        request.backdrop = self.clock_backdrop.luminance;
        let asked = match &request.background.source {
            BgSource::Path(path) => crate::depth::Stamp::at(path)
                .zip(request.basis())
                .map(|(stamp, basis)| Asked { stamp, basis }),
            _ => None,
        };
        let mut needed = true;
        if let Some(asked) = &asked {
            let (found, worker) = seen_for(self.depth.seen.as_ref(), asked);
            needed = worker;
            request.seen = Some(crate::depth::Seen {
                stamp: asked.stamp,
                found,
            });
        }
        trace(format!("frame {:?}", request.frame));
        let Ok(bytes) = serde_json::to_vec(&request) else {
            return Task::none();
        };
        // What an answer found is a hint for the worker, not part of what is
        // asked: recording it must not ask again or drop the shown clock.
        // The file's stamp stays, so an edited picture is asked for again.
        let asking = crate::depth::Request {
            seen: request.seen.as_ref().map(|seen| crate::depth::Seen {
                stamp: seen.stamp,
                found: None,
            }),
            ..request.clone()
        };
        let Ok(key) = serde_json::to_vec(&asking) else {
            return Task::none();
        };
        if self.depth.key.as_ref() == Some(&key) {
            return Task::none();
        }
        let shape = serde_json::to_vec(&crate::depth::Request {
            time: String::new(),
            ..asking
        })
        .ok();
        let keep = (shape.is_some() && self.depth.shape == shape) || self.depth.held;
        if !needed {
            // Today's verdict for this picture, frame and style shows the
            // plain clock; nothing to draw until one of them changes.
            self.depth.cancel();
            self.depth.key = Some(key);
            return Task::none();
        }
        self.depth.restart(keep);
        self.depth.shape = shape;
        self.depth.key = Some(key);
        let id = self.depth.id;
        self.depth.asked = asked.map(|asked| (id, asked));
        let (send, cancel) = watch::channel(false);
        self.depth.cancel = Some(send);
        cosmic::task::future(async move {
            Message::DepthReady(id, worker::render_scene(bytes, cancel).await)
        })
    }
    /// Analyses the shown picture, whose content is `key`, when the scene
    /// model is installed. Settings may be analysing it too; the cache's
    /// claim makes one wait for the other.
    pub(super) fn depth_analyse(&mut self, key: String) -> Task<Message> {
        use crate::depth::{analyse, cache, model};
        let source = model::pinned();
        let (Some(path), Some(root), Some(picture)) =
            (model::path(), cache::root(), self.depth.scene_picture())
        else {
            return Task::none();
        };
        if !model::installed(&path, &source) {
            return Task::none();
        }
        if let Some((_, old)) = self.depth.analysing.take() {
            old.send_replace(true);
        }
        let (send, cancel) = watch::channel(false);
        self.depth.analysing = Some((key.clone(), send));
        trace(format!("analyse {key}"));
        cosmic::task::future(async move {
            let result = analyse::analyse_once(&key, &picture, &path, &source, root, cancel)
                .await
                .map(|_| ());
            Message::DepthAnalysed(key, result)
        })
    }
    pub(super) fn depth_view(&self) -> Option<Element<'static, Message>> {
        let handle = self.depth.image.as_ref()?;
        if self.layout_editor.active || self.config.recipes.clock.is_some() {
            return None;
        }
        let size = self.widget_size(Widget::Clock);
        Some(
            Image::new(handle.clone())
                .width(size[0])
                .height(size[1])
                .content_fit(cosmic::iced::ContentFit::Fill)
                .into(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::depth::analyse::Failure;
    fn lit() -> crate::depth::Rendered {
        crate::depth::Rendered {
            found: crate::depth::Found::Ridge,
            pixels: Some(crate::desktop::wallpaper::media::Pixels {
                width: 1,
                height: 1,
                rgba: vec![255; 4],
            }),
        }
    }
    fn unknown(key: &str) -> Option<crate::depth::Rendered> {
        Some(crate::depth::Rendered {
            found: crate::depth::Found::Unknown { key: key.into() },
            pixels: None,
        })
    }
    #[test]
    fn own_wallpaper_desktop_analyses_each_unknown_picture_once() {
        let mut state = State::default();
        state.observe(
            state.id,
            Some(BgEntry::new("all", BgSource::Path("own.png".into()))),
        );
        assert_eq!(state.scene_picture(), Some("own.png".into()));
        // An unknown picture shows the plain clock and asks for analysis.
        assert_eq!(state.complete(state.id, unknown("a")), Some("a".into()));
        assert!(state.image.is_none());
        let (send, cancel) = watch::channel(false);
        state.analysing = Some(("a".into(), send));
        // Not again while it runs.
        assert_eq!(state.complete(state.id, unknown("a")), None);
        // An answer for a picture no longer analysed changes nothing.
        assert!(!state.analysed("b", Ok(())));
        // Done: the clock is drawn again from the kept analysis.
        state.key = Some(vec![1]);
        assert!(state.analysed("a", Ok(())));
        assert!(state.key.is_none() && state.analysing.is_none());
        assert!(!*cancel.borrow());
        // A picture this can't read is not tried again.
        let (send, _cancel) = watch::channel(false);
        state.analysing = Some(("c".into(), send));
        assert!(!state.analysed("c", Err(Failure::Picture)));
        assert_eq!(state.complete(state.id, unknown("c")), None);
        // Ridge and judged pictures never ask.
        assert_eq!(state.complete(state.id, Some(lit())), None);
        assert!(state.image.is_some());
    }
    #[test]
    fn d4_a_failed_analysis_is_tried_again_with_bounded_backoff() {
        let mut state = State::default();
        let start = Instant::now();
        let mut now = start;
        let fail = |state: &mut State, now: Instant, failure: Failure| {
            assert_eq!(
                state.complete_at(state.id, unknown("a"), now),
                Some("a".into()),
                "asked to analyse again"
            );
            let (send, _cancel) = watch::channel(false);
            state.analysing = Some(("a".into(), send));
            assert!(!state.analysed_at("a", Err(failure), now));
        };
        for wait in RETRY_AFTER {
            fail(&mut state, now, Failure::Stopped);
            // Not before the wait is over.
            now += wait - Duration::from_secs(1);
            assert_eq!(state.complete_at(state.id, unknown("a"), now), None);
            now += Duration::from_secs(1);
        }
        // The last try fails too: no more until restart.
        fail(&mut state, now, Failure::Disk);
        now += Duration::from_secs(24 * 3600);
        assert_eq!(state.complete_at(state.id, unknown("a"), now), None);
        // Success clears the record, so a later failure starts over.
        let mut state = State::default();
        fail(&mut state, start, Failure::Model);
        let later = start + RETRY_AFTER[0];
        assert_eq!(
            state.complete_at(state.id, unknown("a"), later),
            Some("a".into())
        );
        let (send, _cancel) = watch::channel(false);
        state.analysing = Some(("a".into(), send));
        assert!(state.analysed_at("a", Ok(()), later));
        assert!(state.failed.is_empty());
    }
    #[test]
    fn d3_a_wallpaper_change_keeps_the_cut_clock_until_the_new_one_is_drawn() {
        let observation = (3, "DP-1".to_string());
        let mut state = State::default();
        state.start_observing(observation.clone());
        state.observe(
            state.id,
            Some(BgEntry::new("all", BgSource::Path("mountains.png".into()))),
        );
        state.complete(state.id, Some(lit()));
        assert!(state.image.is_some());
        // The wallpaper file changes: the cut clock stays while the new
        // picture is looked up and drawn, also behind the rain glass.
        state.wallpaper_changed();
        assert!(state.image.is_some() && state.pixels.is_some());
        assert!(!state.waiting());
        state.start_observing(observation.clone());
        assert!(state.image.is_some() && state.held);
        state.observe(
            state.id,
            Some(BgEntry::new("all", BgSource::Path("lake.png".into()))),
        );
        // The new render starts (a new request shape) and keeps it shown.
        state.restart(state.held);
        assert!(state.image.is_some());
        // A stale answer changes nothing; the new one replaces it.
        assert_eq!(state.complete(state.id.wrapping_sub(1), None), None);
        assert!(state.image.is_some());
        state.complete(state.id, unknown("lake"));
        assert!(state.image.is_none() && !state.held);

        // The clock moved to another output: nothing is held.
        let mut state = State::default();
        state.start_observing(observation.clone());
        state.complete(state.id, Some(lit()));
        state.wallpaper_changed();
        state.start_observing((4, "DP-2".into()));
        assert!(state.image.is_none());
        // Depth turned off after the change: nothing is held either.
        let mut state = State::default();
        state.start_observing(observation.clone());
        state.complete(state.id, Some(lit()));
        state.wallpaper_changed();
        state.invalidate();
        state.start_observing(observation);
        assert!(state.image.is_none());
        // Without a cut clock there is nothing to hold.
        let mut state = State::default();
        state.wallpaper_changed();
        assert!(state.holding.is_none());
    }
    #[test]
    fn fb14_arrange_retires_depth_without_changing_clock_input() {
        if crate::displays::test_support::isolated(
            "app::depth::tests::fb14_arrange_retires_depth_without_changing_clock_input",
        ) {
            return;
        }
        let mut config = Config::default();
        config.clock.depth = true;
        config.clock.surface = Some(crate::widget_style::resolver::ClockSurface::None);
        let (mut cards, _) = Cards::init(Core::default(), config);
        let _wire = cards.test_output_ready();
        let menu = cards.card_input_rects(Widget::Clock);
        assert!(!menu.is_empty());
        cards.depth.complete(cards.depth.id, Some(lit()));
        assert!(cards.depth_view().is_some());
        assert_eq!(cards.card_input_rects(Widget::Clock), menu);
        cards.layout_editor.active = true;
        assert!(cards.depth_view().is_none());
        let _ = cards.depth_sync();
        assert!(cards.depth.image.is_none());
    }
    #[test]
    fn fb14_fractional_output_rounding_is_allowed_but_panel_insets_are_not() {
        assert_eq!(
            full_output_scale([853.3333, 533.3333], (853, 533), (1280, 800)),
            Some(1.5)
        );
        assert_eq!(
            full_output_scale([640., 400.], (640, 400), (1280, 800)),
            Some(2.)
        );
        assert_eq!(
            full_output_scale([853.3333, 525.3333], (853, 533), (1280, 800)),
            None
        );
        assert_eq!(
            full_output_scale([1024., 640.], (1024, 640), (1280, 800)),
            None
        );
    }
    #[test]
    fn fb14_stale_depth_observations_and_pixels_cannot_restore_cancelled_frames() {
        let mut state = State::default();
        let id = state.id;
        let entry = BgEntry::new("all", BgSource::Path("first.png".into()));
        state.observe(id, Some(entry));
        assert!(state.entry.is_some());
        let (sender, mut receiver) = watch::channel(false);
        state.cancel = Some(sender);
        state.invalidate();
        assert_eq!(
            state.picture(),
            Some("first.png".into()),
            "invalidating a frame must not restart the source subscription"
        );
        assert!(*receiver.borrow_and_update());
        state.observe(
            id,
            Some(BgEntry::new("all", BgSource::Path("stale.png".into()))),
        );
        state.complete(id, Some(lit()));
        assert!(state.entry.is_none() && state.image.is_none());
        state.complete(state.id, Some(lit()));
        assert!(state.image.is_some());
        state.invalidate();
        assert!(state.image.is_none());
    }

    #[test]
    fn the_next_minute_reuses_what_was_found_for_the_same_file_and_day() {
        use crate::depth::{Found, Stamp, scene};
        let stamp = Stamp {
            device: 1,
            inode: 2,
            size: 3,
            modified: 4,
            changed: 5,
        };
        let asked = Asked {
            stamp,
            basis: b"day one".to_vec(),
        };
        let judged = |verdict| Found::Judged {
            key: "k".into(),
            judgement: scene::Judgement {
                verdict,
                confidence: 1.,
                suggested: None,
                reason: None,
                measures: Default::default(),
            },
        };
        // Nothing known yet.
        assert_eq!(seen_for(None, &asked), (None, true));
        // The answer is recorded for the request that asked.
        let mut state = State::default();
        state.asked = Some((state.id, asked.clone()));
        state.complete(
            state.id,
            Some(crate::depth::Rendered {
                found: judged(scene::Verdict::Works),
                pixels: None,
            }),
        );
        let seen = state.seen.clone().unwrap();
        assert!(seen.0 == asked);
        // Same file, frame, style and day: the worker draws without
        // judging again.
        assert_eq!(
            seen_for(Some(&seen), &asked),
            (Some(judged(scene::Verdict::Works)), true)
        );
        // Today's verdict shows the plain clock: no worker at all.
        let plain = (asked.clone(), judged(scene::Verdict::NeedsNudge));
        assert_eq!(
            seen_for(Some(&plain), &asked),
            (Some(judged(scene::Verdict::NeedsNudge)), false)
        );
        // Another day (or frame, or style): same picture, judged again.
        let tomorrow = Asked {
            basis: b"day two".to_vec(),
            ..asked.clone()
        };
        assert_eq!(
            seen_for(Some(&plain), &tomorrow),
            (Some(Found::Unknown { key: "k".into() }), true)
        );
        // Another file: nothing reused.
        let replaced = Asked {
            stamp: Stamp {
                changed: 6,
                ..stamp
            },
            ..asked
        };
        assert_eq!(seen_for(Some(&plain), &replaced), (None, true));
    }

    /// The Ridge desktop with a top panel that keeps 40 px, the clock where
    /// the Ridge setup puts it, and `effect` playing.
    fn ridge_desktop(effect: crate::rain::Effect) -> (Cards, crate::displays::test_support::Wire) {
        use crate::displays::{OutputEvent, test_support::info};
        use crate::widget_style::resolver::{ClockFace, ClockSurface, ClockWeight};
        let root =
            std::path::PathBuf::from(std::env::var_os("DESKTOP_CARDS_DESKTOP_ROOT").unwrap());
        let picture = root.join("ridge.png");
        std::fs::write(&picture, crate::depth::PICTURE).unwrap();
        let mut entry = BgEntry::new("all", BgSource::Path(picture));
        entry.scaling_mode = crate::desktop::wallpaper::ScalingMode::Zoom;
        let cosmic = root.join("config/cosmic");
        let write = |namespace: &str, key: &str, value: &str| {
            let file = cosmic.join(namespace).join("v1").join(key);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, value).unwrap();
        };
        write(
            "com.system76.CosmicBackground",
            "all",
            &ron::to_string(&entry).unwrap(),
        );
        write("com.system76.CosmicPanel", "entries", "[\"Panel\"]");
        for (key, value) in [
            ("anchor", "Top"),
            ("exclusive_zone", "true"),
            ("autohide", "Never"),
            ("size", "XS"),
            ("margin", "6"),
            ("output", "All"),
        ] {
            write("com.system76.CosmicPanel.Panel", key, value);
        }
        let mut config = Config::default();
        config.clock.depth = true;
        config.clock.lighting = crate::depth::Lighting::Off;
        config.clock.face = Some(ClockFace::Digital);
        config.clock.surface = Some(ClockSurface::None);
        config.clock.weight = Some(ClockWeight::Bold);
        config.clock.show_date = false;
        config.clock.scale = 200;
        config.enabled_widgets = vec!["clock".into()];
        config.widget_positions.insert("clock".into(), [0.5, 0.2]);
        config.widget_sizes.insert("clock".into(), [800., 330.]);
        config.rain.enabled = true;
        config.rain.effect = effect;
        let (mut cards, _) = Cards::init(Core::default(), config);
        // How much of the time the ridge hides depends on its digits, and a
        // clock mostly hidden is drawn plain: a fixed time keeps the cut.
        let at = chrono::NaiveDate::from_ymd_opt(2026, 11, 13)
            .and_then(|day| day.and_hms_opt(10, 10, 0))
            .unwrap();
        cards.clock_at = chrono::TimeZone::from_local_datetime(&chrono::Local, &at)
            .single()
            .unwrap();
        cards.next_clock = std::time::Instant::now() + std::time::Duration::from_secs(3600);
        let wire = crate::displays::test_support::Wire::new();
        let mut output = info(Some("DP-1"), (1920, 1080));
        output.modes.push(cosmic::cctk::sctk::output::Mode {
            dimensions: (1920, 1080),
            refresh_rate: 60_000,
            current: true,
            preferred: true,
        });
        cards
            .displays
            .update(OutputEvent::Created(Some(output)), wire.output(1));
        let _ = cards.reconcile_output();
        // The panel keeps the top 40 px, so the area widgets use is shorter.
        cards.screen_size = [1920., 1040.];
        cards.output_known = true;
        let _ = cards.update(Message::RainLifecycle(crate::rain::lifecycle::State {
            ready: true,
            ..Default::default()
        }));
        cards.rain.ready_for_test();
        let _ = cards.update(Message::Preview);
        (cards, wire)
    }
    /// Runs the depth worker's steps in this process, as their messages.
    fn settle(cards: &mut Cards) -> crate::depth::Request {
        if cards.depth.observing {
            let id = cards.depth.id;
            let _ = cards.update(Message::DepthObserved(id, crate::depth::observe("DP-1")));
        }
        let mut request: crate::depth::Request =
            serde_json::from_slice(cards.depth.key.as_ref().expect("a cut clock is asked for"))
                .unwrap();
        // The key leaves out what was found; the worker is told it.
        let basis = request.basis().unwrap();
        if let Some(seen) = request.seen.as_mut() {
            let asked = Asked {
                stamp: seen.stamp,
                basis,
            };
            seen.found = seen_for(cards.depth.seen.as_ref(), &asked).0;
        }
        let id = cards.depth.id;
        let rendered = crate::depth::render_scene(&request);
        let _ = cards.update(Message::DepthReady(id, rendered));
        request
    }
    /// Ink of the uncut clock that the cut one hides, and ink both keep.
    fn hidden_and_kept(
        request: &crate::depth::Request,
        cut: &crate::desktop::wallpaper::media::Pixels,
    ) -> (usize, usize) {
        let config = request.style_config().unwrap();
        let time =
            chrono::NaiveDateTime::parse_from_str(&request.time, "%Y-%m-%dT%H:%M:%S").unwrap();
        let plain = crate::depth::draw_plain(&config, &request.frame, time).unwrap();
        assert_eq!((plain.width, plain.height), (cut.width, cut.height));
        let mut hidden = 0;
        let mut kept = 0;
        for (p, c) in plain.rgba.chunks_exact(4).zip(cut.rgba.chunks_exact(4)) {
            if p[3] > 200 {
                if c[3] < 10 {
                    hidden += 1;
                } else if c[3] > 200 {
                    kept += 1;
                }
            }
        }
        (hidden, kept)
    }
    #[test]
    fn depth_clock_stays_behind_the_scene_with_every_effect_and_after_arrange() {
        if crate::displays::test_support::isolated(
            "app::depth::tests::depth_clock_stays_behind_the_scene_with_every_effect_and_after_arrange",
        ) {
            return;
        }
        use crate::rain::Effect;
        for effect in [Effect::Rain, Effect::Snow, Effect::Fog, Effect::Clouds] {
            let (mut cards, _wire) = ridge_desktop(effect);
            assert!(cards.rain.showing(), "{effect:?} plays");
            // The cut clock is on its way: the clock waits on its own
            // surface instead of standing uncut behind the glass.
            assert!(cards.depth.waiting(), "{effect:?}");
            assert!(!cards.clock_behind_glass(), "{effect:?}");
            let request = settle(&mut cards);
            // Cut where it lies on the whole output, below the panel.
            let placed = cards.placed_position(Widget::Clock).map(f32::round);
            assert_eq!(request.frame.screen, [1920., 1080.], "{effect:?}");
            assert_eq!(
                request.frame.origin,
                [placed[0], placed[1] + 40.],
                "{effect:?}"
            );
            let cut = cards.depth.pixels.clone().expect("Ridge keeps depth here");
            // The ridge hides part of the clock and leaves the rest.
            let (hidden, kept) = hidden_and_kept(&request, &cut);
            assert!(
                hidden > 2_000 && kept > 2_000,
                "{effect:?}: {hidden} hidden, {kept} kept"
            );
            // The cut clock, not a plain one, stands behind the glass.
            assert!(cards.clock_behind_glass(), "{effect:?}");
            let (_, behind) = cards.glass.picture.clone().unwrap();
            assert_eq!(behind.pixels, *cut, "{effect:?}");
            assert!(
                (behind.rect[1] - request.frame.origin[1] / 1080.).abs() < 1e-5,
                "{effect:?}: {:?}",
                behind.rect
            );
            // A new minute keeps the cut clock up while the next is drawn.
            cards.clock_at += chrono::Duration::minutes(1);
            let _ = cards.update(Message::Preview);
            assert!(
                cards.depth.pixels.is_some() && cards.clock_behind_glass(),
                "{effect:?}"
            );
            settle(&mut cards);
            assert!(cards.clock_behind_glass(), "{effect:?}");
            // Arrange shows the plain clock on its own surface to drag.
            cards.layout_editor.active = true;
            let _ = cards.update(Message::Preview);
            assert!(!cards.clock_behind_glass(), "{effect:?}");
            assert!(cards.depth_view().is_none() && cards.depth.image.is_none());
            assert!(cards.glass.picture.is_none(), "{effect:?}");
            // Moved and done: depth and glass come back at the new place.
            cards
                .config
                .widget_positions
                .insert("clock".into(), [0.5, 0.25]);
            cards.layout_editor.active = false;
            let _ = cards.update(Message::Preview);
            cards.rain.ready_for_test();
            let _ = cards.update(Message::Preview);
            assert!(
                !cards.clock_behind_glass(),
                "{effect:?}: no uncut clock first"
            );
            let moved = settle(&mut cards);
            assert!(
                moved.frame.origin[1] > request.frame.origin[1],
                "{effect:?}"
            );
            assert!(cards.clock_behind_glass(), "{effect:?}");
            let (_, behind) = cards.glass.picture.clone().unwrap();
            assert_eq!(behind.pixels, **cards.depth.pixels.as_ref().unwrap());
            assert!((behind.rect[1] - moved.frame.origin[1] / 1080.).abs() < 1e-5);
        }
    }
    #[test]
    fn a_recorded_answer_neither_asks_again_nor_drops_the_cut_clock() {
        if crate::displays::test_support::isolated(
            "app::depth::tests::a_recorded_answer_neither_asks_again_nor_drops_the_cut_clock",
        ) {
            return;
        }
        use crate::depth::Found;
        let (mut cards, _wire) = ridge_desktop(crate::rain::Effect::Rain);
        let first = settle(&mut cards);
        assert_eq!(first.seen.as_ref().unwrap().found, None);
        // The answer is recorded, and the update that recorded it asked for
        // nothing new: the cut clock stays and no worker runs.
        assert!(matches!(cards.depth.seen, Some((_, Found::Ridge))));
        assert!(cards.depth.cancel.is_none() && cards.depth.pixels.is_some());
        let key = cards.depth.key.clone();
        let _ = cards.update(Message::Preview);
        assert_eq!(cards.depth.key, key);
        assert!(cards.depth.cancel.is_none() && cards.depth.pixels.is_some());
        // The next minute keeps the cut clock up while its worker, told what
        // the picture is, draws the next one.
        cards.clock_at += chrono::Duration::minutes(1);
        let _ = cards.update(Message::Preview);
        assert!(cards.depth.cancel.is_some() && cards.depth.pixels.is_some());
        assert!(cards.clock_behind_glass());
        let next = settle(&mut cards);
        assert_eq!(next.seen.unwrap().found, Some(Found::Ridge));
        assert!(cards.depth.pixels.is_some() && cards.clock_behind_glass());
    }
    #[test]
    fn d3_the_desktop_never_shows_the_uncut_clock_while_a_new_wallpaper_is_read() {
        if crate::displays::test_support::isolated(
            "app::depth::tests::d3_the_desktop_never_shows_the_uncut_clock_while_a_new_wallpaper_is_read",
        ) {
            return;
        }
        for effect in [crate::rain::Effect::Rain, crate::rain::Effect::Fog] {
            let (mut cards, _wire) = ridge_desktop(effect);
            settle(&mut cards);
            assert!(cards.depth.pixels.is_some());
            let old = cards.depth.pixels.clone();
            // The wallpaper file is rewritten: through the lookup and the new
            // render, the clock on screen stays the cut one.
            let _ = cards.update(Message::WallpaperColorsChanged);
            assert!(
                cards.depth_view().is_some(),
                "{effect:?}: uncut clock shown"
            );
            assert!(cards.depth.observing);
            let id = cards.depth.id;
            let _ = cards.update(Message::DepthObserved(id, crate::depth::observe("DP-1")));
            assert!(cards.depth.cancel.is_some(), "the new clock is asked for");
            assert!(
                cards.depth_view().is_some(),
                "{effect:?}: uncut clock shown"
            );
            settle(&mut cards);
            let new = cards.depth.pixels.clone().expect("the new cut clock");
            assert!(!std::sync::Arc::ptr_eq(old.as_ref().unwrap(), &new));
            assert!(!cards.depth.held);
        }
    }
    #[test]
    fn depth_ignores_cosmic_bg_rewriting_the_same_pictures() {
        use super::super::rain::{Receipt, receipt};
        let seen = |text: &str, process| (Some(text.as_bytes().to_vec()), process);
        let before = seen("[(\"DP-1\", Path(\"/a.png\"))]", Some((10, 500)));
        // The rotation timer rewrites the same pictures from the same process.
        assert_eq!(receipt(Some(&before), &before.clone()), Receipt::Same);
        // A restarted cosmic-bg covers the effect: only the effect moves up.
        assert_eq!(
            receipt(
                Some(&before),
                &seen("[(\"DP-1\", Path(\"/a.png\"))]", Some((10, 900)))
            ),
            Receipt::Restarted
        );
        assert_eq!(
            receipt(Some(&before), &seen("[(\"DP-1\", Path(\"/a.png\"))]", None)),
            Receipt::Restarted
        );
        // Another picture is a wallpaper change.
        assert_eq!(
            receipt(
                Some(&before),
                &seen("[(\"DP-1\", Path(\"/b.png\"))]", Some((10, 500)))
            ),
            Receipt::Changed
        );
        assert_eq!(receipt(None, &before), Receipt::Changed);
    }

    /// The clock recipe the report came from: a face and a date, stacked.
    fn face_and_date() -> crate::recipes::Recipe {
        serde_json::from_value(serde_json::json!({
            "version": 1,
            "id": "r-6e1beedf0418a1000575316a47514616",
            "revision": "e8c8e85fd20d86ed08ff1e9724cf9669dcb16087d213d14e209f680730f77620",
            "name": "My clock",
            "kind": "clock",
            "parts": ["face", "date"],
            "caption": "Make room for today",
            "compact": "stack",
            "wide": "stack"
        }))
        .unwrap()
    }
    #[test]
    fn clock_date_follows_show_the_date_on_every_clock() {
        if crate::displays::test_support::isolated(
            "app::depth::tests::clock_date_follows_show_the_date_on_every_clock",
        ) {
            return;
        }
        use crate::native_test::Native;
        let now = chrono::NaiveDate::from_ymd_opt(2026, 11, 13)
            .unwrap()
            .and_hms_opt(21, 47, 0)
            .unwrap();
        let date = "Friday, November 13";
        let size = [512., 547.];
        let dates = |view: Element<'_, Message>| {
            Native::new(cosmic::iced::Size::new(size[0], size[1]))
                .text_all(view, date)
                .len()
        };
        for recipe in [None, Some(face_and_date())] {
            for show in [true, false] {
                let mut config = Config::default();
                config.clock.show_date = show;
                config.recipes.clock = recipe.clone();
                let mine = recipe.is_some();
                // The desktop's clock surface, and the Settings preview.
                assert_eq!(
                    dates(super::clock::view(&config, now, size)) > 0,
                    show,
                    "desktop, recipe {mine}, date {show}"
                );
                assert_eq!(
                    dates(crate::app::settings_clock_preview_at(&config, size, now)) > 0,
                    show,
                    "preview, recipe {mine}, date {show}"
                );
            }
        }
        // A clock made only of a date keeps it.
        let mut config = Config::default();
        config.clock.show_date = false;
        let mut only = face_and_date();
        only.parts = vec![crate::recipes::Part::Date];
        config.recipes.clock = Some(only);
        assert!(dates(super::clock::view(&config, now, size)) > 0);
        // Arrange draws the clock on its own surface; the date follows too.
        let (mut cards, _wire) = ridge_desktop(crate::rain::Effect::Rain);
        cards.config.recipes.clock = Some(face_and_date());
        cards.clock_at = chrono::TimeZone::from_local_datetime(&chrono::Local, &now)
            .single()
            .unwrap();
        cards.layout_editor.active = true;
        let _ = cards.update(Message::Preview);
        let size = cards.widget_size(Widget::Clock);
        let arranged = |cards: &Cards| {
            Native::new(cosmic::iced::Size::new(size[0], size[1]))
                .text_all(cards.clock(), date)
                .len()
        };
        assert_eq!(arranged(&cards), 0);
        cards.config.clock.show_date = true;
        assert!(arranged(&cards) > 0);
    }
    #[test]
    fn depth_and_glass_draw_the_clock_again_when_the_date_is_toggled() {
        if crate::displays::test_support::isolated(
            "app::depth::tests::depth_and_glass_draw_the_clock_again_when_the_date_is_toggled",
        ) {
            return;
        }
        let (mut cards, _wire) = ridge_desktop(crate::rain::Effect::Rain);
        let before = settle(&mut cards);
        assert!(!before.style_config().unwrap().clock.show_date);
        let without = cards.depth.pixels.clone().unwrap();
        assert!(cards.clock_behind_glass());
        // Ink in the clock's lowest rows, where the date goes.
        let low_ink = |pixels: &crate::desktop::wallpaper::media::Pixels| {
            let rows = pixels.height as usize;
            pixels
                .rgba
                .chunks_exact(4 * pixels.width as usize)
                .skip(rows * 85 / 100)
                .flat_map(|row| row.chunks_exact(4))
                .filter(|p| p[3] > 128)
                .count()
        };
        let plain = |request: &crate::depth::Request| {
            let time =
                chrono::NaiveDateTime::parse_from_str(&request.time, "%Y-%m-%dT%H:%M:%S").unwrap();
            crate::depth::draw_plain(&request.style_config().unwrap(), &request.frame, time)
                .unwrap()
        };
        // Turned on, the cut clock is asked for again with the date, and
        // the glass takes it when it comes.
        cards.config.clock.show_date = true;
        let _ = cards.update(Message::Preview);
        assert_ne!(cards.depth.key, None);
        let after = settle(&mut cards);
        assert!(after.style_config().unwrap().clock.show_date);
        if let Some(out) = std::env::var_os("HALCYON_DATE_EVIDENCE") {
            for (name, p) in [("before", plain(&before)), ("after", plain(&after))] {
                image::RgbaImage::from_raw(p.width, p.height, p.rgba)
                    .unwrap()
                    .save(std::path::Path::new(&out).join(format!("{name}.png")))
                    .unwrap();
            }
        }
        assert!(
            low_ink(&plain(&after)) > low_ink(&plain(&before)) + 300,
            "{} {}",
            low_ink(&plain(&after)),
            low_ink(&plain(&before))
        );
        let with = cards.depth.pixels.clone().unwrap();
        assert_ne!(with.rgba, without.rgba);
        let (_, behind) = cards.glass.picture.clone().unwrap();
        assert_eq!(behind.pixels, *with);
        // And turned off again, it goes.
        cards.config.clock.show_date = false;
        let _ = cards.update(Message::Preview);
        let again = settle(&mut cards);
        assert!(!again.style_config().unwrap().clock.show_date);
        assert_eq!(cards.depth.pixels.as_deref(), Some(&*without));
        let (_, behind) = cards.glass.picture.clone().unwrap();
        assert_eq!(behind.pixels, *without);
    }
}
