//! One template for every widget page: the name with its on/off switch, a
//! large preview on your wallpaper, the widget's own settings in sections,
//! then one short list for placement and shared extras.
use super::*;

impl Settings {
    pub(super) fn widget_template<'a>(
        &'a self,
        widget: Widget,
        title: &'static str,
        preview: Option<Element<'a, Message>>,
        sections: Vec<Element<'a, Message>>,
    ) -> Element<'a, Message> {
        self.widget_template_with_setup(widget, title, None, preview, sections)
    }

    /// A required setup field comes before a sample, so it is reachable
    /// even before the compositor has settled on the final window size.
    pub(super) fn widget_template_with_setup<'a>(
        &'a self,
        widget: Widget,
        title: &'static str,
        setup: Option<Element<'a, Message>>,
        preview: Option<Element<'a, Message>>,
        sections: Vec<Element<'a, Message>>,
    ) -> Element<'a, Message> {
        // Clock, Weather and Calendar can be sections of a single pane.
        // The visible finish then belongs to Daily overview. Keep each
        // standalone choice intact for when the group is switched off.
        let host = self.config.widget_host(widget);
        let mut parts = vec![self.widget_heading(widget, title)];
        parts.extend(setup);
        if self.canvas_visible() {
            parts.push(self.canvas_body());
        } else if widget == Widget::Clock
            && let Some(stage) = preview
        {
            // The clock's stage is the screen itself, not a card on a strip.
            parts.push(
                container(stage)
                    .id(cosmic::widget::Id::new("desktop-scene"))
                    .width(Length::Fill)
                    .into(),
            );
        } else if let Some(preview) = preview {
            parts.push(
                container(self.widget_preview_stage(host, preview))
                    .id(cosmic::widget::Id::new("desktop-scene"))
                    .width(Length::Fill)
                    .into(),
            );
        }
        parts.extend(sections);
        // Keep the same searchable label on every page. Describe the
        // shared pane in the value instead of saying "This widget only".
        let finish_name = if host == widget {
            self.inherited_finish(host)
        } else if let Some(glass) = self.config.rain.finishes.individual(host) {
            format!("Daily overview · {}", glass.mode.title())
        } else {
            format!("Daily overview · {}", self.inherited_finish(host))
        };
        let finish = group_row_state(
            "Widget finish",
            finish_name,
            button::text("Choose…")
                .id(cosmic::widget::Id::new("choose-widget-finish"))
                .on_press(Message::Rain(
                    crate::settings::rain::Edit::OpenWidgetFinish(host),
                ))
                .into(),
        );
        parts.push(group(Some("Appearance"), vec![
            self.widget_style_link("widget-shared-style"),
            self.search_target("widget-glass-finish", finish),
        ]));
        parts.push(self.widget_extras(widget));
        self.search_target(
            "widget-design",
            column::with_children(parts).spacing(20).into(),
        )
    }

    /// The caption right under a preview that shows made-up data, the same
    /// on every page: "Sample", then how to see your own when there is a
    /// way.
    pub(super) fn sample_note<'a>(
        &self,
        id: &'static str,
        more: Option<&str>,
    ) -> Element<'a, Message> {
        let text = match more {
            Some(more) => format!("Sample · {more}"),
            None => "Sample".to_string(),
        };
        container(label(text, 12., MUTED))
            .id(cosmic::widget::Id::new(id))
            .width(Length::Fill)
            .align_x(Alignment::Center)
            .into()
    }

    /// A row that opens something else: title, description and a chevron.
    pub(super) fn link_row<'a>(
        &self,
        title: impl Into<String>,
        description: impl Into<String>,
        message: Message,
        id: String,
    ) -> Element<'a, Message> {
        self.link(detail(title, description), message, id)
    }

    /// A [`link_row`](Self::link_row) whose line is live state, always shown.
    pub(super) fn link_row_state<'a>(
        &self,
        title: impl Into<String>,
        state: impl Into<String>,
        message: Message,
        id: String,
    ) -> Element<'a, Message> {
        self.link(detail_state(title, state), message, id)
    }

    pub(super) fn link<'a>(
        &self,
        text: Element<'a, Message>,
        message: Message,
        id: String,
    ) -> Element<'a, Message> {
        button::custom(
            row::with_children(vec![
                text,
                icon::from_name("go-next-symbolic").size(16).icon().into(),
            ])
            .spacing(12)
            .align_y(Alignment::Center),
        )
        .id(cosmic::widget::Id::new(id))
        .class(nav_style(false, self.settings_accent()))
        .padding([4, 0])
        .width(Length::Fill)
        .on_press(message)
        .into()
    }

    /// The one way every page points to COSMIC Settings for the rest.
    pub(super) fn cosmic_link<'a>(&self, page: &'static str) -> Element<'a, Message> {
        self.cosmic_row(
            "More in COSMIC Settings",
            "Options this app doesn’t cover",
            page,
            format!("{page}-cosmic-settings"),
        )
    }

    /// A row that opens one page of COSMIC Settings.
    pub(super) fn cosmic_row<'a>(
        &self,
        title: &'a str,
        subtitle: &'a str,
        page: &'static str,
        id: String,
    ) -> Element<'a, Message> {
        button::custom(
            row::with_children(vec![detail(title, subtitle), label("↗", 16., MUTED)])
                .spacing(12)
                .align_y(Alignment::Center),
        )
        .id(cosmic::widget::Id::new(id))
        .class(nav_style(false, self.settings_accent()))
        .padding([4, 0])
        .width(Length::Fill)
        .on_press(Message::OpenDesktop(page))
        .into()
    }

    fn widget_extras(&self, widget: Widget) -> Element<'_, Message> {
        let key = widget.key();
        let combined = self.config.widget_host(widget) != widget;
        let mut rows = Vec::new();
        if combined {
            rows.push(self.link_row_state(
                "Daily overview",
                "This widget is shown inside it, with clock, weather and calendar",
                Message::Page(Page::Glance),
                format!("{key}-open-glance"),
            ));
        } else {
            // Always the same row, the Clock's too; it says where it opens,
            // and what to do first when it can't.
            if self.canvas_visible() {
                // The arranging canvas is already open above.
            } else if !self.config.widgets_visible {
                rows.push(split(
                    detail_state("Move or resize", "All widgets are hidden"),
                    button::standard("Show widgets")
                        .id(cosmic::widget::Id::new(format!("{key}-show")))
                        .on_press(Message::Desktop(true))
                        .into(),
                ));
            } else if self.config.widget_selected(widget) {
                rows.push(self.link_row(
                    "Move or resize",
                    if crate::settings::desktop_arrange_available(&self.config) {
                        "Opens Arrange widgets on your desktop, with this widget picked"
                    } else {
                        // The desktop can't open its editor: this window's.
                        "Opens Arrange in this window"
                    },
                    Message::ArrangeWidget(widget),
                    format!("{key}-arrange"),
                ));
            } else {
                rows.push(
                    // Offer the one step that makes it possible.
                    split(
                        detail_state("Move or resize", "Show it on your desktop first"),
                        button::standard("Show on desktop")
                            .id(cosmic::widget::Id::new(format!("{key}-show")))
                            .on_press(Message::Widget(widget, true))
                            .into(),
                    ),
                );
            }
            if self.config.widget_visible(widget) && !self.canvas_visible() {
                let targets = self.placement.stack_targets(widget);
                if !targets.is_empty() {
                    let choices = targets.iter().map(|w| w.title()).collect::<Vec<_>>();
                    let picker = cosmic::widget::dropdown(choices, None, move |i| {
                        Message::StackWith(widget, targets[i])
                    })
                    .placeholder("Choose widget…");
                    rows.push(split(
                        detail("Add to stack", "Choose another widget, then review the shared position before applying."),
                        container(picker).id(format!("{key}-stack")).into(),
                    ));
                } else if self
                    .config
                    .widget_stacks
                    .iter()
                    .any(|stack| stack.members.contains(&widget))
                {
                    rows.push(self.link_row(
                        "Edit stack",
                        "Choose the front widget or separate the stack",
                        Message::EditWidgetLayout(widget),
                        format!("{key}-stack"),
                    ));
                }
            }
            if self.displays.outputs().len() > 1 || self.config.widget_monitors.contains_key(key) {
                rows.push(self.widget_display_controls(widget));
            }
        }
        if let Some(kind) = crate::recipes::Kind::ALL
            .into_iter()
            .find(|kind| kind.widget() == widget)
        {
            let id = format!("{key}-own-design");
            rows.push(match self.config.recipes.get(kind) {
                Some(recipe) => self.link_row_state(
                    "Your own design",
                    recipe.name.clone(),
                    Message::OpenRecipe(kind),
                    id,
                ),
                None => self.link_row(
                    "Make your own design",
                    "Build this widget from parts",
                    Message::OpenRecipe(kind),
                    id,
                ),
            });
        }
        if !self.canvas_visible() {
            rows.push(self.edge_pin_row(
                crate::config::edge_menu::Item::widget(widget),
                format!("{key}-pin-edge"),
            ));
        }
        group(None, rows)
    }
}
