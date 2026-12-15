//! Optional Music, System and Notes arrangement for setup and manual reviews.
//! Keep the theme portable and let the existing layout planner handle Apply and Undo.
use super::{Domain, ProfilesEditor, Selection, profiles};
use crate::desktop::panels::Anchor;
use crate::drawer::Widget;
use crate::layout::{self, Point, Size};
use crate::layout_state::Snapshot;
use serde_json::{Value, json};

pub(in crate::settings) const WIDGETS: [Widget; 3] = [Widget::Music, Widget::Devbox, Widget::Notes];

impl ProfilesEditor {
    pub fn offers_signature_layout(&self) -> bool {
        self.mix.is_none()
            && self.studio.is_none()
            && matches!(self.selection, Selection::Preset(profiles::SIGNATURE))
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
        if !self.offers_signature_layout() {
            return;
        }
        let Some(mut profile) = self.profile().cloned() else {
            return;
        };
        profile.widget_layout = match screen {
            Some(size) => {
                let Some(layout) = layout(size) else { return };
                Some(layout)
            }
            None => None,
        };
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

    pub fn fits(self) -> bool {
        geometry(self.size).is_some()
    }
}

/// Solve two rows in logical pixels. A narrow display gets one column.
/// Keep the same safe edges and minimum viewports as manual placement.
pub(in crate::settings) fn geometry(screen: Size) -> Option<[(Point, Size); 3]> {
    if !layout::valid_size(screen) {
        return None;
    }
    let [width, height] = screen;
    let [x, y] = layout::EDGE_GAPS;
    let available = width - 2. * x;
    let space = height - 2. * y;
    // Preserve the runtime clearance even after normalized positions round.
    let gap = (width * 0.014).round().clamp(layout::WIDGET_GAP + 2., 24.);
    let [music_w, music_h] = layout::minimum_size(Widget::Music);
    let [system_w, system_h] = layout::minimum_size(Widget::Devbox);
    let [notes_w, notes_h] = layout::minimum_size(Widget::Notes);
    let bottom = system_h.max(notes_h);
    let min_width = (system_w + gap + notes_w).max(music_w);
    let column = available < min_width || width < height * 0.86;
    if column && space >= music_h + 2. * (gap + bottom) {
        let w = available.min(452.);
        if w < music_w.max(system_w).max(notes_w) {
            return None;
        }
        let h = ((space - 2. * gap) / 3.).floor().clamp(bottom, 192.);
        let player = h.min(space - 2. * (h + gap));
        let left = x + ((available - w) * 0.5).floor();
        let top = y + ((space - player - 2. * (h + gap)) * 0.5).floor();
        let lower = top + player + gap;
        return Some([
            ([left, top], [w, player]),
            ([left, lower], [w, h]),
            ([left, lower + h + gap], [w, h]),
        ]);
    }
    if available < min_width || space < music_h + gap + bottom {
        return None;
    }
    let group = (width * 0.53).round().clamp(min_width, 896.).min(available);
    let left = (x + (available - group) * 0.86).round();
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
    Some([
        (
            [left, top],
            [(monitor + (gap * 1.5).round()).max(music_w), player],
        ),
        ([left, lower], [monitor, h]),
        ([left + monitor + gap, lower], [group - monitor - gap, h]),
    ])
}

fn layout(screen: Size) -> Option<Value> {
    let [(a, music), (b, system), (c, notes)] = geometry(screen)?;
    Some(json!({
        "enabled_widgets": ["devbox"],
        "widget_positions": {
            "music": layout::encode(a, music, screen),
            "devbox": layout::encode(b, system, screen),
            "notes": layout::encode(c, notes, screen)
        },
        "widget_sizes": {"music": music, "devbox": system, "notes": notes},
        "glance": {"enabled": false, "initialized": true},
        "music": {"enabled": true}, "notes": {"enabled": true},
        "focus": {"enabled": false}, "devices": {"enabled": false},
        "messages": {"enabled": false}, "folder": {"enabled": false},
        "markets": {"enabled": false}, "tiles": {"enabled": false}
    }))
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
        assert!(estimate.fits());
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
            let value = layout(screen).unwrap();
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
            assert!(layout(bad).is_none());
        }
    }
}
