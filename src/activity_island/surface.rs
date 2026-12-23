//! Positions native controls within one animated capsule. No copied title layer.
use super::{COMPACT_WIDTH, HEIGHT, Message, Palette, alpha, quick_actions};
use cosmic::iced::advanced::{
    Clipboard, Layout, Renderer as _, Shell, Widget, layout, overlay, renderer,
    widget::{Operation, Tree, tree},
};
use cosmic::iced::{Border, Color, Event, Length, Point, Rectangle, Size, Vector, mouse, window};
use cosmic::{Element, Renderer, Theme};
const TITLE_HEIGHT: f32 = 28.;
const PIN_WIDTH: f32 = 28.;
/// The icon column, so details line up with the title's text.
const TEXT_INDENT: f32 = 24.;
const META_Y: f32 = 40.;
const ACTIONS_Y: f32 = 88.;
const ACTIONS_HEIGHT: f32 = 44.;
/// Without a progress line the actions move up and the card ends sooner.
const TIGHT: f32 = 18.;
/// A card in a colour of its own floats this far below a Standard bar.
const GAP: f32 = 6.;
/// An attached card's inner margin above its first line: small where it
/// continues the bar under the title, the card's own padding where it floats.
const JOINED_TOP: f32 = 4.;
const DETACHED_TOP: f32 = 12.;
const CARD_BOTTOM: f32 = 14.;
pub(super) const CARD_HEADER: f32 = 40.;
/// The music artwork disc beside the title and artist.
pub(super) const ART: f32 = 40.;
/// Music on a Standard bar: the header, the scrubber and the controls.
const MUSIC_BODY: f32 = ART + 6. + 15. + 4. + ACTIONS_HEIGHT;
/// Where music's floating artwork, scrubber and controls sit, leaving the
/// same margin below the controls as above the artwork.
const MUSIC_ART_Y: f32 = 14.;
const MUSIC_TIMES_Y: f32 = 66.;
const MUSIC_ACTIONS_Y: f32 = 88.;
/// Room a Standard bar's popup keeps below the bar for its tallest card.
pub(super) const CARD_ROOM: f32 = GAP + DETACHED_TOP + MUSIC_BODY + CARD_BOTTOM;
/// Concave corners where an attached card meets the bar.
pub(super) const SHOULDER: f32 = 12.;
const CARD_RADIUS: f32 = 22.;
/// The open island's corners: the panel's own at the top, rounder below.
const OPEN_RADIUS: f32 = 22.;
/// A pill the island paints itself (the Dark style): as tall as the title
/// line, centred in the slot, so it reads as a pill on any bar height.
pub(super) const PILL: f32 = 28.;
/// The open Dark island's top corners, under the bar.
const PILL_OPEN_TOP: f32 = 18.;
/// A very clear bar would leave the details unreadable over the wallpaper.
const MIN_OPACITY: f32 = 0.7;
/// How far the island has opened before what is below the title shows.
/// From then on it also takes the pointer, where the outline has reached:
/// a control that can be seen can be pressed.
pub(super) const CONTENT_FROM: f32 = 0.45;
fn shown_at(progress: f32, i: usize) -> bool {
    i == 0 || i == 4 || progress > CONTENT_FROM
}

#[derive(Default)]
struct State {
    hovered: bool,
    pointer_left: bool,
    /// Remember a press on the card, never a press on one of its controls.
    press_to_hold: bool,
    last_frame: Option<std::time::Instant>,
    submitted: bool,
    /// Vertical touchpad travel in the current gesture.
    swipe: f32,
    swipe_at: Option<std::time::Instant>,
    /// This gesture has already asked for a dismissal.
    swiped: bool,
}
/// Touchpad travel that counts as a swipe, in either direction.
const SWIPE: f32 = 40.;
/// A pause this long starts a new gesture.
const SWIPE_GAP: std::time::Duration = std::time::Duration::from_millis(250);
/// Visible geometry of a fully open card. The popup surface reserves room
/// for the tallest body, but the compact and expanded controls end at
/// different offsets inside it. Interpolate the edge that is actually drawn.
#[derive(Clone, Copy)]
pub(super) struct Outline {
    /// The chooser or the notification list fills the card below the title.
    pub chooser: bool,
    /// A Standard panel keeps its resting identity above the card header.
    pub card_header: bool,
    /// Additional space for the rows below the header.
    pub card_extra: f32,
    /// On a Standard bar the card continues the bar, in its colour. When the
    /// island has a colour of its own the card floats beneath it instead.
    pub joined: bool,
    /// Music's artwork disc leads the card, beside the title and artist.
    pub art: bool,
    /// Nothing sits between the details and the actions.
    pub tight: bool,
    /// Quick action tiles take the place of both.
    pub tiles: bool,
}
impl Outline {
    pub(super) fn bottom(self, frame: super::host::Frame) -> f32 {
        if frame.attached {
            self.card_top(frame) + self.card_height()
        } else {
            self.floating_bottom(frame)
        }
    }
    fn floating_bottom(self, frame: super::host::Frame) -> f32 {
        frame.popup_height() + self.card_extra - self.lift()
    }
    fn card_top(self, frame: super::host::Frame) -> f32 {
        frame.bar() + if self.joined { 0. } else { GAP }
    }
    fn top_padding(self) -> f32 {
        let inset = if self.joined { JOINED_TOP } else { DETACHED_TOP };
        inset + if self.card_header { CARD_HEADER } else { 0. }
    }
    fn card_height(self) -> f32 {
        let body = if self.chooser {
            HEIGHT - 50.
        } else if self.art {
            MUSIC_BODY - self.lift()
        } else if self.tiles {
            quick_actions::HEIGHT
        } else {
            ACTIONS_Y - META_Y - self.lift() + ACTIONS_HEIGHT
        };
        self.top_padding() + body + self.card_extra + CARD_BOTTOM
    }
    fn lift(self) -> f32 {
        if self.tight && !self.chooser { TIGHT } else { 0. }
    }
}
pub(super) struct Surface<'a> {
    /// A Settings specimen shares its window with other controls. Its host
    /// bar is drawn here, and clicks or scrolls elsewhere belong to the page.
    pub embedded: bool,
    pub palette: Palette,
    pub frame: super::host::Frame,
    pub show_content: bool,
    pub slot_width: f32,
    pub outline: Outline,
    /// The final reading width and native window are independent of the
    /// expanding outline. Changing the clip never reflows the controls.
    pub width: f32,
    pub window_height: f32,
    pub height_delta: f32,
    /// Only the new window may retire its preview, after the first frame.
    pub handoff: Option<window::Id>,
    pub peek: bool,
    /// Buttons the open title line keeps before Collapse: the list's Clear
    /// all, 0 for other cards.
    pub tools: f32,
    /// The badge or icon row beside the title, 0 when there is none.
    pub others_width: f32,
    /// How much of it the resting title mirrors on its left to stay centred.
    pub balance: f32,
    /// The details may wrap onto a second line (a notification's message).
    pub wrap_meta: bool,
    /// In reading and keyboard order: title, pin, details, actions,
    /// activities, times, artwork and secondary activities.
    pub children: Vec<Element<'a, Message>>,
    pub progress: f32,
    pub popup: bool,
    pub animate: bool,
    /// Report pointer motion, only needed while waiting for it to rest.
    pub waiting: bool,
    /// Start, elapsed share and color of an optional line beneath the
    /// details.
    pub bar: Option<(f32, f32, Color)>,
}
impl Surface<'_> {
    /// The resting slot. On a Standard bar it is also where the title stays.
    fn slot(&self, b: Rectangle) -> Rectangle {
        Rectangle {
            x: b.x + (b.width - self.slot_width) / 2.,
            y: b.y,
            width: self.slot_width,
            height: if self.popup {
                self.frame.bar()
            } else {
                self.frame.height
            },
        }
    }
    /// An attached card: it widens from the slot and drops from the bar.
    fn card(&self, b: Rectangle) -> Rectangle {
        let width =
            self.slot_width + (self.width - self.slot_width) * self.progress;
        Rectangle {
            x: (b.x + (b.width - width) / 2.).round(),
            y: b.y + self.outline.card_top(self.frame),
            width: width.round(),
            height: (self.outline.card_height() + self.height_delta).max(0.) * self.progress,
        }
    }
    fn content_top(&self) -> f32 {
        self.outline.card_top(self.frame) + self.outline.top_padding()
    }
    fn contains(&self, b: Rectangle, cursor: mouse::Cursor) -> bool {
        if self.frame.attached && self.popup {
            cursor.is_over(self.slot(b)) || cursor.is_over(self.card(b))
        } else {
            cursor.is_over(self.rect(b))
        }
    }
    /// Keep a peek alive across the detached gap and during diagonal
    /// travel to a control that the opening animation has yet to reveal.
    /// This tolerance never enlarges a button's click target.
    fn hovering(&self, bounds: Rectangle, cursor: mouse::Cursor) -> bool {
        if !self.popup || !self.peek {
            return self.contains(bounds, cursor);
        }
        let Some(point) = cursor.position() else {
            return false;
        };
        let y = point.y - bounds.y;
        let first = self.frame.bar();
        let bottom = self.outline.bottom(self.frame);
        let distance = (point.x - bounds.center_x()).abs();
        // A trapezoid grows out of the slot towards the card's first row.
        let travel = (y / first.max(1.)).clamp(0., 1.);
        let reach = self.slot_width + (self.width - self.slot_width) * travel;
        y >= 0. && y <= bottom + 6. && distance <= reach / 2. + 6.
    }
    fn rect(&self, b: Rectangle) -> Rectangle {
        let start = self.frame.height
            + if self.popup {
                2. * self.frame.padding
            } else {
                0.
            };
        let width = if self.popup {
            self.slot_width
                + 2. * self.frame.padding
                + (self.width - self.slot_width) * self.progress
        } else {
            self.slot_width
        };
        Rectangle {
            x: b.x + (b.width - width) / 2.,
            y: b.y,
            width,
            height: start
                + (self.outline.floating_bottom(self.frame) + self.height_delta
                    - start)
                    * self.progress,
        }
    }
}
impl Surface<'_> {
    /// The Dark style's resting pill, in this surface's coordinates.
    fn pill(&self, b: Rectangle) -> Rectangle {
        let height = PILL.min(self.frame.height);
        Rectangle {
            x: b.x + (b.width - self.slot_width) / 2.,
            y: b.y
                + (self.frame.height - height) / 2.
                + if self.popup { self.frame.padding } else { 0. },
            width: self.slot_width,
            height,
        }
    }
    /// The painted shape: the panel-owned rect, or for an own pill one that
    /// grows from exactly the resting pill so nothing jumps.
    fn shape(&self, b: Rectangle) -> Rectangle {
        let rect = self.rect(b);
        if !self.palette.own_pill {
            return rect;
        }
        let pill = self.pill(b);
        let p = if self.popup { self.progress } else { 0. };
        let lerp = |a: f32, b: f32| a + (b - a) * p;
        let x = lerp(pill.x, rect.x);
        let y = lerp(pill.y, rect.y);
        Rectangle {
            x,
            y,
            width: lerp(pill.x + pill.width, rect.x + rect.width) - x,
            height: lerp(pill.y + pill.height, rect.y + rect.height) - y,
        }
    }
    /// Child `i` is drawn: the title line always, the rest once the island
    /// has opened far enough.
    fn content_shown(&self, i: usize) -> bool {
        shown_at(self.progress, i)
    }
}
impl Widget<Message, Theme, Renderer> for Surface<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }
    fn children(&self) -> Vec<Tree> {
        self.children.iter().map(Tree::new).collect()
    }
    fn diff(&mut self, t: &mut Tree) {
        t.diff_children(&mut self.children)
    }
    fn size(&self) -> Size<Length> {
        Size::new(
            Length::Fixed(if self.popup {
                self.frame.outer_width(self.width)
            } else {
                self.slot_width
            }),
            Length::Fixed(if self.popup {
                self.window_height
            } else {
                self.frame.height
            }),
        )
    }
    fn layout(&mut self, t: &mut Tree, r: &Renderer, _: &layout::Limits) -> layout::Node {
        let p = self.progress;
        let outer_width = if self.popup {
            self.frame.outer_width(self.width)
        } else {
            self.slot_width
        };
        let top = self.frame.inset() + if self.popup { self.frame.padding } else { 0. };
        let attached = self.frame.attached;
        let compact = COMPACT_WIDTH.min(self.slot_width);
        // A full-size Standard slot keeps its title in the bar.
        let w = if attached && !self.outline.card_header {
            compact
        } else {
            compact + (self.width - compact) * p
        };
        let inset = if attached { 12. } else { 12. + 2. * p };
        let (left, right) = (
            (outer_width - w) / 2. + inset,
            (outer_width + w) / 2. - inset,
        );
        let inner = right - left;
        // Attached details start under the title's glyph, with no indent;
        // actions may use the card's full width, centred.
        // Reserve the final width from the first frame. The outline is
        // the mask, so text wrapping and hit targets stay put as it grows.
        let edge = (outer_width - self.width) / 2.;
        let (card_left, card_inner, action_left, action_inner) = if attached {
            (edge + 24., self.width - 48., edge + 12., self.width - 24.)
        } else {
            (edge + 14., self.width - 28., edge + 14., self.width - 28.)
        };
        let rise = if self.outline.card_header {
            self.content_top() - CARD_HEADER - top
        } else if attached {
            0.
        } else {
            6. * p
        };
        let lift = self.outline.lift();
        // The first line of an attached card, and what follows it.
        let first = self.content_top() - top;
        let art = if self.outline.art { ART + 10. } else { 0. };
        // Tiles start under the title and end where the actions would.
        let actions_height =
            if self.outline.tiles { quick_actions::HEIGHT } else { ACTIONS_HEIGHT };
        let (meta, times_y, actions_y, art_y) = match (attached, self.outline.art) {
            (true, true) => (
                (card_left + art, first + 2., card_inner - art, ART - 4.),
                first + ART + 6.,
                first + ART + 6. + 15. + 4. - lift,
                first,
            ),
            (true, false) => (
                (card_left, first, card_inner, 0.),
                first + 26.,
                first
                    + if self.outline.chooser || self.outline.tiles {
                        0.
                    } else {
                        ACTIONS_Y - META_Y - lift
                    },
                first,
            ),
            (false, true) => (
                (card_left + art, META_Y, card_inner - art, 0.),
                MUSIC_TIMES_Y,
                MUSIC_ACTIONS_Y - lift,
                MUSIC_ART_Y,
            ),
            (false, false) => (
                (
                    card_left + TEXT_INDENT,
                    META_Y,
                    card_inner - TEXT_INDENT,
                    0.,
                ),
                66.,
                if self.outline.chooser {
                    40.
                } else {
                    ACTIONS_Y - lift + ACTIONS_HEIGHT - actions_height
                },
                MUSIC_ART_Y,
            ),
        };
        let meta_height = match meta.3 {
            0. if self.wrap_meta => 32.,
            0. => 18.,
            height => height,
        };
        let mut place = |index: usize, x: f32, y: f32, width: f32, height: f32| {
            self.children[index]
                .as_widget_mut()
                .layout(
                    &mut t.children[index],
                    r,
                    &layout::Limits::new(Size::ZERO, Size::new(width.max(0.), height)),
                )
                .move_to(Point::new(x, y + top))
        };
        let actions = place(
            3,
            0.,
            actions_y,
            action_inner,
            if self.outline.chooser {
                HEIGHT - 50. + self.outline.card_extra
            } else {
                actions_height
            },
        );
        let width = actions.size().width;
        let (others, balance, tools) = (self.others_width, self.balance, self.tools);
        let nodes = vec![
            place(
                0,
                left + balance * (1. - p),
                2. + rise,
                inner - (PIN_WIDTH + 4. + tools) * p - balance * (1. - p) - others,
                TITLE_HEIGHT,
            ),
            place(
                1,
                (if attached && !self.outline.card_header {
                    right
                } else {
                    action_left + action_inner
                }) - PIN_WIDTH
                    - tools,
                if attached { 2. + rise } else { 8. },
                PIN_WIDTH + tools,
                28.,
            ),
            place(2, meta.0, meta.1, meta.2, meta_height),
            actions.move_to(Point::new(
                action_left + (action_inner - width) / 2.,
                top + actions_y,
            )),
            place(
                4,
                right - others - (PIN_WIDTH + 4. + tools) * p,
                // Centred on the title line.
                6. + rise,
                others,
                20.,
            ),
            place(5, card_left, times_y, card_inner, 15.),
            place(6, card_left, art_y, ART, ART),
            place(
                7,
                action_left,
                actions_y + actions_height + 8.,
                action_inner,
                self.outline.card_extra,
            ),
        ];
        layout::Node::with_children(
            Size::new(
                outer_width,
                if self.popup {
                    self.window_height
                } else {
                    self.frame.height
                },
            ),
            nodes,
        )
    }
    fn operate(&mut self, t: &mut Tree, l: Layout<'_>, r: &Renderer, o: &mut dyn Operation) {
        if !self.show_content {
            return;
        }
        let progress = self.progress;
        for (i, ((c, t), l)) in self
            .children
            .iter_mut()
            .zip(&mut t.children)
            .zip(l.children())
            .enumerate()
        {
            if shown_at(progress, i) {
                c.as_widget_mut().operate(t, l, r, o)
            }
        }
    }
    fn update(
        &mut self,
        t: &mut Tree,
        event: &Event,
        l: Layout<'_>,
        cursor: mouse::Cursor,
        r: &Renderer,
        clip: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let rect = self.rect(l.bounds());
        let state = t.state.downcast_mut::<State>();
        // The panel proxy can retain an Available cursor after CursorLeft.
        // Fence that stale position until actual pointer reentry, including
        // redraws, so tooltips and pressed controls cannot stay active outside.
        match event {
            Event::Mouse(mouse::Event::CursorLeft) => {
                state.pointer_left = true;
                state.press_to_hold = false;
            }
            Event::Mouse(mouse::Event::CursorEntered | mouse::Event::CursorMoved { .. }) => {
                state.pointer_left = false;
            }
            _ => {}
        }
        let cursor = if state.pointer_left {
            mouse::Cursor::Unavailable
        } else {
            cursor
        };
        if matches!(event, Event::Mouse(_)) {
            if crate::tools::preview() && std::env::var_os("HALCYON_ACTIVITY_TRACE").is_some() {
                eprintln!(
                    "surface popup={} event={event:?} cursor={cursor:?} rect={rect:?}",
                    self.popup
                );
            }
            let entered = !self.embedded && matches!(event, Event::Mouse(mouse::Event::CursorEntered));
            let left = matches!(event, Event::Mouse(mouse::Event::CursorLeft));
            let inside = !left
                && ((entered && cursor.position().is_none()) || self.hovering(l.bounds(), cursor));
            if inside != state.hovered || entered || left {
                state.hovered = inside;
                shell.publish(if inside {
                    Message::Enter(self.popup)
                } else {
                    Message::Leave(self.popup)
                });
            } else if self.waiting
                && inside
                && matches!(event, Event::Mouse(mouse::Event::CursorMoved { .. }))
            {
                shell.publish(Message::Moved);
            }
        }
        if let Some(id) = self.handoff
            && matches!(event, Event::Window(window::Event::RedrawRequested(_)))
        {
            // RedrawRequested runs before the buffer is submitted. On the
            // next redraw we can safely retire the smaller preview.
            if state.submitted {
                shell.publish(Message::ExpansionDrawn(id));
            } else {
                state.submitted = true;
                shell.request_redraw();
            }
        }
        if let Event::Window(window::Event::RedrawRequested(at)) = event
            && self.animate
        {
            // Keep up with high refresh displays. Schedule with the next
            // compositor frame and bound repeat requests from one draw.
            let cadence = std::time::Duration::from_micros(4_100);
            if state
                .last_frame
                .is_none_or(|last| at.saturating_duration_since(last) >= cadence)
            {
                state.last_frame = Some(*at);
                shell.publish(Message::Frame(*at));
            }
            shell.request_redraw_at(state.last_frame.unwrap_or(*at) + cadence);
        }
        let in_outline = self.contains(l.bounds(), cursor);
        let (show, progress) = (self.show_content, self.progress);
        for (i, ((c, t), l)) in self
            .children
            .iter_mut()
            .zip(&mut t.children)
            .zip(l.children())
            .enumerate()
        {
            if show && shown_at(progress, i) {
                // Outside the outline it has grown to, a control is still
                // hidden: the pointer does not reach it there.
                let cursor = if i == 0 || i == 4 || in_outline {
                    cursor
                } else {
                    mouse::Cursor::Unavailable
                };
                c.as_widget_mut()
                    .update(t, event, l, cursor, r, clip, shell, viewport)
            }
        }
        if matches!(
            event,
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
        ) && !self.embedded
            && !self.contains(l.bounds(), cursor)
            && self.popup
        {
            shell.publish(Message::Close);
        }
        match event {
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
                if std::mem::take(&mut state.press_to_hold)
                    && in_outline
                    && !shell.is_event_captured() =>
            {
                // The panel proxy dismisses a new grab when the previous
                // popup still owns a pressed button. Release it first, as
                // the title's native button does.
                shell.publish(Message::Hold);
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonPressed(button))
                if in_outline =>
            {
                match button {
                    mouse::Button::Left
                        if (self.peek
                            || (self.outline.card_header && cursor.is_over(self.slot(l.bounds()))))
                            && !shell.is_event_captured() =>
                    {
                        state.press_to_hold = true;
                        shell.capture_event();
                    }
                    mouse::Button::Middle => shell.publish(Message::Middle),
                    // A notification row's own menu takes its right-click.
                    mouse::Button::Right if !shell.is_event_captured() => {
                        shell.publish(Message::Secondary)
                    }
                    _ => {}
                }
            }
            // Touchpads scroll in pixels; a wheel's lines are left alone.
            // Natural scrolling flips the sign, so either way is a swipe.
            Event::Mouse(mouse::Event::WheelScrolled {
                delta: mouse::ScrollDelta::Pixels { y, .. },
            }) if !self.embedded && !shell.is_event_captured() && self.contains(l.bounds(), cursor) => {
                let now = std::time::Instant::now();
                if state
                    .swipe_at
                    .is_none_or(|at| now.saturating_duration_since(at) > SWIPE_GAP)
                {
                    state.swipe = 0.;
                    state.swiped = false;
                }
                state.swipe_at = Some(now);
                state.swipe += y;
                if !state.swiped && state.swipe.abs() >= SWIPE {
                    state.swiped = true;
                    shell.publish(Message::Swipe);
                }
            }
            _ => {}
        }
    }
    fn mouse_interaction(
        &self,
        t: &Tree,
        l: Layout<'_>,
        cursor: mouse::Cursor,
        v: &Rectangle,
        r: &Renderer,
    ) -> mouse::Interaction {
        if !self.show_content {
            return mouse::Interaction::default();
        }
        let cursor = if t.state.downcast_ref::<State>().pointer_left {
            mouse::Cursor::Unavailable
        } else {
            cursor
        };
        let in_outline = self.contains(l.bounds(), cursor);
        self.children
            .iter()
            .zip(&t.children)
            .zip(l.children())
            .enumerate()
            .filter(|(i, _)| self.content_shown(*i))
            .map(|(i, ((c, t), l))| {
                let cursor = if i == 0 || i == 4 || in_outline {
                    cursor
                } else {
                    mouse::Cursor::Unavailable
                };
                c.as_widget().mouse_interaction(t, l, cursor, v, r)
            })
            .max()
            .unwrap_or_default()
    }
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        if !self.show_content {
            return None;
        }
        if self.progress <= CONTENT_FROM {
            return None;
        }
        overlay::from_children(
            &mut self.children,
            tree,
            layout,
            renderer,
            viewport,
            translation,
        )
    }
    fn draw(
        &self,
        t: &Tree,
        r: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        l: Layout<'_>,
        cursor: mouse::Cursor,
        v: &Rectangle,
    ) {
        if !self.show_content {
            return;
        }
        let cursor = if t.state.downcast_ref::<State>().pointer_left {
            mouse::Cursor::Unavailable
        } else {
            cursor
        };
        if self.frame.attached && self.popup {
            if self.embedded {
                if let Some(clip) = l.bounds().intersection(v) {
                    r.with_layer(clip, |r| {
                        if self.outline.joined {
                            r.fill_quad(renderer::Quad {
                                bounds: Rectangle { height: self.frame.bar(), ..l.bounds() },
                                border: Border { radius: 8.into(), ..Default::default() },
                                ..Default::default()
                            }, alpha(self.palette.surface, self.frame.opacity.max(MIN_OPACITY)));
                        }
                        self.draw_attached(t, r, theme, style, l, cursor, &clip);
                    });
                }
                return;
            }
            return self.draw_attached(t, r, theme, style, l, cursor, v);
        }
        let rect = self.shape(l.bounds());
        let own = self.palette.own_pill;
        let p = self.progress;
        let (top_radius, bottom_radius) = if own {
            let rest = rect.height.min(PILL) / 2.;
            (
                rest + (PILL_OPEN_TOP - rest) * p,
                rest + (OPEN_RADIUS - rest) * p,
            )
        } else {
            let top = self
                .frame
                .radius
                .min((self.frame.height + 2. * self.frame.padding) / 2.)
                .min(rect.width / 2.);
            (top, top + (OPEN_RADIUS - top) * p)
        };
        let radius = cosmic::iced::border::Radius {
            top_left: top_radius,
            top_right: top_radius,
            bottom_left: bottom_radius,
            bottom_right: bottom_radius,
        };
        // Resting content belongs to the panel under "Follow the theme": the
        // surface and its outline only appear as the popup grows. The Dark
        // style paints its own pill at rest and open.
        let shown = if own || self.embedded { 1. } else { p };
        r.fill_quad(
            renderer::Quad {
                bounds: rect,
                border: Border {
                    radius,
                    width: shown,
                    color: alpha(self.palette.line, self.palette.line.a * shown),
                },
                ..Default::default()
            },
            alpha(self.palette.surface, shown),
        );
        if let Some(clip) = rect.intersection(v) {
            r.with_layer(clip, |r| {
                for (i, ((c, t), l)) in self
                    .children
                    .iter()
                    .zip(&t.children)
                    .zip(l.children())
                    .enumerate()
                {
                    if !(self.outline.chooser && matches!(i, 2 | 5 | 6)) && self.content_shown(i) {
                        c.as_widget().draw(t, r, theme, style, l, cursor, &clip)
                    }
                }
                self.draw_bar(r, l);
            });
        }
    }
}
impl Surface<'_> {
    /// The elapsed line beneath the details, spanning the card symmetrically.
    fn draw_bar(&self, r: &mut Renderer, l: Layout<'_>) {
        let Some(((start, fraction, color), details)) = self.bar.zip(l.children().nth(2)) else {
            return;
        };
        if self.progress <= 0.5 || self.outline.chooser {
            return;
        }
        let reveal = ((self.progress - 0.5) / 0.4).clamp(0., 1.);
        // Artwork indents the text, but the track always spans the body.
        let inset = if self.frame.attached { 24. } else { 14. };
        let track = Rectangle {
            x: l.bounds().center_x() - self.width / 2. + inset,
            width: (self.width - 2. * inset).max(0.),
            y: details.bounds().y + details.bounds().height + 4.,
            height: 3.,
            ..details.bounds()
        };
        let fill = |bounds: Rectangle, color: Color, r: &mut Renderer| {
            r.fill_quad(
                renderer::Quad {
                    bounds,
                    border: Border {
                        radius: 1.5.into(),
                        ..Default::default()
                    },
                    ..Default::default()
                },
                color,
            );
        };
        fill(track, alpha(self.palette.track, reveal), r);
        fill(
            Rectangle {
                x: track.x + track.width * start.clamp(0., 1.),
                width: track.width * fraction.clamp(0., 1. - start.clamp(0., 1.)),
                ..track
            },
            alpha(color, reveal),
            r,
        );
    }
    /// A Standard bar keeps its title in place. A card in the bar's own
    /// colour hangs from its lower edge, joined by concave shoulders so the
    /// two read as one shape. A card in a colour of its own floats a few
    /// pixels below instead, a clean rounded card with a fine outline, while
    /// its pill stays in the bar.
    #[allow(clippy::too_many_arguments)]
    fn draw_attached(
        &self,
        t: &Tree,
        r: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        l: Layout<'_>,
        cursor: mouse::Cursor,
        v: &Rectangle,
    ) {
        let card = self.card(l.bounds());
        let p = self.progress;
        let fill = if self.outline.joined {
            alpha(self.palette.surface, self.frame.opacity.max(MIN_OPACITY))
        } else {
            self.palette.surface
        };
        if self.palette.own_pill && !self.outline.card_header {
            let pill = self.pill(l.bounds());
            r.fill_quad(
                renderer::Quad {
                    bounds: pill,
                    border: Border {
                        radius: (pill.height / 2.).into(),
                        ..Default::default()
                    },
                    ..Default::default()
                },
                self.palette.surface,
            );
        }
        if card.height > 0.5 {
            let radius = CARD_RADIUS.min(card.height / 2.).min(card.width / 2.);
            let (radius, border) = if self.outline.joined {
                // The bar continued: square on top, rounding as it opens.
                (
                    cosmic::iced::border::Radius {
                        top_left: 0.,
                        top_right: 0.,
                        bottom_left: radius * p,
                        bottom_right: radius * p,
                    },
                    Border::default(),
                )
            } else {
                let radius = radius.into();
                (
                    radius,
                    Border {
                        radius,
                        width: 1.,
                        color: alpha(self.palette.line, self.palette.line.a * p),
                    },
                )
            };
            // Meet a translucent panel at its own opacity, then give names
            // and controls a solid background above the window being dragged from.
            let background: cosmic::iced::Background = if self.outline.joined && fill.a < 1. {
                cosmic::iced::gradient::Linear::new(cosmic::iced::Radians::PI)
                    .add_stop(0., fill)
                    .add_stop((CARD_HEADER / card.height).min(1.), self.palette.surface)
                    .into()
            } else {
                fill.into()
            };
            r.fill_quad(
                renderer::Quad {
                    bounds: card,
                    border: Border { radius, ..border },
                    ..Default::default()
                },
                background,
            );
            let s = (SHOULDER * p).min(card.height).round();
            if s >= 1. && self.outline.joined {
                for (corner, centre) in [
                    (card.x - s, card.x - s),
                    (card.x + card.width, card.x + card.width + s),
                ] {
                    // A ring whose inner edge is the fillet, clipped to the
                    // corner square, leaves only the concave fill behind.
                    let ring = Rectangle {
                        x: centre - 2. * s,
                        y: card.y + s - 2. * s,
                        width: 4. * s,
                        height: 4. * s,
                    };
                    r.with_layer(
                        Rectangle {
                            x: corner,
                            y: card.y,
                            width: s,
                            height: s,
                        },
                        |r| {
                            r.fill_quad(
                                renderer::Quad {
                                    bounds: ring,
                                    border: Border {
                                        radius: (2. * s).into(),
                                        width: s,
                                        color: fill,
                                    },
                                    ..Default::default()
                                },
                                Color::TRANSPARENT,
                            )
                        },
                    );
                }
            }
        }
        let children = self.children.iter().zip(&t.children).zip(l.children());
        for (i, ((c, t), l)) in children.enumerate() {
            // A header that fits the panel slot stays on the bar.
            if !self.outline.card_header && (i == 0 || i == 4 || (i == 1 && self.content_shown(i))) {
                c.as_widget().draw(t, r, theme, style, l, cursor, v)
            }
        }
        if let Some(clip) = card.intersection(v) {
            r.with_layer(clip, |r| {
                let children = self.children.iter().zip(&t.children).zip(l.children());
                for (i, ((c, t), l)) in children.enumerate() {
                    if (self.outline.card_header || matches!(i, 2 | 3 | 5 | 6 | 7))
                        && !(self.outline.chooser && matches!(i, 2 | 5 | 6))
                        && self.content_shown(i)
                    {
                        c.as_widget().draw(t, r, theme, style, l, cursor, &clip)
                    }
                }
                self.draw_bar(r, l);
            });
        }
    }
}
impl<'a> From<Surface<'a>> for Element<'a, Message> {
    fn from(value: Surface<'a>) -> Self {
        Element::new(value)
    }
}
