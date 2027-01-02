//! Completes only the native slider that changed during a keyboard gesture.
//! Pointer release is still handled by the slider. Repeated arrow presses
//! share one completion; unrelated fields and forms never receive it.
use super::Message;
use cosmic::iced::advanced::widget::{Operation, Tree, tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, layout, overlay, renderer};
use cosmic::iced::{Event, Length, Rectangle, Size, Vector, keyboard, mouse, window};
use cosmic::{Element, Renderer, Theme};

pub(in crate::settings) fn completed_slider<'a>(
    content: Element<'a, Message>,
    complete: Message,
) -> Element<'a, Message> {
    Element::new(SliderKeys {
        content,
        complete: Some(complete),
        shielded: false,
    })
}

/// Route arrows once at the page boundary. In Settings, pointing at
/// a slider also permits arrow edits until something takes focus.
/// The boundary also keeps which control was pressed last, for Tab.
pub(in crate::settings) fn route_arrows(
    content: Element<'_, Message>,
    shielded: bool,
) -> Element<'_, Message> {
    Element::new(SliderKeys {
        content,
        complete: None,
        shielded,
    })
}

#[derive(Default)]
struct Focused(bool);
impl Operation for Focused {
    fn traverse(&mut self, visit: &mut dyn FnMut(&mut dyn Operation)) {
        if !self.0 {
            visit(self);
        }
    }
    fn focusable(
        &mut self,
        _: Option<&cosmic::widget::Id>,
        _: Rectangle,
        state: &mut dyn cosmic::iced::advanced::widget::operation::Focusable,
    ) {
        self.0 |= state.is_focused();
    }
}

struct SliderKeys<'a> {
    content: Element<'a, Message>,
    complete: Option<Message>,
    shielded: bool,
}
#[derive(Default)]
struct State {
    key: Option<keyboard::key::Physical>,
    shielded: bool,
    field: Option<cosmic::widget::Id>,
    pressed: super::tab::Pressed,
}

// Remember only an input identifier. The field itself, overlays, gestures
// and accessibility tree are removed while the shield is visible.
fn focused_field(tree: &Tree) -> Option<cosmic::widget::Id> {
    if let tree::State::Some(state) = &tree.state
        && state
            .downcast_ref::<cosmic::widget::text_input::State>()
            .is_some_and(|input| input.is_focused())
    {
        return tree.id.clone();
    }
    tree.children.iter().find_map(focused_field)
}

impl Widget<Message, Theme, Renderer> for SliderKeys<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }
    fn diff(&mut self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_mut(&mut self.content));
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
        let child = self.content.as_widget_mut();
        let node = child.layout(&mut tree.children[0], renderer, limits);
        let state = tree.state.downcast_mut::<State>();
        if std::mem::replace(&mut state.shielded, self.shielded)
            && !self.shielded
            && let Some(id) = state.field.take()
        {
            use cosmic::iced::advanced::widget::operation::focusable;
            child.operate(
                &mut tree.children[0],
                Layout::new(&node),
                renderer,
                &mut focusable::focus(id),
            );
            child.operate(
                &mut tree.children[0],
                Layout::new(&node),
                renderer,
                &mut crate::settings::navigation::FocusReveal::default(),
            );
        }
        node
    }
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        if self.complete.is_none() {
            let state = tree.state.downcast_mut::<State>();
            operation.custom(None, layout.bounds(), &mut state.pressed);
        }
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }
    fn a11y_nodes(
        &self,
        layout: Layout<'_>,
        tree: &Tree,
        cursor: mouse::Cursor,
    ) -> iced_accessibility::A11yTree {
        self.content
            .as_widget()
            .a11y_nodes(layout, &tree.children[0], cursor)
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        use keyboard::key::Named::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp};
        let arrow = match event {
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: keyboard::Key::Named(ArrowUp | ArrowDown | ArrowLeft | ArrowRight),
                physical_key,
                ..
            }) => Some(*physical_key),
            _ => None,
        };
        let Some(complete) = &self.complete else {
            let pressed = match event {
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => cursor.position(),
                Event::Touch(cosmic::iced::touch::Event::FingerPressed { position, .. }) => {
                    Some(*position)
                }
                _ => None,
            };
            let mut cursor = cursor;
            let child = self.content.as_widget_mut();
            if arrow.is_some() && cursor.position().is_some() {
                let mut focus = Focused::default();
                child.operate(&mut tree.children[0], layout, renderer, &mut focus);
                if focus.0 {
                    // The focused control supplies its own keyboard target.
                    cursor = mouse::Cursor::Unavailable;
                }
            }
            child.update(
                &mut tree.children[0],
                event,
                layout,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
            if let Some(at) = pressed {
                let page = &mut tree.children[0];
                let mut under = super::tab::Under::new(at);
                child.operate(page, layout, renderer, &mut under);
                let pressed = under.controls.last().cloned();
                if pressed.is_some() {
                    let mut others = super::tab::Leave(under.controls);
                    child.operate(page, layout, renderer, &mut others);
                }
                tree.state.downcast_mut::<State>().pressed.0 = pressed;
            }
            if !self.shielded
                && matches!(
                    event,
                    Event::Keyboard(keyboard::Event::KeyReleased { .. })
                        | Event::Mouse(
                            mouse::Event::ButtonPressed(_) | mouse::Event::ButtonReleased(_)
                        )
                        | Event::Touch(cosmic::iced::touch::Event::FingerLifted { .. })
                )
            {
                tree.state.downcast_mut::<State>().field = focused_field(&tree.children[0]);
            }
            return;
        };
        let mut messages = Vec::new();
        let mut child = Shell::new(&mut messages);
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            &mut child,
            viewport,
        );
        let changed = !child.is_empty();
        shell.merge(child, |message| message);
        let state = tree.state.downcast_mut::<State>();
        match event {
            _ if changed && arrow.is_some() => state.key = arrow,
            Event::Keyboard(keyboard::Event::KeyReleased { physical_key, .. })
                if state.key == Some(*physical_key) =>
            {
                state.key = None;
                shell.publish(complete.clone());
            }
            Event::Window(window::Event::Unfocused) if state.key.take().is_some() => {
                shell.publish(complete.clone());
            }
            // Ctrl+wheel is a discrete native slider edit, with no pointer release.
            Event::Mouse(mouse::Event::WheelScrolled { .. }) if changed => {
                state.key = None;
                shell.publish(complete.clone());
            }
            _ => {}
        }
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
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}
