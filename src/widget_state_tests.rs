//! A named control must keep its own state when its neighbors change.
//! The pinned iced left the state behind at the old position, so a control
//! that moved was laid out with a neighbor's state, or with none, and
//! panicked. See ADR 0042.
use crate::native_test::Native;
use cosmic::iced::advanced::widget::operation::focusable;
use cosmic::iced::{Length, Rectangle, Size};
use cosmic::widget::{self, Id, button};
use cosmic::{Apply, Element};

/// Controls differ in how many children they have, like real rows do: one
/// that inherits a neighbor's state has the wrong number of children.
fn control(name: &'static str, parts: usize) -> Element<'static, ()> {
    let content = (0..parts).fold(widget::Row::new(), |row, part| {
        row.push(widget::text(format!("{name} {part}")))
    });
    button::custom(content)
        .id(Id::new(name))
        .on_press(())
        .into()
}

fn row(controls: &[(&'static str, usize)]) -> Element<'static, ()> {
    controls
        .iter()
        .fold(widget::Row::new().spacing(8), |row, (name, parts)| {
            row.push(control(name, *parts))
        })
        .into()
}

fn column(controls: &[(&'static str, usize)]) -> Element<'static, ()> {
    controls
        .iter()
        .fold(widget::Column::new().spacing(8), |column, (name, parts)| {
            column.push(control(name, *parts))
        })
        .into()
}

type View = fn(&[(&'static str, usize)]) -> Element<'static, ()>;

/// Focuses `name` in `before`, shows `after`, and returns where the focus is
/// and where `name` is.
fn follow(
    view: View,
    before: &[(&'static str, usize)],
    after: &[(&'static str, usize)],
    name: &'static str,
) -> (Option<Rectangle>, Option<Rectangle>) {
    let mut native = Native::new(Size::new(900.0, 400.0));
    native.operate(view(before), Box::new(focusable::focus(Id::new(name))));
    assert_eq!(
        native.focused(view(before)),
        native.try_bounds(view(before), name)
    );
    let _ = native.render(view(after), &cosmic::Theme::dark());
    (
        native.focused(view(after)),
        native.try_bounds(view(after), name),
    )
}

#[test]
fn a_named_control_keeps_its_state_when_its_neighbors_change() {
    let (a, b, c, d) = (("a", 1), ("b", 3), ("c", 2), ("d", 4));
    for view in [row as View, column as View] {
        for (before, after, name) in [
            // Added in front, in between and behind.
            (vec![b], vec![a, b], "b"),
            (vec![a, c], vec![a, b, c], "c"),
            (vec![a, b], vec![a, b, c], "b"),
            // Taken away in front, in between and behind.
            (vec![a, b, c], vec![b, c], "c"),
            (vec![a, b, c], vec![a, c], "c"),
            (vec![a, b, c], vec![a, b], "a"),
            // Moved, and replaced.
            (vec![a, b, c], vec![c, a, b], "a"),
            (vec![a, b, c], vec![c, b, a], "c"),
            (vec![a, b], vec![d, b], "b"),
            (vec![a, b], vec![b, d], "b"),
        ] {
            let (focused, bounds) = follow(view, &before, &after, name);
            assert!(bounds.is_some(), "{before:?} -> {after:?}: {name} is shown");
            assert_eq!(
                focused, bounds,
                "{before:?} -> {after:?}: {name} keeps focus"
            );
        }
    }
}

#[test]
fn focus_ends_with_the_control_that_had_it() {
    let (a, b, c) = (("a", 1), ("b", 3), ("c", 2));
    for (before, after, name) in [
        (vec![a, b], vec![a], "b"),
        (vec![a, b], vec![b], "a"),
        (vec![a, b], vec![a, c], "b"),
    ] {
        let (focused, bounds) = follow(row, &before, &after, name);
        assert_eq!((focused, bounds), (None, None), "{before:?} -> {after:?}");
    }
}

/// The same with unnamed widgets around the controls: a label, and a spacer
/// that a row drops while it has no size.
#[test]
fn unnamed_neighbors_may_come_and_go_around_a_named_control() {
    fn view(gap: f32, label: bool) -> Element<'static, ()> {
        widget::Row::new()
            .push(widget::space::horizontal().width(Length::Fixed(gap)))
            .push(control("first", 1))
            .push_maybe(label.then(|| widget::text("Label").apply(widget::container)))
            .push(control("second", 3))
            .push(widget::space::horizontal().width(Length::Fixed(gap)))
            .push(control("third", 2))
            .into()
    }
    let mut native = Native::new(Size::new(900.0, 400.0));
    native.operate(
        view(0.0, false),
        Box::new(focusable::focus(Id::new("second"))),
    );
    for (gap, label) in [
        (12.0, false),
        (12.0, true),
        (0.0, true),
        (0.0, false),
        (3.0, true),
    ] {
        let _ = native.render(view(gap, label), &cosmic::Theme::dark());
        assert_eq!(
            native.focused(view(gap, label)),
            native.try_bounds(view(gap, label), "second"),
            "gap {gap}, label {label}"
        );
    }
}

/// Every change between two rows of up to three controls, on one window, with
/// the pointer over the row. 128 of these 625 changes used to stop the
/// program with "Downcast on stateless state".
#[test]
fn no_change_of_neighbors_panics() {
    let all = [("a", 1), ("b", 3), ("c", 2), ("d", 4)];
    let mut rows = vec![vec![]];
    for length in 1..=3 {
        for start in 0..4 {
            for step in 1..4 {
                let row: Vec<_> = (0..length).map(|i| all[(start + i * step) % 4]).collect();
                let mut names: Vec<_> = row.iter().map(|c| c.0).collect();
                names.sort_unstable();
                names.dedup();
                if names.len() == length && !rows.contains(&row) {
                    rows.push(row);
                }
            }
        }
    }
    assert_eq!(rows.len(), 25);
    // Only just large enough: this draws 1,875 frames in software.
    let mut native = Native::new(Size::new(320.0, 32.0));
    let mut draw = |controls: &[(&'static str, usize)]| {
        native.render_hover(
            row(controls),
            &cosmic::Theme::dark(),
            cosmic::iced::Point::new(60.0, 12.0),
        )
    };
    for before in &rows {
        for after in &rows {
            let _ = draw(before);
            let _ = draw(after);
            // A second frame uses whatever state the change left behind.
            let _ = draw(after);
        }
    }
}
