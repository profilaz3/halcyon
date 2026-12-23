//! Open with nothing in front, the island offers one row of equal tiles.
//! They reach from edge to edge and are all named, so no choice floats,
//! hides behind a glyph or changes shape when another one appears.
use super::*;

/// Tall enough for a glyph above its name.
pub(super) const HEIGHT: f32 = 68.;
const GAP: f32 = 8.;
const GLYPH: u16 = 20;
/// What the longest name, Do Not Disturb, needs. In a crowded row its tile
/// takes this much and the others share the rest.
const LONGEST: f32 = 96.;
/// The least the other names need. On a very narrow display every tile
/// shows its glyph alone, with the name in its tooltip.
const NAMED: f32 = 58.;

struct Tile {
    id: &'static str,
    icon: &'static str,
    name: &'static str,
    /// What pressing it does, for assistive technology.
    does: &'static str,
    accent: Color,
    count: usize,
    on: bool,
    press: Message,
}

impl Applet {
    /// The open card is the row of tiles, not an activity, a list or a
    /// message about one.
    pub(super) fn quick_actions_shown(&self) -> bool {
        self.live()
            && self.kind == Kind::Idle
            && !self.chooser
            && !self.listing()
            && !self.live_panel()
            && !self.shelf_shown()
            && self.cleared.is_none()
    }
    fn tiles(&self, palette: Palette) -> Vec<Tile> {
        let mut tiles = vec![Tile {
            id: "activity-timer",
            icon: "alarm-symbolic",
            name: "Timer",
            does: "Start a timer",
            accent: palette.accent(Kind::Timer),
            count: 0,
            on: false,
            press: Message::Live(live::Msg::TimerPicker),
        }];
        if self.shelf_enabled() {
            tiles.push(Tile {
                id: "activity-shelf",
                icon: shelf::ICON,
                name: "Shelf",
                does: "Drag files or folders onto the island to keep them here",
                accent: self.shelf_accent(palette),
                count: self.shelf.items.len(),
                on: false,
                press: Message::Shelf(shelf::Msg::Show),
            });
        }
        if self.notes_shown() && self.has_recent() {
            tiles.push(Tile {
                id: "activity-recent-show",
                icon: "document-open-recent-symbolic",
                name: "Recent",
                does: "Recent notifications",
                accent: palette.accent(Kind::Notification(0)),
                count: self.recent.len(),
                on: false,
                press: Message::ShowRecent,
            });
        }
        if !self.snapshot.devices.is_empty() {
            tiles.push(Tile {
                id: "activity-devices",
                icon: "bluetooth-symbolic",
                name: "Devices",
                does: "Connected devices",
                accent: palette.accent(Kind::Devices),
                count: 0,
                on: false,
                press: Message::Devices(devices::Msg::Open),
            });
        }
        let dnd = self.snapshot.dnd;
        tiles.push(Tile {
            id: "activity-dnd",
            icon: MOON,
            name: "Do Not Disturb",
            does: if dnd { "Turn off Do Not Disturb" } else { "Turn on Do Not Disturb" },
            accent: palette.accent(Kind::Focus),
            count: 0,
            on: dnd,
            press: Message::Dnd(!dnd),
        });
        tiles
    }
    /// `room` is the width between the card's margins.
    pub(super) fn quick_actions<'a>(
        &self,
        palette: Palette,
        reveal: f32,
        room: f32,
    ) -> Element<'a, Message> {
        let tiles = self.tiles(palette);
        let others = (tiles.len() - 1) as f32;
        let free = room - GAP * others;
        let longest = (free / (others + 1.)).max(LONGEST);
        let named = (free - longest) / others >= NAMED;
        let mut row = widget::row([]).spacing(GAP).width(Length::Fill);
        for tile in tiles {
            let width = if named && tile.id == "activity-dnd" {
                Length::Fixed(longest)
            } else {
                Length::Fill
            };
            row = row.push(self.tile(palette, reveal, tile, named, width));
        }
        row.into()
    }
    fn tile<'a>(
        &self,
        palette: Palette,
        reveal: f32,
        tile: Tile,
        named: bool,
        width: Length,
    ) -> Element<'a, Message> {
        let (glyph, ink) = if tile.on {
            let ink = palette.on_accent(tile.accent);
            (ink, ink)
        } else {
            (tile.accent, palette.ink)
        };
        let count = (tile.count > 0)
            .then(|| self.text(tile.count.to_string(), 13., alpha(glyph, reveal)));
        let content = widget::column([widget::row([shelf::tinted(
            tile.icon,
            GLYPH,
            alpha(glyph, reveal),
        )])
        .push_maybe(count)
        .spacing(5)
        .height(GLYPH)
        .align_y(cosmic::iced::Alignment::Center)
        .into()])
        .push_maybe(named.then(|| self.text(tile.name, 12., alpha(ink, reveal))))
        .spacing(7)
        .align_x(cosmic::iced::Alignment::Center);
        let button = widget::button::custom(
            widget::container(content)
                .center_x(Length::Fill)
                .center_y(Length::Fill),
        )
        .id(tile.id.into())
        .name(tile.name)
        .description(tile.does)
        .padding(0)
        .width(width)
        .height(HEIGHT)
        .class(capsule_button(palette, tile.accent, reveal, Role::Tile(tile.on)))
        .on_press(tile.press);
        // A tooltip covers the title line, so it only says what the tile
        // does not: its name when there is no room, and how to fill the shelf.
        let tip = if !named {
            tile.name
        } else if tile.id == "activity-shelf" {
            tile.does
        } else {
            return button.into();
        };
        self.tip(palette, button, tip, widget::tooltip::Position::Top)
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::native_test::Native;
    use cosmic::iced::{Rectangle, Size};

    /// Every tile there can be.
    pub(in crate::activity_island) fn full(app: &mut Applet) {
        app.kind = Kind::Idle;
        app.observed = true;
        app.snapshot.preferences.notifications = true;
        app.snapshot.devices = vec![crate::devices::Device {
            id: "bt:1".into(),
            name: "Buds".into(),
            ..Default::default()
        }];
        for id in 1..=20 {
            app.remember(super::super::tests::note(id, "Mail", "", "New mail", ""), false);
        }
    }

    #[test]
    fn tiles_fill_the_card_and_show_whole_names_on_every_display() {
        for attached in [false, true] {
            for (width, named) in [(360, false), (1097, true), (1280, true), (2560, true)] {
                for crowded in [false, true] {
                    let mut a = super::super::tests::app();
                    a.supported = true;
                    a.panel_frame.attached = attached;
                    a.display = Some((width, 900));
                    a.kind = Kind::Idle;
                    if crowded {
                        full(&mut a);
                    }
                    let _ = a.update(Message::Hold);
                    a.motion.retarget(1., false, Instant::now());
                    let mut ui = Native::new(Size::new(a.popup_width(), a.popup_height()));
                    let place = format!("{width} attached={attached} crowded={crowded}");
                    let tiles = a.tiles(a.palette());
                    let bounds: Vec<Rectangle> =
                        tiles.iter().map(|t| ui.bounds(a.capsule(true), t.id)).collect();
                    assert_eq!(tiles.len(), if crowded { 5 } else { 3 }, "{place}");
                    // One row between equal margins, with equal gaps.
                    let first = bounds[0];
                    let last = bounds[bounds.len() - 1];
                    let left = first.x - (a.popup_width() - a.card_width()) / 2.;
                    let right = (a.popup_width() + a.card_width()) / 2. - last.x - last.width;
                    assert!((left - right).abs() < 0.6 && left >= 12., "{place} {left} {right}");
                    for pair in bounds.windows(2) {
                        assert!((pair[1].x - pair[0].x - pair[0].width - GAP).abs() < 0.6);
                        assert_eq!((pair[0].y, pair[0].height), (pair[1].y, HEIGHT));
                    }
                    let bottom = a.outline_bottom() - a.popup_extra;
                    assert!(last.y + last.height + 12. <= bottom + 0.6, "{place} {bottom}");
                    // A name is whole or not there at all.
                    for (tile, tile_bounds) in tiles.iter().zip(&bounds) {
                        let texts = ui.text_all(a.capsule(true), tile.name);
                        if crowded && !named {
                            assert!(texts.is_empty(), "{place} {}", tile.name);
                            continue;
                        }
                        let full = Native::new(Size::new(400., 40.))
                            .text_bounds(a.text(tile.name, 12., Color::WHITE), tile.name)
                            .width;
                        let [text] = texts[..] else { panic!("{place} {}: {texts:?}", tile.name) };
                        assert!(
                            text.width + 0.6 >= full && text.width <= tile_bounds.width,
                            "{place} {}: {text:?} of {full} in {tile_bounds:?}",
                            tile.name
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn settings_stays_on_the_title_line_and_do_not_disturb_reads_when_on() {
        let mut a = super::super::tests::app();
        a.kind = Kind::Idle;
        let _ = a.update(Message::Hold);
        a.motion.retarget(1., false, Instant::now());
        let mut ui = Native::new(Size::new(a.popup_width(), a.popup_height()));
        let settings = ui.bounds(a.capsule(true), "activity-preferences");
        let list = ui.bounds(a.capsule(true), "activity-home");
        let title = ui.bounds(a.capsule(true), "activity-title");
        assert!(settings.y == list.y && settings.x + settings.width <= list.x);
        assert!(title.x + title.width <= settings.x);
        // Another card keeps its title line as it was.
        a.kind = Kind::Focus;
        assert!(ui.try_bounds(a.capsule(true), "activity-preferences").is_none());
        for style in [preferences::IslandStyle::Theme, preferences::IslandStyle::Dark] {
            a.snapshot.preferences.style = style;
            a.snapshot.dnd = true;
            let palette = a.palette();
            let tile = a.tiles(palette).pop().unwrap();
            assert!(tile.on && matches!(tile.press, Message::Dnd(false)));
            let ink = palette.on_accent(tile.accent);
            assert!(palette::contrast(ink, tile.accent) >= 4.5);
        }
    }

    /// Tiles and title line buttons come and go while the island is open.
    /// The toolkit keeps their state by place and name, so go from every
    /// state to every other with one widget tree and press what is there.
    #[test]
    fn tiles_come_and_go_in_an_open_island() {
        use cosmic::iced::{Event, mouse};
        type Setup = fn(&mut Applet);
        let states: [(&str, Setup); 6] = [
            ("activity-dnd", |a| a.kind = Kind::Idle),
            ("activity-devices", full),
            ("activity-shelf", |a| {
                full(a);
                a.snapshot.devices.clear();
                a.snapshot.dnd = true;
            }),
            ("activity-focus-action", |a| a.kind = Kind::Focus),
            ("activity-choice-timer", |a| {
                a.kind = Kind::Idle;
                a.chooser = true;
            }),
            ("activity-note-clear", |a| {
                full(a);
                a.notes = vec![
                    super::super::tests::note(1, "Mail", "", "One", ""),
                    super::super::tests::note(2, "Chat", "", "Two", ""),
                ];
                a.kind = Kind::Notification(1);
                a.list = true;
            }),
        ];
        let open = |setup: Setup| {
            let mut a = super::super::tests::app();
            a.observed = true;
            a.popup = Some(window::Id::unique());
            a.held = true;
            a.motion.retarget(1., false, Instant::now());
            setup(&mut a);
            a.open_slot = Some(a.slot_width());
            a.popup_extra = a.content_extra().min(a.extra_room());
            a
        };
        for (_, from) in states {
            for (id, to) in states {
                let (from, to) = (open(from), open(to));
                let mut ui = Native::new(Size::new(to.popup_width(), to.popup_height()));
                let home = ui.bounds(from.capsule(true), "activity-home").center();
                let moved = Event::Mouse(mouse::Event::CursorMoved { position: home });
                let _ = ui.event(from.capsule(true), moved, home);
                let _ = ui.render(to.capsule(true), &cosmic::Theme::dark());
                let messages = super::super::tests::click(&mut ui, &to, id);
                assert!(!messages.is_empty(), "{id} answers");
                assert!(ui.duplicate_ids(to.capsule(true)).is_empty(), "{id}");
            }
        }
    }
}
