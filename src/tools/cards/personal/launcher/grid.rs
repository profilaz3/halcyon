//! An insertion grid. The grab belongs to the native tree, so it survives
//! provider refreshes and disappears when the visible destinations change.
use super::{Action, Card, Palette, Shortcut};
use crate::transition::easing::Segment;
use cosmic::iced::advanced::widget::{Operation, Tree, tree};
use cosmic::iced::advanced::{
    Clipboard, Layout, Renderer as _, Shell, Widget, layout, overlay, renderer,
};
use cosmic::iced::{
    Border, Color, Event, Length, Point, Rectangle, Size, Vector, keyboard, mouse, touch, window,
};
use cosmic::{Element, Renderer, Theme};
use iced_accessibility::A11yTree;
use std::time::{Duration, Instant};

pub(super) fn shortcuts(
    items: &[Shortcut],
    cells: Vec<Card>,
    columns: usize,
    [width, height]: [f32; 2],
    palette: Palette,
    animate: bool,
) -> Card {
    Element::new(Grid {
        items: items.to_vec(),
        cells,
        columns,
        cell: Size::new(width, height),
        palette,
        animate,
    })
}

struct Grid {
    items: Vec<Shortcut>,
    cells: Vec<Card>,
    columns: usize,
    cell: Size,
    palette: Palette,
    animate: bool,
}

struct State {
    keys: Vec<Shortcut>,
    grab: Option<Grab>,
    shifts: Vec<Option<Segment>>,
}

// Each neighbour only ever moves one slot towards the vacated space.
// When the pointer reverses, resume from the current position.
fn retarget(shifts: &mut [Option<Segment>], source: usize, target: usize, now: Instant) {
    const SLIDE: Duration = Duration::from_millis(128);
    for (i, shift) in shifts.iter_mut().enumerate() {
        let displaced = i != source && (source.min(target)..=source.max(target)).contains(&i);
        if shift.is_some_and(|s| s.to == 1.) != displaced {
            let from = shift.map_or(0., |s| s.at(now));
            *shift = Some(Segment::reveal(from, displaced, now, SLIDE));
        }
    }
}

#[derive(Clone, Copy)]
struct Grab {
    finger: Option<touch::Finger>,
    origin: Point,
    pointer: Point,
    source: usize,
    dragging: bool,
}

fn slot(layout: Layout<'_>, pointer: Point) -> Option<usize> {
    layout
        .children()
        .position(|cell| cell.bounds().contains(pointer))
}

impl Widget<Action, Theme, Renderer> for Grid {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(State {
            keys: self.items.clone(),
            grab: None,
            shifts: Vec::new(),
        })
    }
    fn children(&self) -> Vec<Tree> {
        self.cells.iter().map(Tree::new).collect()
    }
    fn diff(&mut self, tree: &mut Tree) {
        let state = tree.state.downcast_mut::<State>();
        if !self.animate {
            state.shifts.clear();
        }
        if state.keys != self.items {
            state.grab = None;
            state.shifts.clear();
            let mut previous: Vec<_> = state.keys.drain(..).zip(tree.children.drain(..)).collect();
            // Keep keyboard focus with the shortcut that moved.
            tree.children = self
                .items
                .iter()
                .zip(&self.cells)
                .map(|(key, cell)| {
                    previous
                        .iter()
                        .position(|(old, _)| old == key)
                        .map_or_else(|| Tree::new(cell), |i| previous.swap_remove(i).1)
                })
                .collect();
            state.keys.clone_from(&self.items);
        }
        tree.diff_children(&mut self.cells);
    }
    fn size(&self) -> Size<Length> {
        Size::new(
            Length::Fixed(self.cell.width * self.columns as f32),
            Length::Fixed(self.cell.height * self.cells.len().div_ceil(self.columns) as f32),
        )
    }
    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let request = self.size();
        let size = limits.resolve(request.width, request.height, Size::ZERO);
        let limits = layout::Limits::new(self.cell, self.cell);
        let nodes = self
            .cells
            .iter_mut()
            .zip(&mut tree.children)
            .enumerate()
            .map(|(i, (cell, child))| {
                let offset = Point::new(
                    (i % self.columns) as f32 * self.cell.width,
                    (i / self.columns) as f32 * self.cell.height,
                );
                cell.as_widget_mut()
                    .layout(child, renderer, &limits)
                    .move_to(offset)
            })
            .collect();
        layout::Node::with_children(size, nodes)
    }
    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.container(None, layout.bounds());
        operation.traverse(&mut |op| {
            for ((cell, child), bounds) in self
                .cells
                .iter_mut()
                .zip(&mut tree.children)
                .zip(layout.children())
            {
                cell.as_widget_mut().operate(child, bounds, renderer, op);
            }
        });
    }
    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Action>,
        viewport: &Rectangle,
    ) {
        use keyboard::{Key, key::Named};
        let state = tree.state.downcast_mut::<State>();
        if let Event::Window(window::Event::RedrawRequested(now)) = event
            && state.grab.is_some()
            && state.shifts.iter().flatten().any(|s| s.active(*now))
        {
            shell.request_redraw();
        }
        if matches!(
            event,
            Event::Window(window::Event::Unfocused)
                | Event::Mouse(mouse::Event::CursorLeft)
                | Event::Keyboard(keyboard::Event::KeyPressed {
                    key: Key::Named(Named::Escape),
                    ..
                })
                | Event::Touch(touch::Event::FingerLost { .. })
        ) && state.grab.take().is_some()
        {
            shell.request_redraw();
            return;
        }
        if let Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Named(key),
            modifiers,
            ..
        }) = event
            && modifiers.alt()
            && state.grab.is_none()
        {
            let distance = match key {
                Named::ArrowLeft => -1,
                Named::ArrowRight => 1,
                Named::ArrowUp => -(self.columns as isize),
                Named::ArrowDown => self.columns as isize,
                _ => 0,
            };
            if distance != 0 {
                for (i, ((cell, child), bounds)) in self
                    .cells
                    .iter_mut()
                    .zip(&mut tree.children)
                    .zip(layout.children())
                    .enumerate()
                {
                    if crate::tools::cards::reveal::focused(cell, child, bounds, renderer) {
                        if let Some(j) = i
                            .checked_add_signed(distance)
                            .filter(|j| *j < self.items.len())
                        {
                            shell.publish(Action::MoveShortcut(
                                self.items[i].clone(),
                                self.items[j].clone(),
                            ));
                        }
                        shell.capture_event();
                        return;
                    }
                }
            }
        }
        // Own the complete press/release pair. Never send a dragged release
        // to an app button, even when the pointer returns to its first cell.
        let press = match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                cursor.position().map(|p| (None, p))
            }
            Event::Touch(touch::Event::FingerPressed { id, position }) => {
                Some((Some(*id), *position))
            }
            _ => None,
        };
        if let Some((finger, origin)) = press
            && viewport.contains(origin)
            && let Some(source) = slot(layout, origin)
        {
            if state.grab.is_some() {
                shell.capture_event();
                return;
            }
            state.shifts.clear();
            if self.animate {
                state.shifts.resize(self.items.len(), None);
            }
            state.grab = Some(Grab {
                finger,
                origin,
                pointer: origin,
                source,
                dragging: false,
            });
            shell.capture_event();
            shell.request_redraw();
            return;
        }
        if let Some(grab) = &mut state.grab {
            let input = match event {
                Event::Mouse(mouse::Event::CursorMoved { position }) if grab.finger.is_none() => {
                    Some((Some(*position), false))
                }
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
                    if grab.finger.is_none() =>
                {
                    Some((cursor.position(), true))
                }
                Event::Touch(touch::Event::FingerMoved { id, position })
                    if grab.finger == Some(*id) =>
                {
                    Some((Some(*position), false))
                }
                Event::Touch(touch::Event::FingerLifted { id, position })
                    if grab.finger == Some(*id) =>
                {
                    Some((Some(*position), true))
                }
                _ => None,
            };
            if let Some((position, release)) = input {
                if let Some(p) = position {
                    grab.dragging |= p.distance(grab.origin) >= 5.;
                    grab.pointer = p;
                    if !release && grab.dragging && self.animate {
                        let target = slot(layout, p).unwrap_or(grab.source);
                        retarget(&mut state.shifts, grab.source, target, Instant::now());
                    }
                }
                if release {
                    let from = grab.source;
                    if let Some(to) = position
                        .filter(|p| viewport.contains(*p))
                        .and_then(|p| slot(layout, p))
                    {
                        if grab.dragging && from != to {
                            shell.publish(Action::MoveShortcut(
                                self.items[from].clone(),
                                self.items[to].clone(),
                            ));
                        } else if !grab.dragging && from == to {
                            shell.publish(Action::Launch(self.items[from].clone()));
                        }
                    }
                    state.grab = None;
                }
                shell.request_redraw();
                shell.capture_event();
                return;
            }
        }
        for ((cell, child), bounds) in self
            .cells
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            cell.as_widget_mut().update(
                child, event, bounds, cursor, renderer, clipboard, shell, viewport,
            );
            if shell.is_event_captured() {
                break;
            }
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
        let state = tree.state.downcast_ref::<State>();
        let drag = state.grab.filter(|grab| grab.dragging);
        let draw = |renderer: &mut Renderer, i: usize, cursor| {
            self.cells[i].as_widget().draw(
                &tree.children[i],
                renderer,
                theme,
                style,
                layout.child(i),
                cursor,
                viewport,
            );
        };
        let Some(grab) = drag else {
            for i in 0..self.cells.len() {
                draw(renderer, i, cursor);
            }
            return;
        };
        let src = grab.source;
        let to = slot(layout, grab.pointer).unwrap_or(src);
        let now = Instant::now();
        for i in 0..self.cells.len() {
            if i == src {
                continue;
            }
            let progress = if self.animate {
                state
                    .shifts
                    .get(i)
                    .copied()
                    .flatten()
                    .map_or(0., |s| s.at(now))
            } else if (src.min(to)..=src.max(to)).contains(&i) {
                1.
            } else {
                0.
            };
            let destination = if i > src { i - 1 } else { i + 1 };
            // Translate each cell's own layout. The destination's label
            // may have a different width, icon or tooltip wrapper.
            let shift = layout.child(destination).position() - layout.child(i).position();
            renderer.with_translation(shift * progress, |renderer| {
                draw(renderer, i, mouse::Cursor::Unavailable)
            });
        }
        let highlight = |renderer: &mut Renderer, index: usize, color: Color| {
            renderer.fill_quad(
                renderer::Quad {
                    bounds: layout.child(index).bounds(),
                    border: Border {
                        radius: 14.into(),
                        ..Border::default()
                    },
                    ..renderer::Quad::default()
                },
                color,
            );
        };
        highlight(
            renderer,
            to,
            Color {
                a: 0.18,
                ..self.palette.accent
            },
        );
        let bounds = layout.bounds();
        let origin = layout.child(src).bounds();
        let delta = grab.pointer - grab.origin;
        let delta = Vector::new(
            delta.x.clamp(
                bounds.x - origin.x,
                (bounds.x + bounds.width - origin.x - origin.width).max(0.),
            ),
            delta.y.clamp(
                bounds.y - origin.y,
                (bounds.y + bounds.height - origin.y - origin.height).max(0.),
            ),
        );
        renderer.with_translation(delta, |renderer| {
            highlight(
                renderer,
                src,
                Color {
                    a: 0.9,
                    ..self.palette.background
                },
            );
            draw(renderer, src, mouse::Cursor::Unavailable);
        });
    }
    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        if tree.state.downcast_ref::<State>().grab.is_some() {
            mouse::Interaction::Grabbing
        } else if cursor.position().and_then(|p| slot(layout, p)).is_some() {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Action, Theme, Renderer>> {
        if tree.state.downcast_ref::<State>().grab.is_some() {
            return None;
        }
        overlay::from_children(
            &mut self.cells,
            tree,
            layout,
            renderer,
            viewport,
            translation,
        )
    }
    fn a11y_nodes(&self, layout: Layout<'_>, tree: &Tree, cursor: mouse::Cursor) -> A11yTree {
        A11yTree::join(
            self.cells
                .iter()
                .zip(&tree.children)
                .zip(layout.children())
                .map(|((cell, child), bounds)| cell.as_widget().a11y_nodes(bounds, child, cursor)),
        )
    }
}

#[test]
fn quick_launch_reverses_without_jumping_and_settles_without_idle_frames() {
    let start = Instant::now();
    let mut shifts = [None; 4];
    retarget(&mut shifts, 0, 2, start);
    assert!(shifts[0].is_none() && shifts[3].is_none());
    let midway = start + Duration::from_millis(42);
    let at = shifts[2].unwrap().at(midway);
    assert!(at > 0. && at < 1.);
    retarget(&mut shifts, 0, 1, midway);
    assert_eq!(shifts[2].unwrap().at(midway), at);
    let end = start + Duration::from_millis(200);
    assert_eq!(shifts[2].unwrap().at(end), 0.);
    assert_eq!(shifts[1].unwrap().at(end), 1.);
    assert!(shifts.iter().flatten().all(|s| !s.active(end)));
}
