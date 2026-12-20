//! A row with two presentations and one set of controls. The interactive
//! layer owns layout, accessibility, focus and input even while at rest.
//! Only the pixels change, so a pointer can never chase a moving target.
use cosmic::iced::advanced::widget::{Operation, Tree, operation, tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, layout, overlay, renderer};
use cosmic::iced::{Event, Length, Rectangle, Size, Vector, mouse, touch, window};
use cosmic::{Element, Renderer, Theme};
use iced_accessibility::A11yTree;

pub(crate) fn reveal<'a, M: 'a>(
    resting: Element<'a, M>,
    controls: Element<'a, M>,
) -> Element<'a, M> {
    Element::new(Reveal { controls, resting })
}

struct Reveal<'a, M> {
    controls: Element<'a, M>,
    resting: Element<'a, M>,
}

#[derive(Default)]
struct State {
    hovered: bool,
    focused: bool,
}

pub(super) fn focused<M>(
    child: &mut Element<'_, M>,
    tree: &mut Tree,
    layout: Layout<'_>,
    renderer: &Renderer,
) -> bool {
    let mut count = operation::focusable::count();
    child.as_widget_mut().operate(
        tree,
        layout,
        renderer,
        &mut operation::black_box(&mut count),
    );
    matches!(count.finish(), operation::Outcome::Some(n) if n.focused.is_some())
}

impl<M> Widget<M, Theme, Renderer> for Reveal<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.controls), Tree::new(&self.resting)]
    }
    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(&mut [&mut self.controls, &mut self.resting]);
    }
    fn size(&self) -> Size<Length> {
        self.controls.as_widget().size()
    }
    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let active = self
            .controls
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits);
        let size = active.size();
        let idle = self.resting.as_widget_mut().layout(
            &mut tree.children[1],
            renderer,
            &layout::Limits::new(Size::ZERO, size),
        );
        layout::Node::with_children(size, vec![active, idle])
    }
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.controls.as_widget_mut().operate(
            &mut tree.children[0],
            layout.child(0),
            renderer,
            operation,
        );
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
        let state = tree.state.downcast_mut::<State>();
        let over = cursor.is_over(layout.bounds());
        // Wayland moves the cursor to a finger as it lands. Use the last
        // frame to tell whether the person could see the target beforehand.
        if let Event::Touch(touch::Event::FingerPressed { position, .. }) = event
            && layout.bounds().contains(*position)
            && viewport.contains(*position)
            && !state.hovered
            && !state.focused
        {
            shell.capture_event();
            shell.request_redraw();
            return;
        }
        if matches!(event, Event::Window(window::Event::RedrawRequested(_))) {
            state.focused = focused(
                &mut self.controls,
                &mut tree.children[0],
                layout.child(0),
                renderer,
            );
            state.hovered = over;
        } else if over != state.hovered {
            shell.request_redraw();
        }
        self.controls.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout.child(0),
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
        let active = cursor.is_over(layout.bounds()) || tree.state.downcast_ref::<State>().focused;
        let (index, child) = if active {
            (0, &self.controls)
        } else {
            (1, &self.resting)
        };
        child.as_widget().draw(
            &tree.children[index],
            renderer,
            theme,
            style,
            layout.child(index),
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
        self.controls.as_widget().mouse_interaction(
            &tree.children[0],
            layout.child(0),
            cursor,
            viewport,
            renderer,
        )
    }
    fn a11y_nodes(&self, layout: Layout<'_>, tree: &Tree, cursor: mouse::Cursor) -> A11yTree {
        self.controls
            .as_widget()
            .a11y_nodes(layout.child(0), &tree.children[0], cursor)
    }
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        self.controls.as_widget_mut().overlay(
            &mut tree.children[0],
            layout.child(0),
            renderer,
            viewport,
            translation,
        )
    }
}
