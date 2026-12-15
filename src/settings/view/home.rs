//! Layout edits widgets on their wallpaper. Decorative windows and shell bars
//! belong to their own settings previews, not the widget placement canvas.
//! The landing picture opens an explicit local Canvas draft with Apply/Cancel.
use super::*;

/// A part of the picture you can click: outlined on hover or keyboard focus.
/// Keep the focus ring inside the hit area so the picture's clip retains it.
pub(in crate::settings) fn hotspot(accent: Color, radius: f32) -> cosmic::theme::Button {
    let style = move |focused: bool, hovered: bool| cosmic::widget::button::Style {
        background: Some(Background::Color(Color::TRANSPARENT)),
        border_color: if focused || hovered {
            accent
        } else {
            Color::TRANSPARENT
        },
        border_width: if focused {
            3.
        } else if hovered {
            2.
        } else {
            0.
        },
        border_radius: radius.into(),
        ..Default::default()
    };
    cosmic::theme::Button::Custom {
        active: Box::new(move |focused, _| style(focused, false)),
        hovered: Box::new(move |focused, _| style(focused, true)),
        pressed: Box::new(move |focused, _| cosmic::widget::button::Style {
            background: Some(Background::Color(Color { a: 0.14, ..accent })),
            ..style(focused, true)
        }),
        disabled: Box::new(move |_| style(false, false)),
    }
}

pub(in crate::settings) fn widget_page(widget: Widget) -> Page {
    Page::parse(widget.key())
}

impl Settings {
    /// The full display map and list want 254 + 414 px and a 16 px gutter.
    pub(in crate::settings) fn compact_widget_list(&self) -> bool {
        self.page == Page::Overview && self.content_width() < 684.
    }

    /// Keep the controls for editing widgets beside the desktop preview.
    pub(super) fn overview_page(&self) -> Element<'_, Message> {
        if self.canvas_visible() {
            return self.canvas_page();
        }
        // Arranging happens on the desktop itself; the same editor in this
        // window stays one click away, and each button says where it opens.
        let mut arrange = row::with_children([])
            .spacing(8)
            .align_y(Alignment::Center)
            .push(
                button::text("Arrange in this window")
                    .id(cosmic::widget::Id::new("canvas-start"))
                    .on_press(Message::Canvas(crate::settings::canvas::Message::Start)),
            );
        if !self.widgets_stopped() {
            arrange = arrange.push(
                button::suggested("Arrange on desktop")
                    .leading_icon(icon::from_name("view-grid-symbolic").size(16))
                    .id(cosmic::widget::Id::new("arrange-widgets"))
                    .on_press_maybe((!self.busy).then_some(Message::ArrangeWidgets)),
            );
        }
        let setup = self.offers_setup();
        let stopped = self.widgets_stopped() && !setup;
        if stopped {
            arrange = arrange.push(self.start_widgets_button());
        }
        let hint = if !self.config.widgets_visible || self.widgets_stopped() {
            "Select a widget in the preview to edit it."
        } else {
            "Click a widget here or right-click it on the desktop."
        };
        let header = split(heading("Widgets", hint), arrange.into());
        // Your real wallpaper, bars and widgets; every object opens its editor.
        // Keep the preview and monitor controls together. Even a compact
        // window has room to show the first switches alongside the desktop.
        let width = self.content_width();
        // Opening the sidebar at 820 px leaves about 584 px for the page.
        // Keep the switches beside the display even with the submenu open.
        let compact = self.compact_widget_list();
        let minimum = if compact { [204., 354.] } else { [254., 414.] };
        let inset = 2. * super::gallery::PREVIEW_INSET;
        let [sw, sh] = self.placement.screen();
        let height = if width >= minimum[0] + minimum[1] + 16. {
            let side = (width * 0.4).clamp(minimum[1], 420.);
            // Keep the display numbers and the return to setup visible together.
            let reserve = if self.displays.outputs().len() > 1 {
                430.
            } else {
                256.
            };
            ((width - side - 16. - inset) * sh.max(1.) / sw.max(1.))
                .clamp(if compact { 104. } else { 128. }, (self.window.height - reserve).max(165.).min(440.))
        } else {
            (width * 0.4).clamp(165., self.preview_cap().max(185.) - inset)
        };
        let scene = match self.profiles.preview() {
            Some(preview) => self.profile_scene(preview.clone(), height, true, true),
            None => self.placement_picture(height, false),
        };
        let mut parts = vec![header];
        if setup {
            parts.push(
                container(self.setup_card())
                    .id("guided-setup")
                    .width(Length::Fill)
                    .into(),
            );
        }
        // Give starting widgets priority. Unread release notes return once
        // the desktop is running and remain accessible in Updates.
        if !self.widgets_stopped() {
            parts.extend(self.updated_card());
        }
        let mut preview = column::with_children(vec![
            container(super::gallery::preview_mount(
                scene,
                self.settings_accent(),
                self.placement.screen(),
                height,
            ))
            .id(cosmic::widget::Id::new("desktop-scene"))
            .width(Length::Fill)
            .into(),
            self.sample_note(
                "home-sample-note",
                Some("uses your layout"),
            ),
        ]).spacing(8);
        if self.displays.outputs().len() > 1 {
            preview = preview.push(self.monitor_overview());
        }
        if !setup {
            preview = preview.push(
                container(
                    button::text("Open guided setup")
                        .id(cosmic::widget::Id::new("widgets-setup"))
                        .on_press(Message::OpenWizard),
                )
                .id("guided-setup"),
            );
        }
        parts.push(super::adaptive::page(
            preview.into(),
            self.widgets_page(),
            minimum,
            super::adaptive::Pattern::Scene,
        ));
        column::with_children(parts)
            .spacing(if compact { 12 } else { 20 })
            .into()
    }

    /// The real wallpaper behind the shared placement editor. The backdrop
    /// deliberately has no actions: clicking empty space clears selection.
    pub(in crate::settings) fn home_backdrop(&self, size: [f32; 2]) -> Vec<Element<'_, Message>> {
        // A missing image must not substitute Settings' own light/dark theme
        // for the desktop: transparent white clock text still needs dark ink
        // contrast. This neutral fallback is labelled by the canvas editor.
        // A soft diagonal wash rather than flat black or white, so the
        // fallback still reads as a desktop.
        // Light text sits on the same dusk sky as every other preview.
        let [top, middle, bottom] =
            if crate::desktop_theme::luminance(self.canvas_config().wallpaper_palette().foreground)
                > 0.18
            {
                [
                    Color::from_rgb(0.16, 0.24, 0.50),
                    Color::from_rgb(0.45, 0.29, 0.55),
                    Color::from_rgb(0.80, 0.47, 0.36),
                ]
            } else {
                [
                    Color::from_rgb(0.90, 0.92, 0.95),
                    Color::from_rgb(0.81, 0.84, 0.89),
                    Color::from_rgb(0.72, 0.76, 0.83),
                ]
            };
        let fallback = Background::Gradient(cosmic::iced::Gradient::Linear(
            cosmic::iced::gradient::Linear::new(cosmic::iced::Radians(2.4))
                .add_stop(0., top)
                .add_stop(0.55, middle)
                .add_stop(1., bottom),
        ));
        let background: Element<'_, Message> = match self.profiles.home_image() {
            Some(handle) => cosmic::widget::image(handle.clone())
                .width(size[0])
                .height(size[1])
                .content_fit(cosmic::iced::ContentFit::Cover)
                .border_radius(10.)
                .into(),
            None => container(text::body(""))
                .width(size[0])
                .height(size[1])
                .class(cosmic::theme::Container::custom(move |_| {
                    cosmic::iced::widget::container::Style {
                        background: Some(fallback),
                        border: Border {
                            radius: 10.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }
                }))
                .into(),
        };
        vec![background]
    }
}
