//! Fits the actual card renderer into a compact, non-interactive sample.
//! Live Music/Notes/Focus controls never pass through this widget.
use super::*;
mod parts;
use cosmic::iced::advanced::Renderer as _;
use cosmic::iced::advanced::{Layout, Widget, layout, renderer, widget::Tree};
use cosmic::iced::{Rectangle, Size, Transformation, mouse};
pub(super) use parts::builder;

/// Desktop miniatures and the finish editor use the same offline sample cards.
/// Keep examples independent of the running player, messages, folders,
/// dashboard queries and the user's financial watchlist.
pub(super) fn example_tool(
    widget: crate::drawer::Widget,
    config: &Config,
    viewport: [f32; 2],
) -> Option<Element<'static, Message>> {
    use crate::drawer::Widget as Card;
    use crate::tools::cards;
    use std::sync::OnceLock;
    let _card = crate::widget_style::for_card(widget);
    let size = Some(viewport);
    Some(match widget {
        Card::Music => {
            let (feed, player) = cards::recipe::paused_sample();
            cards::music(
                cards::MusicView {
                    feed: Some(feed),
                    player: Some(player),
                    art: Some(cards::recipe::sample_art()),
                    now: std::time::Instant::now(),
                    manually_selected: false,
                    problem: false,
                    last: None,
                },
                config,
                Some(|_| Message::Preview),
                size,
            )
        }
        Card::Folder => {
            let listing = crate::folder::sample();
            let mut preview = config.clone();
            preview.folder.path = Some(listing.source.clone());
            preview.folder.show_hidden = false;
            cards::folder(&listing, &preview, viewport, |_| None, None)
        }
        Card::Devices => cards::devices(&cards::sample_devices(), config, None, size),
        Card::Focus => cards::focus(
            &Default::default(),
            config,
            0,
            "",
            Some(|_| Message::Preview),
            size,
        ),
        Card::Messages => cards::messages(&crate::messages::sample(), config, None, size),
        Card::Notes => {
            static NOTE: OnceLock<crate::tools::notes::Note> = OnceLock::new();
            let note = NOTE.get_or_init(|| {
                let mut note = crate::tools::notes::Note::default();
                note.text = "# Field notes\n[ ] Draft the introduction\n[ ] Pick three photographs\n[ ] Send the first proof".into();
                note
            });
            cards::notes(
                cards::NotesView {
                    note: Ok(note),
                    editing: None,
                    paused: false,
                    problem: None,
                    discarded: false,
                    page: 0,
                },
                config,
                Some(|_| Message::Preview),
                size,
            )
        }
        Card::Tiles => {
            static TILES: OnceLock<(Vec<crate::tiles::Tile>, crate::tiles::State)> =
                OnceLock::new();
            let (tiles, state) = TILES.get_or_init(crate::tiles::sample);
            cards::tiles(state, tiles, config, size, None)
        }
        Card::Markets => {
            static EXAMPLE: OnceLock<crate::markets::State> = OnceLock::new();
            let quotes = EXAMPLE.get_or_init(|| cards::sample_markets_for(&Default::default()));
            // The row count also determines height and spacing. Use the
            // example watchlist for the geometry as well as its contents.
            let mut preview = config.clone();
            preview.markets = crate::markets::Preferences {
                show_chart: config.markets.show_chart,
                show_date: config.markets.show_date,
                show_details: config.markets.show_details,
                show_change: config.markets.show_change,
                chart_range: config.markets.chart_range,
                ..Default::default()
            };
            cards::markets(quotes, &preview, Some(|_| Message::Preview), size)
        }
        Card::Mixer
        | Card::Storage
        | Card::Github
        | Card::Network
        | Card::Clipboard
        | Card::Countdown
        | Card::Habits
        | Card::Briefing
        | Card::QuickLaunch
        | Card::Scratchpad => {
            cards::personal::sample(widget, config, viewport).map(|_| Message::Preview)
        }
        Card::Projects => {
            crate::app::settings_projects_preview_at(config, viewport).map(|_| Message::Preview)
        }
        Card::Glance | Card::Clock | Card::Weather | Card::Calendar | Card::Devbox => return None,
    })
}

pub(super) fn fit<'a>(child: Element<'a, Message>, height: f32) -> Element<'a, Message> {
    Element::new(Sample {
        tree: Tree::new(&child),
        child,
        height,
        source: None,
    })
}

/// Fit a preview rendered at the desktop widget's logical dimensions.
pub(super) fn fit_sized<'a>(
    child: Element<'a, Message>,
    source: [f32; 2],
    height: f32,
) -> Element<'a, Message> {
    Element::new(Sample {
        tree: Tree::new(&child),
        child,
        height,
        source: Some(Size::new(source[0], source[1])),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tool_thumbnails_are_private_repeatable_and_follow_visible_music_options() {
        use crate::drawer::Widget as Card;
        let mut config = Config::default();
        let theme = cosmic::Theme::dark();
        let mut native = crate::native_test::Native::new(Size::new(700., 480.));
        let sheet = |config: &Config| -> Element<'static, Message> {
            let rows = [
                [Card::Music, Card::Folder, Card::Markets],
                [Card::Devices, Card::Focus, Card::Projects],
                [Card::Notes, Card::Tiles, Card::Messages],
            ];
            column::with_children(
                rows.into_iter()
                    .map(|widgets| {
                        row::with_children(
                            widgets
                                .into_iter()
                                .map(|widget| {
                                    let size = match widget {
                                        Card::Music => [208., 72.],
                                        Card::Markets => [180., 150.],
                                        Card::Projects => [184., 96.],
                                        _ => [180., 124.],
                                    };
                                    container(super::super::profiles::card(
                                        widget, size, config, 0.5,
                                    ))
                                    .center_x(230.)
                                    .center_y(160.)
                                    .into()
                                })
                                .collect::<Vec<_>>(),
                        )
                        .into()
                    })
                    .collect::<Vec<_>>(),
            )
            .into()
        };
        let first = native.render(sheet(&config), &theme);
        native.capture(sheet(&config), &theme, "tool-miniatures");
        config.folder.path = Some("/private/leave-this-out".into());
        config.music.player = Some("privateplayer".into());
        config.markets.symbols = vec!["TEST".into()];
        config.markets.selected = "TEST".into();
        // No path, named player or saved watchlist leaks into the example.
        let second = native.render(sheet(&config), &theme);
        // Compare those three cards only. Messages in the last row can
        // legitimately cross a minute boundary between renders.
        let row_bytes = 700 * 160 * 4;
        assert!(
            first[..row_bytes] == second[..row_bytes],
            "private settings changed a public example"
        );
        config.music.show_artwork = false;
        let no_art = native.render(sheet(&config), &theme);
        assert!(
            first[..row_bytes] != no_art[..row_bytes],
            "hidden album art should disappear in the miniature"
        );
        config.music.show_artwork = true;
        let repeated = || -> Element<'static, Message> {
            let copies = (0..3)
                .map(|_| super::super::profiles::card(Card::Music, [208., 72.], &config, 0.5))
                .collect::<Vec<_>>();
            column::with_children(copies).into()
        };
        for _ in 0..3 {
            native.render(repeated(), &theme);
        }
    }

    #[test]
    fn repeated_recipe_thumbnails_keep_independent_state() {
        let config = Config::default();
        let recipe = crate::recipes::Recipe::template(crate::recipes::Kind::Focus, 0);
        let view = || -> Element<'_, Message> {
            let pictures: Vec<_> = (0..3)
                .map(|_| {
                    thumbnail(
                        crate::app::settings_recipe_preview(&config, &recipe, false, [360., 240.])
                            .map(|_| Message::Preview),
                        [360., 240.],
                        [240., 160.],
                    )
                })
                .collect();
            column::with_children(pictures).into()
        };
        let mut native = crate::native_test::Native::new(Size::new(800., 600.));
        for _ in 0..3 {
            native.render(view(), &cosmic::Theme::dark());
        }
    }
}

/// Scale the real component at its logical viewport into a desktop miniature.
/// Like compact samples, this adapter deliberately has no event forwarding.
pub(super) fn thumbnail<'a>(
    child: Element<'a, Message>,
    source: [f32; 2],
    target: [f32; 2],
) -> Element<'a, Message> {
    container(Element::new(Sample {
        tree: Tree::new(&child),
        child,
        height: target[1],
        source: Some(Size::new(source[0], source[1])),
    }))
    .center_x(target[0])
    .height(target[1])
    .into()
}

struct Sample<'a> {
    // Multiple non-interactive previews can contain the same named native
    // controls. Keep them outside Iced's window-wide transfer of named state.
    // A thumbnail cannot own focus or share a button with a different card.
    tree: Tree,
    child: Element<'a, Message>,
    height: f32,
    source: Option<Size>,
}

impl Widget<Message, cosmic::Theme, cosmic::Renderer> for Sample<'_> {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }
    fn layout(
        &mut self,
        _: &mut Tree,
        renderer: &cosmic::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let child = self.child.as_widget_mut().layout(
            &mut self.tree,
            renderer,
            &self.source.map_or_else(
                || layout::Limits::new(Size::new(360., 0.), Size::new(360., 2000.)),
                |size| layout::Limits::new(size, size),
            ),
        );
        let size = child.size();
        let scale = (limits.max().width / size.width.max(1.))
            .min(self.height / size.height.max(1.))
            .min(1.);
        // A card's shader uses these exact bounds, including the scale
        // needed for a tall sample. The parent centers it on the wallpaper.
        layout::Node::with_children(
            Size::new(size.width * scale, size.height * scale),
            vec![child],
        )
    }
    #[cfg(test)]
    fn operate(
        &mut self,
        _: &mut Tree,
        layout: Layout<'_>,
        renderer: &cosmic::Renderer,
        operation: &mut dyn cosmic::iced::advanced::widget::Operation,
    ) {
        if crate::native_test::IN_PICTURES.get() {
            let child = layout.children().next().unwrap();
            self.child
                .as_widget_mut()
                .operate(&mut self.tree, child, renderer, operation);
        }
    }
    fn draw(
        &self,
        _: &Tree,
        renderer: &mut cosmic::Renderer,
        theme: &cosmic::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let child = layout.children().next().unwrap();
        let original = child.bounds();
        let scale = (bounds.width / original.width.max(1.))
            .min(self.height / original.height.max(1.))
            .min(1.);
        let transform = Transformation::translate(
            bounds.x + (bounds.width - original.width * scale) / 2.,
            bounds.y,
        ) * Transformation::scale(scale)
            * Transformation::translate(-original.x, -original.y);
        if let Some(clip) = bounds.intersection(viewport) {
            // The child draws layers of its own, and a layer does not inherit
            // the edge of the one around it. What is visible has to reach the
            // child as its viewport, or a half scrolled picture leaks out.
            let visible = clip * transform.inverse();
            // A faint outline of the card's own box, so a widget without a
            // background still reads as placed on purpose, not off-centre.
            if self.source.is_none() {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: Rectangle {
                            x: bounds.x + (bounds.width - original.width * scale) / 2.,
                            y: bounds.y,
                            width: original.width * scale,
                            height: original.height * scale,
                        },
                        border: cosmic::iced::Border {
                            color: Color { a: 0.14, ..FG },
                            width: 1.,
                            radius: (12. * scale).into(),
                        },
                        ..Default::default()
                    },
                    Color::TRANSPARENT,
                );
            }
            renderer.with_layer(clip, |renderer| {
                renderer.with_transformation(transform, |renderer| {
                    self.child.as_widget().draw(
                        &self.tree,
                        renderer,
                        theme,
                        style,
                        child,
                        mouse::Cursor::Unavailable,
                        &visible,
                    );
                })
            });
        }
    }
}
