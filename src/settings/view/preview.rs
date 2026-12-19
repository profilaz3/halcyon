//! Shared widget editor and wallpaper stage. The card is the desktop renderer;
//! the cached wallpaper is decoded by the existing background worker.
use super::*;
use cosmic::widget::image::Handle;
use std::sync::OnceLock;

pub(super) const CARD_PAD: u16 = 14;

impl Settings {
    /// Keep sample artwork in the view. Wallpaper choices, color analysis and
    /// the desktop itself continue to use the original COSMIC source.
    pub(in crate::settings) fn sample_wallpaper(&self) -> &'static Handle {
        static DARK: OnceLock<Handle> = OnceLock::new();
        static LIGHT: OnceLock<Handle> = OnceLock::new();
        let (image, name) = if self.config.appearance.wallpaper_light {
            (&LIGHT, "paper")
        } else {
            (&DARK, "focus")
        };
        image.get_or_init(|| profiles::look_image(name).expect("compiled preview landscape"))
    }

    /// Feed the same pixels to the background, glass, and small cropped views.
    pub(in crate::settings) fn home_preview(&self) -> Option<&Handle> {
        if self.profiles.use_sample_wallpaper(true) {
            Some(self.sample_wallpaper())
        } else {
            self.profiles.home_image()
        }
    }

    pub(in crate::settings) fn plan_preview(&self) -> Option<&Handle> {
        if self.profiles.use_sample_wallpaper(false) {
            Some(self.sample_wallpaper())
        } else {
            self.profiles.backdrop_image()
        }
    }

    pub(in crate::settings) fn effect_picture(&self, screen: [f32; 2]) -> Option<Handle> {
        if self.wallpaper.shown().use_sample {
            // The effects shader and the image both fill the same frame.
            // Crop once to avoid stretching the landscape on tall displays.
            super::clock_gallery::tile_backdrop(self.sample_wallpaper(), screen)
        } else {
            self.wallpaper.picture(screen)
        }
    }

    pub(super) fn widget_preview_stage<'a>(
        &'a self,
        widget: Widget,
        card: Element<'a, Message>,
    ) -> Element<'a, Message> {
        // A preview beside its controls needs the column's wallpaper crop,
        // including when a larger text size changes the available width.
        let beside =
            widget == Widget::Markets || (widget == Widget::Music && self.music_beside_controls());
        self.widget_stage(widget, card, beside.then_some(360.))
    }
    /// A thumbnail column can be wider than the actual card. Limit its
    /// refraction to the card while using the entire column to crop the photo.
    pub(super) fn widget_stage<'a>(
        &'a self,
        widget: Widget,
        card: Element<'a, Message>,
        column_limit: Option<f32>,
    ) -> Element<'a, Message> {
        let (card, strip): (Element<'a, Message>, _) = match column_limit {
            Some(card_limit) => (
                container(container(card).max_width(card_limit))
                    .center_x(Length::Fill)
                    .into(),
                profiles::Strip::Column { card_limit },
            ),
            None => (
                card,
                profiles::Strip::Page {
                    width: self.content_width(),
                },
            ),
        };
        let glass = self.home_preview().and_then(|handle| {
            profiles::card_layer(handle, &self.config, widget, strip, CARD_PAD as f32)
        });
        // Keep the card in one stable slot when a finish is turned on or
        // the wallpaper arrives. Media and note controls retain their state.
        let underlay = glass.unwrap_or_else(|| cosmic::widget::space().into());
        let card = cosmic::iced::widget::Stack::new()
            .push(card)
            .push_under(underlay);
        self.preview_stage(match strip {
            profiles::Strip::Page { .. } => container(card).max_width(420.).into(),
            profiles::Strip::Column { .. } => card.into(),
        })
    }
    pub(super) fn preview_stage<'a>(&self, card: Element<'a, Message>) -> Element<'a, Message> {
        container(self.preview_stage_padded(card, CARD_PAD))
            .id(cosmic::widget::Id::new("widget-preview-stage"))
            .width(Length::Fill)
            .into()
    }
    pub(super) fn preview_stage_padded<'a>(
        &self,
        card: Element<'a, Message>,
        padding: u16,
    ) -> Element<'a, Message> {
        let background: Element<'a, Message> = match self.home_preview() {
            Some(handle) => cosmic::widget::image(handle.clone())
                .width(Length::Fill)
                .height(Length::Fill)
                .content_fit(cosmic::iced::ContentFit::Cover)
                .border_radius(10.)
                .into(),
            None => container(cosmic::iced::widget::space())
                .width(Length::Fill)
                .height(Length::Fill)
                // Without a picture, a dusk sky: glass and tints need
                // something colorful behind them to look like anything.
                .class(cosmic::theme::Container::custom(|_| {
                    cosmic::iced::widget::container::Style {
                        background: Some(Background::Gradient(
                            cosmic::iced::gradient::Linear::new(2.4)
                                .add_stop(0., Color::from_rgb(0.16, 0.24, 0.50))
                                .add_stop(0.55, Color::from_rgb(0.50, 0.32, 0.60))
                                .add_stop(1., Color::from_rgb(0.93, 0.55, 0.40))
                                .into(),
                        )),
                        border: Border {
                            radius: 10.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }
                }))
                .into(),
        };
        container(
            cosmic::iced::widget::Stack::new()
                .push(
                    container(card)
                        .padding(padding)
                        .width(Length::Fill)
                        .align_x(Alignment::Center),
                )
                .push_under(background)
                // Iced's first stack layer draws directly. Keep the image in a
                // later layer so Cover is clipped by a real renderer layer.
                .push_under(
                    cosmic::iced::widget::space()
                        .width(Length::Fill)
                        .height(Length::Fill),
                )
                .width(Length::Fill)
                .clip(true),
        )
        .width(Length::Fill)
        .into()
    }
}
