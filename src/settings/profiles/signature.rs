//! Responsive widget arrangements for setup and manual theme reviews.
//! Keep the theme portable and let the existing layout planner handle Apply and Undo.
use super::{Domain, ProfilesEditor, Selection, profiles};
use crate::desktop::panels::Anchor;
use crate::drawer::Widget;
use crate::layout::{self, Point, Size};
use crate::layout_state::Snapshot;
use serde_json::{Value, json};

pub(in crate::settings) const WIDGETS: [Widget; 3] = [Widget::Music, Widget::Devbox, Widget::Notes];

/// The theme still owns colors only. The user can optionally stage its
/// arrangement in Review or setup. Never put sample content in the profile.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::settings) enum Arrangement {
    #[default]
    Wing,
    Sunwake,
    Folio,
    BSide,
    Treeline,
    Eclipse,
}

impl Arrangement {
    pub fn for_theme(id: &str) -> Option<Self> {
        Some(match id {
            profiles::SIGNATURE => Self::Wing,
            "sunwake" => Self::Sunwake,
            "folio" => Self::Folio,
            "b-side" => Self::BSide,
            "treeline" => Self::Treeline,
            "eclipse" => Self::Eclipse,
            _ => return None,
        })
    }

    pub fn widgets(self) -> &'static [Widget] {
        use Widget::*;
        match self {
            Self::Wing => &WIDGETS,
            Self::Sunwake => &[Clock, Calendar],
            Self::Folio => &[Notes, Focus],
            Self::BSide => &[Clock, Music],
            Self::Treeline => &[Devbox, Devices],
            Self::Eclipse => &[Clock],
        }
    }

    pub fn names(self, join: &str) -> String {
        let names: Vec<_> = self.widgets().iter().map(|w| w.title()).collect();
        match names.split_last() {
            Some((last, rest)) if !rest.is_empty() => format!("{}{join}{last}", rest.join(", ")),
            _ => names.join(""),
        }
    }

    /// The clock layouts align the digits as well as the widget
    /// rectangle. Only stage this with the optional arrangement. A plain
    /// theme (including a scheduled one) leaves clock preferences alone.
    pub fn align_clock(self, profile: &mut profiles::Profile, enabled: bool) {
        use crate::config::ClockAlignment;
        let alignment = match self {
            Self::Sunwake | Self::Eclipse => ClockAlignment::Left,
            Self::BSide => ClockAlignment::Right,
            _ => return,
        };
        if let Some(style) = profile.widget_style.as_mut() {
            if enabled {
                style["clock"]["alignment"] = json!(alignment);
                style["clock"]["center_vertically"] = json!(true);
            } else if let Some(clock) = style.get_mut("clock").and_then(Value::as_object_mut) {
                clock.remove("alignment");
                clock.remove("center_vertically");
                if clock.is_empty()
                    && let Some(fields) = style.as_object_mut()
                {
                    fields.remove("clock");
                }
            }
        }
    }

    pub fn fits(self, area: Area) -> bool {
        self.placements(area.size).is_some()
    }

    /// Use logical pixels inside the work area, including on a rotated display.
    /// The cover renderer, wizard and applied layout share these rectangles.
    pub fn placements(self, screen: Size) -> Option<Vec<(Widget, Point, Size)>> {
        if !layout::valid_size(screen) {
            return None;
        }
        let [width, height] = screen;
        let [x, y] = insets(width);
        let space = [width - 2. * x, height - 2. * y];
        let position = |size: Size, anchor: Point| -> Point {
            [0, 1].map(|i| [x, y][i] + ((space[i] - size[i]) * anchor[i]).floor())
        };
        let (ideal, anchor): ([Size; 2], Point) = match self {
            Self::Wing => {
                return Some(
                    WIDGETS
                        .into_iter()
                        .zip(geometry(screen)?)
                        .map(|(widget, (point, size))| (widget, point, size))
                        .collect(),
                );
            }
            Self::Eclipse => {
                let [min_w, min_h] = layout::minimum_size(Widget::Clock);
                if space[0] < min_w || space[1] < min_h {
                    return None;
                }
                let w = (width * 0.27)
                    .round()
                    .clamp(300., 484.)
                    .min(column_width(width))
                    .min(space[0]);
                let size = [w, (w * 0.42).round().max(min_h).min(space[1])];
                return Some(vec![(Widget::Clock, position(size, [0., 0.12]), size)]);
            }
            // Keep the sun and sail clear, and put the day's time above its calendar.
            Self::Sunwake => ([[356., 122.], [356., 254.]], [0., 0.33]),
            // The paper folds leave a quiet writing surface on the right.
            Self::Folio => ([[376., 232.], [376., 174.]], [1., 0.46]),
            // Keep the time and player together below the vinyl label.
            Self::BSide => ([[408., 134.], [408., 170.]], [1., 0.84]),
            // The upper right stays dark behind both status cards.
            Self::Treeline => ([[352., 298.], [352., 184.]], [1., 0.08]),
        };
        let widgets = self.widgets();
        let minimum = [
            layout::minimum_size(widgets[0]),
            layout::minimum_size(widgets[1]),
        ];
        let gap = (width * 0.013).round().clamp(layout::WIDGET_GAP + 2., 24.);
        let scale = (width.min(height * 1.85) / 1440.).clamp(0.87, 1.18);
        // Stack along an edge first. Only a short work area needs a row.
        // Shrink only the flexible space above each card’s minimum.
        let axis = [1, 0].into_iter().find(|&i| {
            minimum[0][i] + gap + minimum[1][i] <= space[i]
                && minimum[0][1 - i].max(minimum[1][1 - i]) <= space[1 - i]
        })?;
        let across = 1 - axis;
        // Scale both cards together, including the artwork and controls
        // inside Music. A short desktop using a row has no column limit.
        let scale = if axis == 1 {
            scale.min(column_width(width) / ideal[0][0].max(ideal[1][0]))
        } else {
            scale
        };
        let desired =
            [0, 1].map(|i| [0, 1].map(|j| (ideal[i][j] * scale).round().max(minimum[i][j])));
        if self == Self::Sunwake && axis == 0 {
            // On a short display a calendar to the right of the clock would
            // cover the sun. Center the clock beside the calendar so its
            // smaller date stays above the dark ridgeline.
            let [cw, ch] = minimum[0];
            let calendar = [
                (0.38 * width)
                    .round()
                    .clamp(minimum[1][0], desired[1][0])
                    .min(space[0] - gap - cw),
                desired[1][1].min(space[1]),
            ];
            let clock = [
                (0.22 * width)
                    .round()
                    .clamp(cw, desired[0][0])
                    .min(space[0] - gap - calendar[0]),
                desired[0][1].max(ch).min(calendar[1]),
            ];
            let [x, y] = position([calendar[0] + gap + clock[0], calendar[1]], [0., 0.55]);
            let beside = [
                x + calendar[0] + gap,
                y + ((calendar[1] - clock[1]) * 0.5).floor(),
            ];
            return Some(vec![
                (Widget::Clock, beside, clock),
                (Widget::Calendar, [x, y], calendar),
            ]);
        }
        let extent = desired[0][across]
            .max(desired[1][across])
            .min(space[across]);
        let total = (desired[0][axis] + desired[1][axis]).min(space[axis] - gap);
        // Preserve space for a row of battery rings before adding more
        // system readings. Both cards still fit at the smallest sizes.
        let second_min = if self == Self::Treeline && axis == 1 {
            160_f32.min(total - minimum[0][axis])
        } else {
            minimum[1][axis]
        };
        let first = (total * desired[0][axis] / (desired[0][axis] + desired[1][axis]))
            .round()
            .clamp(minimum[0][axis], total - second_min);
        let mut group = [extent; 2];
        group[axis] = total + gap;
        let p = position(group, anchor);
        let mut q = p;
        q[axis] += first + gap;
        let mut a = [extent; 2];
        a[axis] = first;
        let mut b = [extent; 2];
        b[axis] = total - first;
        Some(vec![(widgets[0], p, a), (widgets[1], q, b)])
    }

    pub fn layout(self, screen: Size) -> Option<Value> {
        let widgets = self.widgets();
        let mut value = json!({
            "enabled_widgets": widgets.iter().filter(|w| !w.is_tool()).map(|w| w.key()).collect::<Vec<_>>(),
            "widget_positions": {},
            "widget_sizes": {},
            "glance": {"enabled": false, "initialized": true},
        });
        for (widget, point, size) in self.placements(screen)? {
            value["widget_positions"][widget.key()] = json!(layout::encode(point, size, screen));
            value["widget_sizes"][widget.key()] = json!(size);
        }
        for tool in Widget::TOOLS {
            value[tool.key()] = json!({"enabled": widgets.contains(&tool)});
        }
        Some(value)
    }
}

impl ProfilesEditor {
    pub(in crate::settings) fn arrangement(&self) -> Option<Arrangement> {
        match self.selection {
            Selection::Preset(id) if self.mix.is_none() && self.studio.is_none() => {
                Arrangement::for_theme(id)
            }
            _ => None,
        }
    }

    pub fn offers_signature_layout(&self) -> bool {
        self.arrangement().is_some()
    }

    pub fn signature_selected(&self) -> bool {
        self.offers_signature_layout()
            && self.included(Domain::WidgetLayout)
            && self.profile().is_some_and(|p| p.has(Domain::WidgetLayout))
    }

    pub fn signature_area(&self, snapshot: &Snapshot) -> Area {
        let output = snapshot
            .display
            .as_ref()
            .and_then(|d| d.output.as_deref())
            .unwrap_or("");
        let mut insets = [0.; 4];
        if let Some(preview) = self.preview() {
            for bar in &preview.bars {
                if let Some((edge, thickness)) = bar.estimated_reservation(output) {
                    let index = match edge {
                        Anchor::Left => 0,
                        Anchor::Top => 1,
                        Anchor::Right => 2,
                        Anchor::Bottom => 3,
                    };
                    insets[index] += thickness as f32;
                }
            }
        }
        Area::new(snapshot, insets)
    }

    /// Use the same editable copy as the other parts, so preview history,
    /// leaving and resuming a draft, and Discard all agree on the layout.
    /// The bundled preset and scheduled theme stay style-only.
    pub(super) fn set_signature_layout(&mut self, screen: Option<Size>) {
        let Some(arrangement) = self.arrangement() else {
            return;
        };
        let Some(mut profile) = self.profile().cloned() else {
            return;
        };
        profile.widget_layout = match screen {
            Some(size) => {
                let Some(layout) = arrangement.layout(size) else {
                    return;
                };
                Some(layout)
            }
            None => None,
        };
        arrangement.align_clock(&mut profile, screen.is_some());
        profile.version = profile.written_version();
        self.theme_override = Some(profile);
        self.excluded.remove(&Domain::WidgetLayout);
        self.conflicts.remove(&Domain::WidgetLayout);
        self.notice = None;
        self.replan();
    }
}

/// Widget positions are normalized within the work area. A desktop
/// miniature also includes the bars outside it. Before the service reports
/// a smaller work area, estimate the reserved space from the two bar drafts.
#[derive(Clone, Copy)]
pub(in crate::settings) struct Area {
    pub size: Size,
    full: Size,
    origin: Point,
}

impl Area {
    pub fn new(snapshot: &Snapshot, insets: [f32; 4]) -> Self {
        let size = snapshot.screen;
        if let Some(frame) = snapshot.output
            && frame.size != size
        {
            return Self {
                size,
                full: frame.size,
                origin: frame.origin,
            };
        }
        // A published area without an output frame is already measured.
        if !snapshot.estimated && snapshot.output.is_none() {
            return Self {
                size,
                full: size,
                origin: [0.; 2],
            };
        }
        let [left, top, right, bottom] = insets;
        Self {
            size: [size[0] - left - right, size[1] - top - bottom],
            full: size,
            origin: [left, top],
        }
    }

    pub fn preview(self, snapshot: &mut Snapshot) {
        snapshot.screen = self.full;
        snapshot.output = None;
        for g in &mut snapshot.widgets {
            g.position[0] += self.origin[0];
            g.position[1] += self.origin[1];
        }
    }
}

/// All built-in layouts share a gutter. Cap it on large displays so a
/// wider desktop adds usable space in the middle, not behind the cards.
fn insets(width: f32) -> Point {
    let [x, y] = layout::EDGE_GAPS;
    [(width * 0.024).round().clamp(x, 48.), y]
}

/// Leave a 1024-pixel window and its focus outline clear on a full HD
/// desktop. Smaller displays still need space for readable player controls.
fn column_width(width: f32) -> f32 {
    (width * 0.20).round().max(352.)
}

/// Halcyon groups its three cards along the right. On short desktops
/// use two rows to respect the same minimum sizes as manual placement.
pub(in crate::settings) fn geometry(screen: Size) -> Option<[(Point, Size); 3]> {
    if !layout::valid_size(screen) {
        return None;
    }
    let [width, height] = screen;
    let [x, y] = insets(width);
    let available = width - 2. * x;
    let space = height - 2. * y;
    // Preserve the runtime clearance even after normalized positions round.
    let gap = (width * 0.014).round().clamp(layout::WIDGET_GAP + 2., 24.);
    let [music_w, music_h] = layout::minimum_size(Widget::Music);
    let [system_w, system_h] = layout::minimum_size(Widget::Devbox);
    let [notes_w, notes_h] = layout::minimum_size(Widget::Notes);
    let bottom = system_h.max(notes_h);
    let min_width = (system_w + gap + notes_w).max(music_w);
    if space >= music_h + 2. * gap + system_h + notes_h {
        let w = available.min(column_width(width)).min(444.);
        if w < music_w.max(system_w).max(notes_w) {
            return None;
        }
        // Extra space goes first to the system readings. Avoid a tall
        // empty player when the available height is large.
        let extra = (space - music_h - system_h - notes_h - 2. * gap).min(174.);
        let player = music_h + (extra * 0.23).round();
        let notes = notes_h + (extra * 0.21).round();
        let system = music_h + system_h + notes_h + extra - player - notes;
        let left = width - x - w;
        let top = y + ((space - player - system - notes - 2. * gap) * 0.30).floor();
        let lower = top + player + gap;
        return Some([
            ([left, top], [w, player]),
            ([left, lower], [w, system]),
            ([left, lower + system + gap], [w, notes]),
        ]);
    }
    if available < min_width || space < music_h + gap + bottom {
        return None;
    }
    let group = (width * 0.48).round().clamp(min_width, 660.).min(available);
    let left = width - x - group;
    let h = ((space - gap) / 2.)
        .floor()
        .clamp(bottom, (height * 0.208).round().clamp(bottom, 220.));
    let player = h.min(space - h - gap);
    let top = ((height - player - h - gap) * 0.47)
        .round()
        .clamp(y, (y + space - player - h - gap).max(y));
    let lower = top + player + gap;
    let monitor = ((group - gap) * 0.56)
        .round()
        .clamp(system_w, group - gap - notes_w);
    let player_width = (monitor + (gap * 1.5).round()).max(music_w);
    Some([
        ([width - x - player_width, top], [player_width, player]),
        ([left, lower], [monitor, h]),
        ([left + monitor + gap, lower], [group - monitor - gap, h]),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signature_estimates_the_bars_once_until_the_desktop_has_measured_them() {
        use crate::layout_state::{OutputFrame, public_preview};
        let mut snapshot = public_preview(&crate::config::Config::default());
        let full = [820., 552.];
        let reserved = [0., 45., 0., 70.];
        snapshot.screen = full;
        let estimate = Area::new(&snapshot, reserved);
        assert!(Arrangement::Wing.fits(estimate));
        assert_eq!(estimate.size, [820., 437.]);
        snapshot.estimated = false;
        snapshot.output = Some(OutputFrame {
            size: full,
            origin: [0., 0.],
        });
        assert_eq!(Area::new(&snapshot, reserved).size, estimate.size);
        snapshot.screen = estimate.size;
        snapshot.output = Some(OutputFrame {
            size: full,
            origin: [0., 45.],
        });
        let measured = Area::new(&snapshot, reserved);
        assert_eq!(measured.size, estimate.size);
        assert_eq!(measured.origin, estimate.origin);
        measured.preview(&mut snapshot);
        assert_eq!(snapshot.screen, full);

        // A stock panel using theme padding can give back the extra 8 px.
        // An observed frame must always take precedence over the estimate.
        snapshot.output = Some(OutputFrame {
            size: full,
            origin: [0., 37.],
        });
        snapshot.screen = [820., 445.];
        let stock = Area::new(&snapshot, reserved);
        assert_eq!(stock.size, snapshot.screen);
        assert_eq!(stock.origin, [0., 37.]);
    }

    #[test]
    fn optional_layouts_use_the_right_widgets_and_respect_the_work_area() {
        use Widget::*;
        let layouts: [(&str, &[Widget]); 5] = [
            ("sunwake", &[Clock, Calendar]),
            ("folio", &[Notes, Focus]),
            ("b-side", &[Clock, Music]),
            ("treeline", &[Devbox, Devices]),
            ("eclipse", &[Clock]),
        ];
        for (id, expected) in layouts {
            let arrangement = Arrangement::for_theme(id).unwrap();
            assert_eq!(arrangement.widgets(), expected);
            let preset = profiles::preset(id).unwrap();
            assert!(preset.profile.widget_layout.is_none());
            assert!(
                preset
                    .profile
                    .widget_style
                    .as_ref()
                    .unwrap()
                    .get("clock")
                    .is_none()
            );
            for screen in [
                [360., 628.],
                [480., 800.],
                [624., 432.],
                [820., 437.],
                [853.33, 445.5],
                [1080., 1920.],
                [1280., 720.],
                [1366., 768.],
                [1440., 785.],
                [1920., 1080.],
                [3440., 1440.],
                [3840., 2160.],
            ] {
                let patch = arrangement
                    .layout(screen)
                    .unwrap_or_else(|| panic!("{id} at {screen:?}"));
                assert_eq!(
                    patch["widget_positions"].as_object().unwrap().len(),
                    expected.len()
                );
                assert_eq!(
                    patch["widget_sizes"].as_object().unwrap().len(),
                    expected.len()
                );
                assert_eq!(patch["glance"]["enabled"], false);
                assert_eq!(
                    patch["enabled_widgets"],
                    json!(
                        expected
                            .iter()
                            .filter(|w| !w.is_tool())
                            .map(|w| w.key())
                            .collect::<Vec<_>>()
                    )
                );
                for tool in Widget::TOOLS {
                    assert_eq!(patch[tool.key()]["enabled"], expected.contains(&tool));
                }
                let mut rects = vec![];
                for (widget, anchor, size) in arrangement.placements(screen).unwrap() {
                    let key = widget.key();
                    assert_eq!(size, layout::sized(widget, size, screen));
                    assert_eq!(patch["widget_sizes"][key], json!(size));
                    let pos =
                        serde_json::from_value(patch["widget_positions"][key].clone()).unwrap();
                    let [x, y] = layout::decode(pos, size, screen);
                    let [w, h] = size;
                    assert!((x - anchor[0]).abs() < 0.01 && (y - anchor[1]).abs() < 0.01);
                    assert!(
                        x >= 23.9
                            && y >= 47.9
                            && x + w <= screen[0] - 23.9
                            && y + h <= screen[1] - 47.9,
                        "{id} {key} at {screen:?}"
                    );
                    assert_eq!(
                        layout::free_spot([x, y], size, &rects, screen),
                        Some([x, y]),
                        "{id} {key} at {screen:?}"
                    );
                    rects.push([x, y, w, h]);
                }
            }
            for bad in [
                [0., 0.],
                [110., 130.],
                [640., f32::NAN],
                [f32::INFINITY, 800.],
            ] {
                assert!(arrangement.layout(bad).is_none());
            }
        }
        assert_eq!(Arrangement::for_theme("blue-orbit"), None);
        assert_eq!(Arrangement::for_theme("personal"), None);
    }

    #[test]
    fn layouts_follow_the_negative_space_and_rotate_pairs_only_when_needed() {
        let screen = [1440., 785.];
        let cards = |a: Arrangement| a.placements(screen).unwrap();
        let morning = cards(Arrangement::Sunwake);
        assert!(morning[0].1[0] + morning[0].2[0] < 720.);
        assert_eq!(morning[0].1[0], morning[1].1[0]);
        for layout in [Arrangement::Folio, Arrangement::Treeline] {
            let stack = cards(layout);
            assert!(stack[0].1[0] > 720.);
            assert_eq!(stack[0].1[0], stack[1].1[0]);
            assert_eq!(stack[0].2[0], stack[1].2[0]);
        }
        assert!(cards(Arrangement::Treeline)[0].1[1] < cards(Arrangement::Folio)[0].1[1]);
        let music = cards(Arrangement::BSide);
        assert!(music[0].1[1] > cards(Arrangement::Folio)[0].1[1]);
        assert!(music[0].1[1] + music[0].2[1] < music[1].1[1]);
        for screen in [[360., 650.], [820., 437.], [1080., 1920.]] {
            let vertical = Arrangement::BSide.placements(screen).unwrap();
            assert_eq!(vertical[0].1[0], vertical[1].1[0]);
            assert!(vertical[0].1[1] + vertical[0].2[1] < vertical[1].1[1]);
        }
        let short = Arrangement::Sunwake.placements([820., 437.]).unwrap();
        let (_, [time_x, time_y], [_, time_h]) = short[0];
        let (_, [day_x, day_y], [day_w, day_h]) = short[1];
        assert!(day_x + day_w < time_x && time_y > day_y);
        assert!((time_y + time_h * 0.5 - (day_y + day_h * 0.5)).abs() < 1.);
        assert!(day_x + day_w < 410.);
        let status = Arrangement::Treeline.placements([820., 437.]).unwrap();
        assert!(status[1].2[1] >= 145.);
        let horizontal = Arrangement::Folio.placements([820., 437.]).unwrap();
        assert_eq!(horizontal[0].1[1], horizontal[1].1[1]);
        let (_, [x, y], [w, h]) = cards(Arrangement::Eclipse)[0];
        assert!(x + w <= screen[0] / 3. && y + h < screen[1] / 2.);
    }

    #[test]
    fn side_layouts_hold_one_gutter_and_keep_the_middle_third_clear() {
        use Arrangement::*;
        // Logical work areas after the panel and dock have reserved space.
        for screen in [
            [1280., 605.],
            [1366., 653.],
            [1440., 785.],
            [1920., 965.],
            [2560., 1325.],
            [3440., 1325.],
            [3840., 2045.],
            [1080., 1805.],
        ] {
            let width = screen[0];
            for layout in [Sunwake, Folio, BSide, Treeline, Eclipse, Wing] {
                let cards = layout.placements(screen).unwrap();
                let left = matches!(layout, Sunwake | Eclipse);
                let gutter = insets(width)[0];
                assert!((24. ..=48.).contains(&gutter));
                if layout == Wing && screen[1] < 630. {
                    // Small laptop with room for just two rows.
                    assert_eq!(cards[0].1[0] + cards[0].2[0], width - gutter);
                    assert_eq!(cards[2].1[0] + cards[2].2[0], width - gutter);
                    continue;
                }
                for (_, [x, _], [w, _]) in &cards {
                    let margin = if left { *x } else { width - x - w };
                    assert_eq!(margin, gutter, "{layout:?} {screen:?}");
                    if width >= 1280. {
                        assert!(margin + w <= width / 3., "{layout:?} {screen:?}");
                    }
                }
                assert!(
                    cards.windows(2).all(|pair| {
                        pair[0].1[1] + pair[0].2[1] + layout::WIDGET_GAP <= pair[1].1[1]
                    }),
                    "{layout:?} {screen:?}"
                );
            }
        }
    }

    #[test]
    fn side_layout_leaves_room_for_a_centered_files_window_and_focus_outline() {
        use Arrangement::*;
        for (screen, window) in [
            ([1440., 785.], 640.),
            ([1600., 785.], 800.),
            ([1920., 965.], 1024.),
            ([2560., 1325.], 1280.),
        ] {
            let start = (screen[0] - window) * 0.5;
            let end = start + window;
            for layout in [Wing, Sunwake, Folio, BSide, Treeline, Eclipse] {
                for (widget, [x, _], [w, _]) in layout.placements(screen).unwrap() {
                    assert!(
                        x + w <= start - 10. || x >= end + 10.,
                        "{layout:?} {widget:?} touches a {window} px window on {screen:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn signature_widgets_stay_visible_and_separate() {
        for screen in [
            [624., 432.],
            [820., 437.],
            [800., 480.],
            [820., 552.],
            [1280., 720.],
            [1366., 768.],
            [1440., 900.],
            [1920., 1080.],
            [3440., 1440.],
            [480., 800.],
            [1080., 1920.],
            [3840., 2160.],
            [360., 628.],
            [720., 1000.],
        ] {
            let value = Arrangement::Wing.layout(screen).unwrap();
            let rects = WIDGETS.map(|widget| {
                let id = widget.key();
                let size = serde_json::from_value(value["widget_sizes"][id].clone()).unwrap();
                let pos = serde_json::from_value(value["widget_positions"][id].clone()).unwrap();
                assert_eq!(size, layout::sized(widget, size, screen));
                let [x, y] = layout::decode(pos, size, screen);
                let [w, h] = size;
                assert!(x >= 23.9 && y >= 47.9, "{screen:?} {id}");
                assert!(
                    x + w <= screen[0] - 23.9 && y + h <= screen[1] - 47.9,
                    "{screen:?} {id}"
                );
                [x, y, x + w, y + h]
            });
            for (i, [x, y, right, bottom]) in rects.iter().copied().enumerate() {
                let others = rects
                    .iter()
                    .enumerate()
                    .filter_map(|(j, &[u, v, r, b])| (j != i).then_some([u, v, r - u, b - v]))
                    .collect::<Vec<_>>();
                assert_eq!(
                    layout::free_spot([x, y], [right - x, bottom - y], &others, screen),
                    Some([x, y]),
                    "{screen:?} {rects:?}"
                );
            }
        }
        for bad in [
            [0., 0.],
            [760., 340.],
            [619., 430.],
            [345., 720.],
            [f32::NAN, 720.],
        ] {
            assert!(Arrangement::Wing.layout(bad).is_none());
        }
    }
}
