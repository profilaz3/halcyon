//! Optical magnification inside the app-list's existing icon slots.
//! Icon artwork scales around its center. The button, running indicator,
//! drag target and rectangle the compositor uses to minimize a window stay put.
use crate::easing::{Curve, Segment};
use cosmic::iced::{
    Border, Color, Event, Length, Point, Rectangle, Size, Transformation, Vector,
    advanced::{
        Clipboard, Layout, Renderer as _, Shell, Widget, layout, renderer,
        widget::{Tree, tree},
    },
    mouse, window,
};
use cosmic::{
    Element, Renderer, Theme, applet::cosmic_panel_config::PanelAnchor, theme::Button,
    widget::button,
};
use std::time::Instant;

const REST: f32 = 0.77;
const PEAK: f32 = REST * 1.45;

fn hover_scale(bounds: Rectangle, pointer: Point, horizontal: bool) -> f32 {
    let offset = pointer - bounds.center();
    let (along, across, length, thickness) = if horizontal {
        (offset.x, offset.y, bounds.width, bounds.height)
    } else {
        (offset.y, offset.x, bounds.height, bounds.width)
    };
    let smooth = |distance: f32| {
        let t = (1. - distance).clamp(0., 1.);
        t * t * (3. - 2. * t)
    };
    let strength = smooth(along.abs() / (length * 2.1).max(1.));
    let edge = smooth((across.abs() / thickness.max(1.) - 0.42) / 0.48);
    REST + (PEAK - REST) * strength * edge
}

/// One mark per window, capped at three. Shape distinguishes focus even
/// when a theme uses similar foreground and accent colors.
pub fn marks<'a, M: 'a>(
    horizontal: bool,
    radius: f32,
    bar: f32,
    count: usize,
    focused: bool,
) -> Element<'a, M> {
    use cosmic::{
        iced::widget::{Column, Row, Space},
        widget::container,
    };
    let diameter = radius * 2.;
    let marks = (0..count.clamp(1, 3)).map(|index| {
        let length = if focused && index == 0 { bar } else { diameter };
        let (width, height) = if horizontal {
            (length, diameter)
        } else {
            (diameter, length)
        };
        container(Space::new().width(width).height(height))
            .class(cosmic::theme::Container::custom(move |theme| {
                let color: Color = if focused {
                    theme.cosmic().accent_color().into()
                } else {
                    theme.cosmic().on_bg_color().into()
                };
                container::Style {
                    background: (count != 0).then_some(color.into()),
                    border: Border {
                        radius: radius.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                }
            }))
            .into()
    });
    if horizontal {
        Row::with_children(marks).spacing(2).into()
    } else {
        Column::with_children(marks).spacing(2).into()
    }
}

// Keep the transfer visible around the artwork even when the pointer covers
// its center. The stroke hugs the icon and stays clear of the running marks.
fn progress_bounds(slot: Rectangle, scale: f32, shift: Vector) -> Rectangle {
    let side = (slot.width.min(slot.height) * (scale + 0.14).min(1.15)).round();
    Rectangle {
        x: (slot.center_x() + shift.x - side / 2.).round(),
        y: (slot.center_y() + shift.y - side / 2.).round(),
        width: side,
        height: side,
    }
}

fn progress_outline(
    renderer: &mut Renderer,
    theme: &Theme,
    bounds: Rectangle,
    clip: Rectangle,
    percent: u8,
) {
    use cosmic::iced::core::svg::{Handle, Renderer as _, Svg};
    use std::sync::OnceLock;
    static PATHS: [OnceLock<Handle>; 100] = [const { OnceLock::new() }; 100];
    let track: Color = theme.cosmic().on_bg_color().into();
    renderer.fill_quad(
        renderer::Quad {
            bounds: bounds.shrink(bounds.width / 64.),
            border: Border {
                width: bounds.width / 20.,
                radius: (bounds.width * 0.28).into(),
                color: track.scale_alpha(0.22),
            },
            ..Default::default()
        },
        Color::TRANSPARENT,
    );
    if percent == 0 {
        return;
    }
    let handle = PATHS[usize::from(percent.min(99))].get_or_init(|| {
        // A clockwise rounded square, from the top center. Its four straight
        // sides each measure 20 and each corner has a radius of 12.
        let length = 80. + std::f32::consts::TAU * 12.;
        let stroke = f32::from(percent.min(99)) * length / 100.;
        Handle::from_memory(format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48" viewBox="0 0 48 48">
          <path fill="none" stroke="white" stroke-width="2.4" stroke-linecap="round" stroke-dasharray="{stroke} 156"
            d="M24 2H34A12 12 0 0 1 46 14V34A12 12 0 0 1 34 46H14A12 12 0 0 1 2 34V14A12 12 0 0 1 14 2Z"/>
        </svg>"#).into_bytes())
    });
    let accent: Color = theme.cosmic().accent_color().into();
    renderer.draw_svg(Svg::new(handle.clone()).color(accent), bounds, clip);
}

pub fn button_style() -> Button {
    // The running indicator shows the active app. Keep the native outline for
    // keyboard focus and leave the area around pointer-driven artwork clear.
    let appearance = |focused, theme: &Theme| button::Style {
        background: None,
        ..button::Catalog::active(theme, focused, false, &Button::AppletIcon)
    };
    Button::Custom {
        active: Box::new(appearance),
        hovered: Box::new(appearance),
        pressed: Box::new(appearance),
        disabled: Box::new(|theme| button::Style {
            background: None,
            ..button::Catalog::disabled(theme, &Button::AppletIcon)
        }),
    }
}

#[derive(Debug)]
struct Motion {
    scale: f32,
    change: Option<Segment>,
    pointer: Option<Point>,
    over: bool,
}
impl Default for Motion {
    fn default() -> Self {
        Self {
            scale: REST,
            change: None,
            pointer: None,
            over: false,
        }
    }
}
impl Motion {
    fn retarget(&mut self, target: f32, now: Instant) -> bool {
        let previous = self.change.map_or(self.scale, |c| c.to);
        if (target - previous).abs() <= f32::EPSILON {
            return false;
        }
        self.advance(now);
        let distance = (target - self.scale).abs() / (PEAK - REST);
        if distance <= 0.0001 {
            self.change = None;
            self.scale = target;
            return true;
        }
        // Follow a moving pointer without adding a fresh full-length delay
        // for every pixel. Once it leaves the dock the artwork eases down.
        let curve = if target > self.scale {
            Curve::Open
        } else if self.pointer.is_some() {
            Curve::Release
        } else {
            Curve::Close
        };
        let duration =
            std::time::Duration::from_millis(172).mul_f32(0.35 + 0.65 * distance.min(1.).sqrt());
        self.change = Some(Segment::new(self.scale, target, now, duration, curve));
        true
    }

    fn advance(&mut self, now: Instant) -> bool {
        let Some(change) = self.change else {
            return false;
        };
        self.scale = change.at(now);
        if !change.active(now) {
            self.change = None;
        }
        self.change.is_some()
    }
}

pub fn icon<'a, M: Clone + 'a>(
    image: Element<'a, M>,
    anchor: PanelAnchor,
    animated: bool,
    interactive: bool,
    progress: Option<u8>,
    hover: Option<(M, M)>,
) -> Element<'a, M> {
    Element::new(Magnify {
        image,
        anchor,
        animated,
        interactive,
        progress,
        hover,
    })
}
struct Magnify<'a, M> {
    image: Element<'a, M>,
    anchor: PanelAnchor,
    animated: bool,
    interactive: bool,
    progress: Option<u8>,
    hover: Option<(M, M)>,
}
impl<M: Clone> Widget<M, Theme, Renderer> for Magnify<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Motion>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(Motion::default())
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.image)]
    }
    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.image));
    }
    fn size(&self) -> Size<Length> {
        self.image.as_widget().size()
    }
    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.image
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        _: &Rectangle,
    ) {
        let motion = tree.state.downcast_mut::<Motion>();
        if let Some((enter, leave)) = &self.hover {
            // A hover follows the stable icon slot. Moving artwork and
            // intermediate animation frames must never restart the delay.
            let over = match event {
                Event::Mouse(mouse::Event::CursorMoved { .. } | mouse::Event::CursorEntered) => {
                    cursor.is_over(layout.bounds().expand(6.))
                }
                Event::Mouse(mouse::Event::CursorLeft) => false,
                _ => motion.over,
            };
            if motion.over != over {
                motion.over = over;
                if self.interactive {
                    shell.publish(if over { enter } else { leave }.clone());
                }
            }
        }
        if !self.animated {
            *motion = Motion {
                over: motion.over,
                ..Motion::default()
            };
            return;
        }
        let now = match event {
            Event::Window(window::Event::RedrawRequested(now)) => *now,
            Event::Mouse(mouse::Event::CursorLeft) | Event::Window(window::Event::Unfocused) => {
                motion.pointer = None;
                Instant::now()
            }
            Event::Mouse(mouse::Event::CursorMoved { .. } | mouse::Event::CursorEntered) => {
                motion.pointer = cursor.position();
                Instant::now()
            }
            _ => return,
        };
        if !self.interactive {
            motion.pointer = None;
        }
        let target = match motion.pointer {
            None => REST,
            Some(pointer) => hover_scale(
                layout.bounds(),
                pointer,
                matches!(self.anchor, PanelAnchor::Top | PanelAnchor::Bottom),
            ),
        };
        let changed = motion.retarget(target, now);
        if matches!(event, Event::Window(window::Event::RedrawRequested(_))) {
            if motion.advance(now) {
                shell.request_redraw_at(now + std::time::Duration::from_micros(4_100));
            }
        } else if changed {
            shell.request_redraw();
        }
    }
    fn draw(
        &self,
        tree: &Tree,
        r: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let scale = if self.animated {
            tree.state.downcast_ref::<Motion>().scale
        } else {
            1.
        };
        let c = layout.bounds().center();
        // Keep the running mark and the edge of enlarged artwork apart.
        let lift = ((scale - 1.).max(0.) * layout.bounds().width * 0.5).round();
        let shift = match self.anchor {
            PanelAnchor::Top => Vector::new(0., lift),
            PanelAnchor::Bottom => Vector::new(0., -lift),
            PanelAnchor::Left => Vector::new(lift, 0.),
            PanelAnchor::Right => Vector::new(-lift, 0.),
        };
        let transform = Transformation::translate(c.x + shift.x, c.y + shift.y)
            * Transformation::scale(scale)
            * Transformation::translate(-c.x, -c.y);
        r.with_transformation(transform, |r| {
            self.image.as_widget().draw(
                &tree.children[0],
                r,
                theme,
                style,
                layout,
                cursor,
                viewport,
            )
        });
        if let Some(percent) = self.progress {
            progress_outline(
                r,
                theme,
                progress_bounds(layout.bounds(), scale, shift),
                *viewport,
                percent,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cosmic::widget::button::Catalog;
    use std::time::Duration;

    #[test]
    fn transfer_outline_follows_magnification_without_covering_the_marks() {
        for size in [20., 32., 48., 64.] {
            let slot = Rectangle::new(Point::ORIGIN, Size::new(size, size));
            let at_rest = progress_bounds(slot, REST, Vector::ZERO);
            let lift = ((PEAK - 1.) * size / 2.).round();
            let hover = progress_bounds(slot, PEAK, Vector::new(0., -lift));
            assert!(at_rest.width > size * REST);
            assert!(hover.width >= size * PEAK);
            assert!(hover.y + hover.height <= size + 1.);
            assert!(hover.center_y() < at_rest.center_y());
        }
    }

    #[test]
    fn hover_peaks_at_45_percent_on_either_dock_axis() {
        let slot = Rectangle::new(Point::ORIGIN, Size::new(48., 48.));
        let center = slot.center();
        for horizontal in [true, false] {
            let scale_at = |distance| {
                let pointer = if horizontal {
                    Point::new(center.x + distance, center.y)
                } else {
                    Point::new(center.x, center.y + distance)
                };
                hover_scale(slot, pointer, horizontal)
            };
            assert!((scale_at(0.) / REST - 1.45).abs() < 0.0001);
            assert!(REST < scale_at(72.) && scale_at(72.) < scale_at(0.));
            assert_eq!(scale_at(-72.), scale_at(72.));
            assert_eq!(scale_at(144.), REST);
        }
    }

    #[test]
    fn diagonal_exit_fades_instead_of_snapping_at_the_edge() {
        let slot = Rectangle::new(Point::ORIGIN, Size::new(48., 48.));
        for horizontal in [true, false] {
            let mut previous = PEAK;
            for step in 0..48 {
                let across = step as f32;
                let offset = if horizontal {
                    Vector::new(4., across)
                } else {
                    Vector::new(across, 4.)
                };
                let next = hover_scale(slot, slot.center() + offset, horizontal);
                assert!(next <= previous && previous - next < 0.025);
                previous = next;
            }
            assert_eq!(previous, REST);
        }
    }

    #[test]
    fn pointer_and_selection_leave_only_the_artwork_visible() {
        let style = button_style();
        for theme in [Theme::dark(), Theme::light_hc()] {
            for selected in [false, true] {
                for state in [
                    theme.active(false, selected, &style),
                    theme.hovered(false, selected, &style),
                    theme.pressed(false, selected, &style),
                    theme.disabled(&style),
                ] {
                    assert!(state.background.is_none() && state.overlay.is_none());
                    assert_eq!(state.border_width, 0.);
                    assert_eq!(state.outline_width, 0.);
                }
            }
            assert!(theme.active(true, false, &style).outline_width > 0.);
        }
    }

    #[test]
    fn growth_reversal_and_exit_settle_without_idle_frames() {
        let start = Instant::now();
        let mut state = Motion::default();
        state.retarget(PEAK, start);
        for i in 0..8 {
            let old = state.scale;
            assert!(state.advance(start + Duration::from_millis(i * 16)));
            assert!(state.scale >= old && state.scale < PEAK);
        }
        let peak = state.scale;
        state.retarget(REST, start + Duration::from_millis(112));
        for i in 8..40 {
            let before = state.scale;
            state.advance(start + Duration::from_millis(i * 16));
            assert!(state.scale <= before);
        }
        assert!(peak > 1.);
        assert_eq!(state.scale, REST);
        assert!(state.change.is_none());
    }

    #[test]
    fn following_the_pointer_does_not_postpone_the_last_frame() {
        let start = Instant::now();
        let mut motion = Motion::default();
        for i in 0..=48 {
            let at = start + Duration::from_millis(i * 2);
            let target = REST + (PEAK - REST) * (i as f32 / 48.);
            let before = motion.scale;
            motion.retarget(target, at);
            assert!(motion.scale >= before && motion.scale <= target);
        }
        assert!(motion.scale > REST);
        let at = start + Duration::from_millis(110);
        assert!(!motion.retarget(PEAK, at));
        assert!(!motion.advance(start + Duration::from_millis(268)));
        assert_eq!(motion.scale, PEAK);
        motion.retarget(REST, start + Duration::from_millis(301));
        assert!(!motion.advance(start + Duration::from_secs(5)));
        assert_eq!(motion.scale, REST);
    }
}

/// Follow the desktop's active GSettings backend. The monitor sleeps between
/// changes and drops with this applet, including on panel replacement.
pub fn motion_settings() -> impl cosmic::iced::futures::Stream<Item = bool> {
    use cosmic::iced::futures::SinkExt;
    use tokio::io::{AsyncBufReadExt, BufReader};
    cosmic::iced::stream::channel(1, async |mut out| {
        const KEYS: [&str; 2] = ["org.gnome.desktop.interface", "enable-animations"];
        let mut monitor = tokio::process::Command::new("gsettings");
        // Panel replacement can terminate the applet before Tokio drops
        // the monitor. Tie the helper's lifetime to ours in that case too.
        #[cfg(target_os = "linux")]
        unsafe {
            // SAFETY: the child runs only a raw prctl before exec.
            monitor.pre_exec(|| {
                rustix::process::set_parent_process_death_signal(Some(
                    rustix::process::Signal::TERM,
                ))
                .map_err(Into::into)
            });
        }
        let monitor = monitor
            .arg("monitor")
            .args(KEYS)
            .stdout(std::process::Stdio::piped())
            .kill_on_drop(true)
            .spawn();
        let initial = tokio::process::Command::new("gsettings")
            .arg("get")
            .args(KEYS)
            .output()
            .await
            .ok()
            .is_none_or(|v| !v.status.success() || v.stdout.trim_ascii() != b"false");
        if out.send(initial).await.is_err() {
            return;
        }
        if let Ok(mut process) = monitor
            && let Some(stdout) = process.stdout.take()
        {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                if let Some((_, value)) = line.rsplit_once(':')
                    && matches!(value.trim(), "true" | "false")
                    && out.send(value.trim() == "true").await.is_err()
                {
                    return;
                }
            }
        }
        std::future::pending::<()>().await;
    })
}
