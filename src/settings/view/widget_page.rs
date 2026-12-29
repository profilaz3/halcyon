//! One template for every widget page. At the right, and always in view: the
//! widget on your wallpaper, its on/off switch, how it is doing, and the ways
//! to place it and change its look. Its own settings scroll at the left.
use super::library::{ROW, pane_link, pane_rows};
use super::looks_page::{AROUND, TITLE};
use super::*;

const GAP: f32 = 8.;
/// The five lines under the picture of a widget that is on: its switch, how
/// it is doing, its place, its style and its glass.
const ROWS: f32 = 5. * (ROW + 1.) + 1.;
/// Two lines about the picture.
const CAPTIONS: f32 = 32.;

impl Settings {
    pub(super) fn widget_template<'a>(
        &'a self,
        widget: Widget,
        card: Element<'a, Message>,
        note: Option<Element<'a, Message>>,
        sections: Vec<Element<'a, Message>>,
    ) -> Element<'a, Message> {
        // Clock, Weather and Calendar can be sections of a single pane.
        // The visible finish then belongs to Daily overview.
        let host = self.config.widget_host(widget);
        let mut picture = vec![self.widget_stage(host, card, self.widget_frame())];
        picture.extend(note);
        self.widget_sheet(widget, self.widget_side(), picture, Vec::new(), sections)
    }

    /// The width of the part that stays in view, and the picture's in it.
    pub(super) fn widget_side(&self) -> f32 {
        (self.content_width() * 0.38).clamp(236., 400.).floor()
    }
    /// The height left for a picture there, so its switch is in view too.
    pub(super) fn widget_room(&self) -> f32 {
        self.window.height - AROUND - TITLE - ROWS - CAPTIONS - 2. * GAP
    }
    /// The same for every widget, so the switch below stays in one place.
    fn widget_frame(&self) -> [f32; 2] {
        let side = self.widget_side();
        [side, (side * 0.85).min(self.widget_room()).max(96.).floor()]
    }
    fn card_room(&self) -> [f32; 2] {
        self.widget_frame()
            .map(|length| length - 2. * f32::from(super::preview::CARD_PAD))
    }
    /// The widget's size on the desktop.
    pub(super) fn real_size(&self, widget: Widget) -> [f32; 2] {
        self.placement
            .display_size(widget.key())
            .filter(|size| crate::layout::valid_size(*size))
            .unwrap_or_else(|| super::library::natural(widget, &self.config))
    }
    /// A card you can use in the picture keeps its real text size, so it is
    /// drawn smaller than on the desktop instead of being scaled down.
    pub(super) fn live_size(&self, widget: Widget) -> [f32; 2] {
        let [width, height] = self.real_size(widget);
        let [w, h] = self.card_room();
        [width.min(w), height.min(h)]
    }
    /// A card drawn at `source`, its size on the desktop, scaled to fit.
    pub(super) fn scaled_card<'a>(
        &self,
        card: Element<'a, Message>,
        source: [f32; 2],
    ) -> Element<'a, Message> {
        super::sample::fit_sized(card, source, self.card_room()[1])
    }
    /// The same for a card that chooses its own height.
    pub(super) fn fitted_card<'a>(&self, card: Element<'a, Message>) -> Element<'a, Message> {
        super::sample::fit(card, self.card_room()[1])
    }

    /// `picture` leads the part that stays in view and `more` ends it.
    pub(super) fn widget_sheet<'a>(
        &'a self,
        widget: Widget,
        side: f32,
        mut picture: Vec<Element<'a, Message>>,
        more: Vec<Element<'a, Message>>,
        mut sections: Vec<Element<'a, Message>>,
    ) -> Element<'a, Message> {
        if self.canvas_visible() {
            return self.canvas_page();
        }
        let scene = picture.remove(0);
        picture.insert(
            0,
            container(scene)
                .id(cosmic::widget::Id::new("desktop-scene"))
                .center_x(Length::Fill)
                .into(),
        );
        picture.push(self.widget_state(widget));
        picture.extend(more);
        sections.extend(self.widget_extras(widget));
        self.search_target(
            "widget-design",
            adaptive::beside(
                container(column::with_children(picture.into_iter().map(slot)).spacing(GAP))
                    .id(cosmic::widget::Id::new("widget-side"))
                    .width(Length::Fill)
                    .into(),
                column::with_children(sections).spacing(16).into(),
                side,
            ),
        )
    }

    /// Whether the widget is on, how it is doing, where to place it and how
    /// it looks.
    fn widget_state(&self, widget: Widget) -> Element<'_, Message> {
        let key = widget.key();
        let mut rows = self.widget_rows(widget);
        if self.config.widget_host(widget) != widget {
            rows.push(pane_link(
                "Daily overview",
                "",
                Message::Page(Page::Glance),
                format!("{key}-open-glance"),
                self.settings_accent(),
            ));
        } else if self.config.widget_visible(widget) {
            rows.push(pane_link(
                "Move or resize",
                "",
                Message::ArrangeWidget(widget),
                format!("{key}-arrange"),
                self.settings_accent(),
            ));
        }
        rows.extend(self.widget_look(widget));
        container(pane_rows(rows))
            .id(cosmic::widget::Id::new("widget-state"))
            .into()
    }

    /// The style every widget shares, and this widget's glass.
    fn widget_look(&self, widget: Widget) -> [Element<'_, Message>; 2] {
        let host = self.config.widget_host(widget);
        // Clock, Weather and Calendar in Daily overview share its glass.
        let glass = if host == widget {
            self.inherited_finish(host)
        } else if let Some(glass) = self.config.rain.finishes.individual(host) {
            format!("Daily overview · {}", glass.mode.title())
        } else {
            format!("Daily overview · {}", self.inherited_finish(host))
        };
        [
            pane_link(
                "Widget style",
                self.shared_style_name(),
                Message::OpenWidgetStyle,
                "widget-shared-style".into(),
                self.settings_accent(),
            ),
            self.search_target(
                "widget-glass-finish",
                pane_link(
                    "Widget glass",
                    glass,
                    Message::Rain(crate::settings::rain::Edit::OpenWidgetFinish(host)),
                    "choose-widget-finish".into(),
                    self.settings_accent(),
                ),
            ),
        ]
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

    /// Stacking, the display it is on and a design of its own.
    fn widget_extras(&self, widget: Widget) -> Option<Element<'_, Message>> {
        let key = widget.key();
        let mut rows = Vec::new();
        if self.config.widget_host(widget) == widget {
            if self.config.widget_visible(widget) {
                let targets = self.placement.stack_targets(widget);
                if !targets.is_empty() {
                    let choices = targets.iter().map(|w| w.title()).collect::<Vec<_>>();
                    let picker = cosmic::widget::dropdown(choices, None, move |i| {
                        Message::StackWith(widget, targets[i])
                    })
                    .placeholder("Choose widget…");
                    rows.push(split(
                        detail("Stack with", "Put this widget and another one in the same place, and flip between them."),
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
        (!rows.is_empty()).then(|| group(None, rows))
    }
}
