use super::*;
use crate::drawer::Widget;
use cosmic::iced::widget::{pin, stack};
use cosmic::iced::{Length, Point, Rectangle};
use cosmic::widget::{button, column, container, responsive, row, text, toggler};

/// Keep the physical arrangement when it is usable. A mirrored pair and a
/// newly connected output can have identical coordinates. Tiny representations
/// are also unsuitable as buttons. In both cases show individual targets.
fn display_map(bounds: &[(f32, f32, f32, f32)], width: f32, height: f32) -> Option<Vec<Rectangle>> {
    let minx = bounds.iter().map(|b| b.0).reduce(f32::min)?;
    let miny = bounds.iter().map(|b| b.1).reduce(f32::min)?;
    let maxx = bounds.iter().map(|b| b.0 + b.2).reduce(f32::max)?;
    let maxy = bounds.iter().map(|b| b.1 + b.3).reduce(f32::max)?;
    let scale = (width / (maxx - minx).max(1.)).min(height / (maxy - miny).max(1.));
    let mut tiles = Vec::with_capacity(bounds.len());
    for &(x, y, w, h) in bounds {
        let rect = Rectangle {
            x: (x - minx) * scale,
            y: (y - miny) * scale,
            width: w * scale - 6.,
            height: h * scale - 6.,
        };
        if rect.width < 46. || rect.height < 36. || tiles.iter().any(|other| rect.intersects(other))
        {
            return None;
        }
        tiles.push(rect);
    }
    Some(tiles)
}

impl Settings {
    pub(super) fn save_widget_monitor(
        &mut self,
        widget: Widget,
        field: &str,
        value: serde_json::Value,
    ) {
        if super::navigation::widget_of(self.page).is_some()
            && self.object_tab == super::navigation::ObjectTab::Position
        {
            self.preview_widget_monitor(widget, field, value);
            return;
        }
        self.placement.leave();
        if self.placement.dirty() {
            let _ = self.update_placement(super::placement::Message::Save);
        }
        if self.placement.dirty() {
            return;
        }
        match Config::save_monitor_field(widget, field, value) {
            Ok(config) => {
                self.config = config;
                self.saved();
                self.placement.refresh(&self.config);
            }
            Err(error) => self.failed(error),
        }
    }
    pub(super) fn monitor_overview(&self) -> Element<'_, Message> {
        if self.displays.outputs().len() < 2 {
            return self.display_selector();
        }
        let outputs: Vec<_> = self
            .displays
            .outputs()
            .iter()
            .filter_map(|o| Some((o, self.displays.key(o)?)))
            .collect();
        let selected = self
            .placement
            .preview_snapshot()
            .display
            .as_ref()
            .and_then(|d| d.output.as_ref());
        let overview = self.page == Page::Overview && !self.canvas_visible();
        let map_height = if overview && self.window.width < 1000. {
            64.
        } else {
            86.
        };
        let map = responsive(move |available| {
            let bounds: Vec<_> = outputs
                .iter()
                .map(|(o, _)| {
                    let (x, y) = o.info.logical_position.unwrap_or(o.info.location);
                    let (w, h) = o.info.logical_size.unwrap_or((1920, 1080));
                    (x as f32, y as f32, w.max(1) as f32, h.max(1) as f32)
                })
                .collect();
            let button = |i: usize, width: f32, height: f32| {
                let (o, key) = &outputs[i];
                let name = o.display_name();
                let short = o.name().unwrap_or_default();
                let caption = if name.chars().count() * 7 + 38 <= width as usize {
                    name.as_str()
                } else {
                    short
                };
                let mut label =
                    row::with_children(vec![text::title3((i + 1).to_string()).size(18).into()])
                        .spacing(6)
                        .align_y(cosmic::iced::Alignment::Center);
                if !caption.is_empty() && caption.chars().count() * 7 + 38 <= width as usize {
                    label = label.push(text::caption(caption.to_owned()));
                }
                button::custom(container(label).center(Length::Fill))
                    .class(monitor_style(
                        self.config.palette().accent,
                        selected == Some(key),
                    ))
                    .name(format!("Preview display {}. {name}", i + 1))
                    .padding(4)
                    .width(width)
                    .height(height)
                    .on_press(Message::MonitorPreview(key.clone()))
                    .id(cosmic::widget::Id::new(format!("monitor-preview-{key}")))
            };
            if let Some(tiles) = display_map(&bounds, available.width, map_height) {
                let screens = tiles.iter().enumerate().map(|(i, rect)| {
                    pin(button(i, rect.width, rect.height))
                        .position(Point::new(rect.x, rect.y))
                        .into()
                });
                stack(screens).width(Length::Fill).height(map_height).into()
            } else {
                let columns =
                    ((available.width / 106.).floor() as usize).clamp(1, outputs.len().max(1));
                let span = ((available.width + 6.) / columns as f32 - 6.)
                    .floor()
                    .min(168.);
                row::with_children((0..outputs.len()).map(|i| button(i, span, 44.).into()))
                    .spacing(6)
                    .wrap()
                    .vertical_spacing(6)
                    .into()
            }
        });
        let mut header = row::with_children(vec![
            text::heading(if overview {
                "Preview display"
            } else {
                "Displays"
            })
            .into(),
            cosmic::widget::space().width(Length::Fill).into(),
            button::text("Identify")
                .on_press(Message::IdentifyDisplays)
                .into(),
        ])
        .spacing(8)
        .align_y(cosmic::iced::Alignment::Center);
        if !overview {
            header = header
                .push(button::text("Panel").on_press(Message::Page(Page::DesktopPanel)))
                .push(button::text("Dock").on_press(Message::Page(Page::DesktopDock)));
        }
        column::with_children(vec![
            header.into(),
            map.into(),
            self.compact_default_display(),
        ])
        .spacing(6)
        .into()
    }
    fn compact_default_display(&self) -> Element<'_, Message> {
        let mut controls: Vec<Element<'_, Message>> = vec![text::caption("Default").into()];
        for (title, value) in self.displays.choices(self.config.widget_display.as_deref()) {
            let title = value
                .as_deref()
                .and_then(|v| self.displays.unique(v))
                .and_then(|o| o.name())
                .map(str::to_owned)
                .unwrap_or(title);
            let b = if self
                .displays
                .same_choice(value.as_deref(), self.config.widget_display.as_deref())
            {
                button::suggested(title)
            } else {
                button::standard(title)
            };
            let enabled = value
                .as_deref()
                .is_none_or(|v| self.displays.unique(v).is_some());
            let id = format!("widget-display-{}", value.as_deref().unwrap_or("auto"));
            controls.push(
                b.padding([6, 9])
                    .id(cosmic::widget::Id::new(id))
                    .on_press_maybe(enabled.then_some(Message::WidgetDisplay(value)))
                    .into(),
            );
        }
        row::with_children(controls)
            .spacing(6)
            .align_y(cosmic::iced::Alignment::Center)
            .wrap()
            .vertical_spacing(6)
            .into()
    }
    pub(super) fn widget_display_controls(&self, widget: Widget) -> Element<'_, Message> {
        let choice = self
            .canvas_config()
            .widget_monitors
            .get(widget.key())
            .cloned()
            .unwrap_or_default();
        let mut buttons: Vec<Element<'_, Message>> = self
            .displays
            .choices(choice.display.as_deref())
            .into_iter()
            .map(|(title, value)| {
                let title = if value.is_none() {
                    "Default".into()
                } else {
                    value
                        .as_deref()
                        .and_then(|v| self.displays.unique(v))
                        .and_then(|o| o.name())
                        .map(str::to_owned)
                        .unwrap_or(title)
                };
                let button = if self
                    .displays
                    .same_choice(value.as_deref(), choice.display.as_deref())
                {
                    button::suggested(title)
                } else {
                    button::standard(title)
                };
                let enabled = value
                    .as_deref()
                    .is_none_or(|v| self.displays.unique(v).is_some());
                button
                    .on_press_maybe(
                        enabled.then_some(Message::WidgetMonitor(widget, value.clone())),
                    )
                    .id(cosmic::widget::Id::new(format!(
                        "widget-monitor-{}-{}",
                        widget.key(),
                        value.as_deref().unwrap_or("default")
                    )))
                    .into()
            })
            .collect();
        buttons.push(
            toggler(choice.hide_disconnected)
                .label(String::from("Hide if disconnected"))
                .on_toggle(move |v| Message::WidgetMonitorHide(widget, v))
                .into(),
        );
        row::with_children(buttons)
            .spacing(6)
            .align_y(cosmic::iced::Alignment::Center)
            .wrap()
            .into()
    }
    pub(super) fn identify_displays(&mut self) -> Task<Message> {
        use cosmic::iced::platform_specific::runtime::wayland::layer_surface::{
            IcedOutput, SctkLayerSurfaceSettings,
        };
        use cosmic::iced::platform_specific::shell::commands::layer_surface::*;
        let mut tasks = Vec::new();
        for (i, o) in self.displays.outputs().iter().enumerate() {
            let id = window::Id::unique();
            self.identified_displays
                .push((id, format!("{} · {}", i + 1, o.title())));
            tasks.push(get_layer_surface(SctkLayerSurfaceSettings {
                id,
                output: IcedOutput::Output(o.handle.clone()),
                layer: Layer::Overlay,
                keyboard_interactivity: KeyboardInteractivity::None,
                anchor: Anchor::TOP,
                size: Some((Some(420), Some(85))),
                input_zone: Some(Vec::new()),
                exclusive_zone: 0,
                namespace: "halcyon-identify".into(),
                ..Default::default()
            }));
        }
        let ids: Vec<_> = self.identified_displays.iter().map(|(id, _)| *id).collect();
        tasks.push(cosmic::task::future(async move {
            tokio::time::sleep(std::time::Duration::from_secs(3)).await;
            Message::ClearDisplayLabels(ids)
        }));
        Task::batch(tasks)
    }
}

fn monitor_style(accent: cosmic::iced::Color, selected: bool) -> cosmic::theme::Button {
    let style = move |focused: bool, hovered: bool| cosmic::widget::button::Style {
        background: Some(cosmic::iced::Background::Color(cosmic::iced::Color {
            a: if selected { 0.22 } else { 0.07 },
            ..accent
        })),
        border_color: if selected || focused || hovered {
            accent
        } else {
            cosmic::iced::Color { a: 0.3, ..accent }
        },
        border_width: if selected || focused { 2. } else { 1. },
        border_radius: 8.into(),
        ..Default::default()
    };
    cosmic::theme::Button::Custom {
        active: Box::new(move |focus, _| style(focus, false)),
        hovered: Box::new(move |focus, _| style(focus, true)),
        pressed: Box::new(move |focus, _| style(focus, true)),
        disabled: Box::new(move |_| style(false, false)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_map_separates_mirrored_tiny_and_negative_outputs() {
        let screen = (-3840., -1800., 1920., 1080.);
        assert!(display_map(&[screen, screen], 500., 86.).is_none());
        assert!(display_map(&[screen, (0., 0., 800., 480.)], 240., 64.).is_none());
        assert!(display_map(&[], 300., 64.).is_none());
        let valid = [screen, (-1920., -1800., 1920., 1080.)];
        let tiles = display_map(&valid, 300., 64.).unwrap();
        assert_eq!(tiles.len(), 2);
        assert_eq!(tiles[0].x, 0.);
        assert!(tiles[0].x + tiles[0].width < tiles[1].x);
        assert!(tiles[1].x + tiles[1].width <= 300.);
        assert!(tiles[0].height >= 36.);
    }
}
