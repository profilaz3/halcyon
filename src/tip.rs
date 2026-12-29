//! Tooltips that also appear on keyboard focus. COSMIC's tooltips open only
//! under the pointer, so a keyboard user never saw what an icon button says,
//! and they hide their control from screen readers. [`tip`] shows its words
//! above the control while the pointer is over it or it has focus, and
//! leaves the control in the accessibility tree.
use cosmic::iced::advanced::widget::{Operation, Tree, operation, tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, layout, overlay, renderer};
use cosmic::iced::{Event, Length, Point, Rectangle, Size, Vector, mouse};
use cosmic::widget::{container, text};
use cosmic::{Element, Renderer, Theme};
use iced_accessibility::A11yTree;
use std::time::{Duration, Instant};

/// The widest a tooltip grows before its text wraps.
const MAX_WIDTH: f32 = 320.;
/// The space between a control and its tooltip.
const GAP: f32 = 4.;
/// How long the pointer rests before a tooltip that would be in the way of
/// one passing through.
const REST: Duration = Duration::from_millis(320);

fn label<'a, M: 'a>(words: &str) -> Element<'a, M> {
    container(text::body(words.to_owned()).size(12))
        .max_width(MAX_WIDTH)
        .padding(8)
        .class(cosmic::theme::Container::Tooltip)
        .into()
}

/// `content` with `words` as its tooltip, on hover and on keyboard focus.
pub(crate) fn tip<'a, M: 'a>(content: impl Into<Element<'a, M>>, words: &str) -> Element<'a, M> {
    Element::new(Tip {
        content: content.into(),
        tip: label(words),
        delay: Duration::ZERO,
        description: None,
    })
}

/// A setting's title with `words` as its explanation: a tooltip once the
/// pointer rests on it, and what a screen reader reads after the title.
pub(crate) fn explained<'a, M: 'a>(
    title: impl Into<Element<'a, M>>,
    words: &str,
) -> Element<'a, M> {
    Element::new(Tip {
        content: title.into(),
        tip: label(words),
        delay: REST,
        description: Some(words.to_owned()),
    })
}

/// Small cards have no space outside their layer for an overlay. Wait
/// while the pointer passes through. Keyboard focus is always immediate.
pub(crate) fn widget_tip<'a, M: 'a>(
    content: impl Into<Element<'a, M>>,
    words: &str,
) -> Element<'a, M> {
    Element::new(Tip {
        content: content.into(),
        tip: label(words),
        delay: REST,
        description: None,
    })
}

struct Tip<'a, M> {
    content: Element<'a, M>,
    tip: Element<'a, M>,
    delay: Duration,
    /// The words for screen readers, when the content does not say them.
    description: Option<String>,
}

/// Whether anything inside has keyboard focus.
struct Focused(bool);
impl Operation for Focused {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }
    fn focusable(
        &mut self,
        _id: Option<&cosmic::widget::Id>,
        _bounds: Rectangle,
        state: &mut dyn operation::Focusable,
    ) {
        self.0 |= state.is_focused();
    }
}

/// Whether the pointer is over the control.
#[derive(Default)]
struct Hovered {
    open: bool,
    deadline: Option<Instant>,
}

impl<M> Widget<M, Theme, Renderer> for Tip<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Hovered>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(Hovered::default())
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content), Tree::new(&self.tip)]
    }
    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(&mut [&mut self.content, &mut self.tip]);
    }
    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }
    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }
    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        if matches!(
            event,
            Event::Mouse(_) | Event::Window(cosmic::iced::window::Event::RedrawRequested(_))
        ) {
            let hovered = tree.state.downcast_mut::<Hovered>();
            let over = !matches!(event, Event::Mouse(mouse::Event::CursorLeft))
                && cursor.is_over(layout.bounds());
            if !over {
                hovered.deadline = None;
                if std::mem::take(&mut hovered.open) {
                    shell.request_redraw();
                }
            } else if !hovered.open {
                let now = Instant::now();
                let due = *hovered.deadline.get_or_insert(now + self.delay);
                if now >= due {
                    hovered.open = true;
                    hovered.deadline = None;
                    shell.request_redraw();
                } else {
                    shell.request_redraw_at(due);
                }
            }
        }
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }
    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
    }
    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }
    fn drag_destinations(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        rectangles: &mut cosmic::iced::advanced::clipboard::DndDestinationRectangles,
    ) {
        self.content
            .as_widget()
            .drag_destinations(&tree.children[0], layout, renderer, rectangles);
    }
    fn a11y_nodes(&self, layout: Layout<'_>, tree: &Tree, cursor: mouse::Cursor) -> A11yTree {
        let mut nodes = self
            .content
            .as_widget()
            .a11y_nodes(layout, &tree.children[0], cursor);
        if let Some(description) = &self.description {
            for node in nodes.root_mut() {
                node.node_mut().set_description(description.clone());
            }
        }
        nodes
    }
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        let hovered = tree.state.downcast_ref::<Hovered>().open;
        let [content, tip] = &mut tree.children[..] else {
            return None;
        };
        let mut focused = Focused(false);
        self.content
            .as_widget_mut()
            .operate(content, layout, renderer, &mut focused);
        // A list the control opened wins over its tooltip.
        let inner =
            self.content
                .as_widget_mut()
                .overlay(content, layout, renderer, viewport, translation);
        if inner.is_some() || !(hovered || focused.0) {
            return inner;
        }
        Some(overlay::Element::new(Box::new(Shown {
            tip: &mut self.tip,
            tree: tip,
            anchor: layout.bounds() + translation,
        })))
    }
}

/// The tooltip of a focused control, above it, or below it at the top edge.
struct Shown<'b, 'a, M> {
    tip: &'b mut Element<'a, M>,
    tree: &'b mut Tree,
    anchor: Rectangle,
}

/// Where a `size` tooltip goes for a control at `anchor` in a `window`.
fn place(anchor: Rectangle, size: Size, window: Size) -> Point {
    let x = (anchor.center_x() - size.width / 2.)
        .min(window.width - size.width)
        .max(0.);
    let above = anchor.y - GAP - size.height;
    let y = if above >= 0. {
        above
    } else {
        anchor.y + anchor.height + GAP
    };
    Point::new(x, y.min(window.height - size.height).max(0.))
}

impl<M> overlay::Overlay<M, Theme, Renderer> for Shown<'_, '_, M> {
    fn layout(&mut self, renderer: &Renderer, bounds: Size) -> layout::Node {
        let widest = Size::new(MAX_WIDTH.min(bounds.width), bounds.height);
        let limits = layout::Limits::new(Size::ZERO, widest);
        let node = self
            .tip
            .as_widget_mut()
            .layout(self.tree, renderer, &limits);
        let at = place(self.anchor, node.size(), bounds);
        node.move_to(at)
    }
    fn draw(
        &self,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        self.tip.as_widget().draw(
            self.tree,
            renderer,
            theme,
            style,
            layout,
            cursor,
            &layout.bounds(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tip_sits_above_its_control_and_inside_the_window() {
        let window = Size::new(820., 600.);
        let size = Size::new(120., 30.);
        let middle = Rectangle::new(Point::new(400., 300.), Size::new(20., 20.));
        assert_eq!(place(middle, size, window), Point::new(350., 266.));
        let strip = Size::new(365., 66.);
        let first = Rectangle::new(Point::new(10., 8.), Size::new(42., 50.));
        assert_eq!(place(first, size, strip), Point::new(0., 36.));
        // At the top edge it goes below; at the right edge it moves left.
        let corner = Rectangle::new(Point::new(800., 4.), Size::new(20., 20.));
        assert_eq!(place(corner, size, window), Point::new(700., 28.));
    }
}
