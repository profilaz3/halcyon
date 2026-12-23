//! The close-up and list share applet occurrences and move commands. Only
//! the active settings page supplies this context. Setup pictures stay inert.
use super::*;
use crate::desktop::panels::Regions;
use crate::settings::desktop::DesktopEditor;
use cosmic::iced::mouse::Interaction;
use cosmic::widget;

#[derive(Clone, Copy)]
pub(super) struct Editing<'a> {
    pub editor: &'a DesktopEditor,
    pub regions: &'a Regions,
    pub accent: Color,
}

impl Editing<'_> {
    /// Use the glyphs actually drawn, including partial app lists. The final
    /// overflow glyph represents no particular applet and is never draggable.
    pub fn group<'a>(
        self,
        glyphs: Vec<Element<'a, Message>>,
        mut visible: usize,
        region: Region,
        look: &Look,
    ) -> Vec<Element<'a, Message>> {
        let mut glyphs = glyphs.into_iter();
        let mut runs = Vec::new();
        for (index, id) in self.regions.list(region).iter().enumerate() {
            if visible == 0 {
                break;
            }
            let count = self.editor.catalog.preview_slots(id).min(visible);
            let content = along_bar(glyphs.by_ref().take(count).collect(), look);
            let slot = Slot { region, index };
            let dragging = self.editor.drag.active();
            let source = self.editor.drag.source == Some(slot);
            let target = self.editor.drag.target == Some(slot);
            let selected = self.editor.focus == Some(slot) && !dragging;
            let mut cell = container(content).id(widget::Id::new(format!(
                "bar-applet-{}-{index}",
                region.key()
            )));
            if source || target || selected {
                cell = cell.class(outline(self.accent, target && !source));
            }
            let handle = mouse_area(cell)
                .interaction(if dragging {
                    Interaction::Grabbing
                } else {
                    Interaction::Grab
                })
                // The inner mouse area captures release even when it has no
                // handler. The list's drag handles use the same pairing.
                .on_release(edit(Edit::DropAt(slot)))
                .on_press(edit(Edit::DragStart(slot)));
            let zone = Settings::drop_target(handle.into(), slot);
            runs.push(if dragging {
                zone
            } else {
                crate::tip::widget_tip(zone, &self.editor.catalog.label(id))
            });
            visible -= count;
        }
        runs.extend(glyphs);
        runs
    }

    /// Keep the bar still throughout the gesture. The opposite edge offers
    /// an explicit append target even for an empty or folded group.
    pub fn controls<'a>(
        self,
        look: &Look,
        free: Rectangle,
        hint: Option<&'static str>,
    ) -> Element<'a, Message> {
        if self.editor.drag.active() {
            return self.targets(look, free);
        }
        let focus = self.editor.focus.and_then(|slot| {
            self.regions
                .list(slot.region)
                .get(slot.index)
                .map(|id| (slot, id))
        });
        let Some((slot, id)) = focus else {
            let empty = Region::ALL.iter().all(|r| self.regions.list(*r).is_empty());
            return note(
                hint.unwrap_or(if empty {
                    "Add an applet below"
                } else {
                    "Select or drag an applet"
                }),
                look,
                free,
            );
        };
        let (previous, next) = if look.horizontal() {
            (
                ("go-previous-symbolic", "Move left"),
                ("go-next-symbolic", "Move right"),
            )
        } else {
            (
                ("go-up-symbolic", "Move up"),
                ("go-down-symbolic", "Move down"),
            )
        };
        let action = |(icon, title), name: &'static str, command: Option<Edit>| {
            crate::tip::tip(
                button::icon(icon::from_name(icon))
                    .id(name.into())
                    .name(title)
                    .padding(6)
                    .on_press_maybe(command.map(edit)),
                title,
            )
        };
        let width = (free.width - 24.).clamp(132., 308.);
        let name = self.editor.catalog.label(id);
        let content = row::with_children(vec![
            container(line(name, 13., FG))
                .width(Length::Fill)
                .clip(true)
                .into(),
            action(
                previous,
                "bar-shift-before",
                (slot.region != Region::Start || slot.index > 0).then_some(Edit::Step(slot, -1)),
            ),
            action(
                next,
                "bar-shift-after",
                (slot.region != Region::End || slot.index + 1 < self.regions.end.len())
                    .then_some(Edit::Step(slot, 1)),
            ),
            action(
                ("window-close-symbolic", "Deselect"),
                "bar-clear-focus",
                Some(Edit::SelectApplet(None)),
            ),
        ])
        .align_y(Alignment::Center)
        .spacing(3);
        let toolbar = container(content)
            .width(width)
            .padding([3, 5, 3, 12])
            .class(panel(false, self.accent));
        pin(toolbar)
            .position(opposite(look.anchor, free, width, 44.))
            .into()
    }

    fn targets<'a>(self, look: &Look, free: Rectangle) -> Element<'a, Message> {
        let order = self.editor.screen_order(self.editor.selected);
        let horizontal = look.horizontal();
        let width = if horizontal {
            (free.width - 18.).min(390.)
        } else {
            122.
        };
        let height = if horizontal {
            38.
        } else {
            (free.height - 12.).min(148.)
        };
        let groups = order.regions().map(|region| {
            let slot = Slot {
                region,
                index: self.regions.list(region).len(),
            };
            let target = self.editor.drag.target;
            let here = target.is_some_and(|s| s.region == region);
            let text = if here && target == Some(slot) {
                format!("→ {}", order.name(region))
            } else {
                order.name(region).to_owned()
            };
            let zone = container(line(text, 13., FG))
                .id(widget::Id::new(format!("bar-drop-{}", region.key())))
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .class(panel(here, self.accent));
            Settings::drop_target(zone.into(), slot)
        });
        let controls: Element<'a, Message> = if horizontal {
            row::with_children(Vec::from(groups)).spacing(5).into()
        } else {
            column::with_children(Vec::from(groups)).spacing(4).into()
        };
        let point = if horizontal {
            Point::new(
                free.center_x() - width / 2.,
                opposite(look.anchor, free, width, height).y,
            )
        } else {
            Point::new(
                opposite(look.anchor, free, width, height).x,
                free.center_y() - height / 2.,
            )
        };
        pin(container(controls).width(width).height(height))
            .position(point)
            .into()
    }
}

/// Where something this size goes in the wallpaper no bar covers, on the far
/// side from `edge`.
pub(super) fn opposite(edge: Anchor, free: Rectangle, width: f32, height: f32) -> Point {
    let gap = ((free.height - height) / 2.).clamp(0., 7.);
    let near = Point::new(free.x + 9., free.y + gap);
    match edge {
        Anchor::Top => Point::new(near.x, free.y + free.height - height - gap),
        Anchor::Bottom | Anchor::Left => {
            Point::new(free.x + free.width - width - 9., near.y)
        }
        Anchor::Right => near,
    }
}

fn outline<'a>(accent: Color, target: bool) -> cosmic::theme::Container<'a> {
    cosmic::theme::Container::custom(move |_| cosmic::iced::widget::container::Style {
        background: Some(Background::Color(Color {
            a: if target { 0.36 } else { 0.14 },
            ..accent
        })),
        border: Border {
            width: if target { 3. } else { 1.5 },
            color: accent,
            radius: 5.into(),
        },
        ..Default::default()
    })
}

fn panel<'a>(active: bool, accent: Color) -> cosmic::theme::Container<'a> {
    cosmic::theme::Container::custom(move |_| cosmic::iced::widget::container::Style {
        background: Some(Background::Color(Color { a: 0.96, ..SURFACE })),
        border: Border {
            width: if active { 2. } else { 1. },
            color: if active { accent } else { LINE },
            radius: 12.into(),
        },
        ..Default::default()
    })
}
