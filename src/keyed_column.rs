//! The pinned iced keyed column drops the accessibility tree. Use the
//! normal column for every operation and keep each row's state by identity
//! when the list changes. A recycled audio stream index is a new row.
use cosmic::iced::advanced::widget::{Operation, Tree, tree};
use cosmic::iced::advanced::{Clipboard, Layout, Shell, Widget, layout, overlay, renderer};
use cosmic::iced::{Event, Length, Rectangle, Size, Vector, mouse, widget::Column};
use cosmic::{Element, Renderer, Theme};
use std::collections::HashMap;
use std::hash::Hash;

pub(crate) fn keyed_column<'a, K: Clone + Eq + Hash + 'static, M: 'a>(
    rows: impl IntoIterator<Item = (K, Element<'a, M>)>,
    gap: f32,
) -> Element<'a, M> {
    let (keys, children): (Vec<_>, Vec<_>) = rows.into_iter().unzip();
    let column = Column::with_children(children)
        .width(Length::Fill)
        .spacing(gap);
    Element::new(Keyed { keys, column })
}

struct Keys<K>(Vec<K>);
struct Keyed<'a, K, M> {
    keys: Vec<K>,
    column: Column<'a, M, Theme, Renderer>,
}
impl<K: Clone + Eq + Hash + 'static, M> Widget<M, Theme, Renderer> for Keyed<'_, K, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Keys<K>>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(Keys(self.keys.clone()))
    }
    fn children(&self) -> Vec<Tree> {
        self.column.children()
    }
    fn diff(&mut self, tree: &mut Tree) {
        let keys = &mut tree.state.downcast_mut::<Keys<K>>().0;
        if *keys != self.keys {
            let mut previous: HashMap<_, _> = keys.drain(..).zip(tree.children.drain(..)).collect();
            tree.children = self.column.children();
            for (key, row) in self.keys.iter().zip(&mut tree.children) {
                if let Some(saved) = previous.remove(key) {
                    *row = saved;
                }
            }
            keys.clone_from(&self.keys);
        }
        self.column.diff(tree);
    }
    fn size(&self) -> Size<Length> {
        self.column.size()
    }
    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.column.layout(tree, renderer, limits)
    }
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.column.operate(tree, layout, renderer, operation);
    }
    fn a11y_nodes(
        &self,
        layout: Layout<'_>,
        tree: &Tree,
        cursor: mouse::Cursor,
    ) -> iced_accessibility::A11yTree {
        self.column.a11y_nodes(layout, tree, cursor)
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
        self.column.update(
            tree, event, layout, cursor, renderer, clipboard, shell, viewport,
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
        self.column
            .draw(tree, renderer, theme, style, layout, cursor, viewport);
    }
    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.column
            .mouse_interaction(tree, layout, cursor, viewport, renderer)
    }
    fn drag_destinations(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        rectangles: &mut cosmic::iced::advanced::clipboard::DndDestinationRectangles,
    ) {
        self.column
            .drag_destinations(tree, layout, renderer, rectangles);
    }
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, Theme, Renderer>> {
        self.column
            .overlay(tree, layout, renderer, viewport, translation)
    }
}
