//! Appearance: how every widget looks, on one page beside a small picture of
//! the desktop. Each choice applies at once, with Undo in the title. A
//! setting that the style in use ignores is left out.
use super::home_picture::Picks;
use super::looks_page::{AROUND, Control, FROM_STYLE, GAP, NOTE, TITLE, controls, percent};
use super::*;
use crate::desktop_theme::{Shadow, Surface};
use crate::materials::Kind;
use crate::settings::corners::Step;
use crate::settings::navigation::APPEARANCE_PAGES;
use cosmic::widget::dropdown;

/// The tallest one setting's line may be.
const LINE_HEIGHT: f32 = 48.;

/// A choice from a short list, sent as the value it stands for.
fn choice<'a, T: Copy + PartialEq + Send + Sync + 'static>(
    choices: Vec<(T, String)>,
    current: T,
    message: impl Fn(T) -> Message + Send + Sync + 'static,
) -> Element<'a, Message> {
    let selected = choices.iter().position(|(value, _)| *value == current);
    let (values, names): (Vec<_>, Vec<_>) = choices.into_iter().unzip();
    dropdown(names, selected, move |index| message(values[index])).into()
}

impl Settings {
    pub(super) fn appearance_menu(&self) -> Element<'_, Message> {
        // The other pages work without Halcyon's own design, so they stay
        // reachable while it is repaired.
        if self.config.design_problem.is_some() {
            return self.appearance_links();
        }
        let mut room = self.window.height - AROUND - TITLE;
        let mut parts = Vec::new();
        if self.widgets_stopped() {
            parts.push(self.stopped_note());
            room -= NOTE + GAP;
        }
        let width = self.content_width();
        let [w, h] = self.placement.whole_screen();
        let picture = (width * 0.46).round();
        let height = (picture * h.max(1.) / w.max(1.)).clamp(120., (room * 0.45).max(120.));
        let rows = self.widget_controls(width - picture - GAP - 2.);
        let line = (room / rows.len() as f32).clamp(36., LINE_HEIGHT).floor() - 1.;
        parts.push(
            row::with_children(vec![
                column::with_children(vec![
                    container(self.home_scene(height, None, Picks::Current))
                        .id(cosmic::widget::Id::new("appearance-picture"))
                        .center_x(Length::Fill)
                        .into(),
                    self.appearance_links(),
                ])
                .spacing(GAP)
                .width(picture)
                .into(),
                container(controls(rows, line)).width(Length::Fill).into(),
            ])
            .spacing(GAP + 2.)
            .into(),
        );
        column::with_children(parts.into_iter().map(slot))
            .spacing(GAP)
            .width(Length::Fill)
            .into()
    }

    fn widget_controls(&self, width: f32) -> Vec<Control<'_>> {
        let appearance = &self.config.appearance;
        let mut rows = vec![self.accent_control(width)];
        if appearance.family.is_some() {
            let cards = vec![
                (None, FROM_STYLE.to_owned()),
                (Some(Surface::Panel), "Shown".to_owned()),
                (Some(Surface::Transparent), "Hidden".to_owned()),
            ];
            rows.push((
                "appearance-cards",
                "Cards",
                choice(cards, appearance.surface, Message::WidgetSurface),
            ));
        }
        let glass = self.config.rain.active_glass();
        if !self.config.borderless_widgets() {
            if glass.is_none() {
                rows.extend(self.background_controls());
            }
            if glass.is_none_or(|glass| glass.radius.is_none()) {
                rows.push(self.corner_control());
            }
            if glass.is_none() {
                rows.push(self.outline_control());
                // Dark glass draws no shadow under its see-through cards.
                if self
                    .config
                    .theme_roles()
                    .is_none_or(|roles| roles.dark_glass.is_none())
                {
                    rows.push(self.shadow_control());
                }
            }
        }
        rows.push((
            "contrast-assist",
            "Easier to read",
            toggler(appearance.contrast_assist)
                .on_toggle(Message::ContrastAssist)
                .into(),
        ));
        rows
    }

    /// Widget cards' corners alone, in the steps Themes uses for everything.
    /// A size set some other way is kept and shown as it is.
    fn corner_control(&self) -> Control<'_> {
        // Liquid keeps its cards at least this round.
        let least = match self.config.materials.widgets() {
            Some(finish) if finish.kind == Kind::Liquid => Step::VeryRound.widget(),
            _ => 0,
        };
        let radius = self.config.appearance.corner_radius.max(least);
        let mut steps: Vec<_> = Step::ALL
            .into_iter()
            .filter(|step| step.widget() >= least)
            .map(|step| (step.widget(), step.title().to_owned()))
            .collect();
        if !steps.iter().any(|(value, _)| *value == radius) {
            steps.push((radius, format!("{radius} px")));
        }
        (
            "widget-corners",
            "Corners",
            choice(steps, radius, Message::WidgetCorners),
        )
    }

    fn outline_control(&self) -> Control<'_> {
        (
            "appearance-outline",
            "Outline",
            percent(
                "Outline",
                0..=50,
                self.appearance_draft.border_opacity,
                Message::SaveAppearance,
                |value| Message::AppearanceValue(AppearanceControl::Border, value.into()),
            ),
        )
    }

    fn shadow_control(&self) -> Control<'_> {
        let shadows = [
            (None, FROM_STYLE),
            (Some(Shadow::None), "None"),
            (Some(Shadow::Soft), "Soft"),
            (Some(Shadow::Hard), "Hard"),
            (Some(Shadow::Glow), "Glow"),
        ]
        .map(|(value, name)| (value, name.to_owned()));
        (
            "appearance-shadow",
            "Shadow",
            choice(
                shadows.into(),
                self.config.appearance.widget_shadow,
                Message::WidgetShadow,
            ),
        )
    }

    /// The pages with more settings of this kind.
    fn appearance_links(&self) -> Element<'_, Message> {
        let mut links = Vec::new();
        if self.config.design_problem.is_none() {
            let state = self
                .config
                .rain
                .active_glass()
                .map_or("Off".to_owned(), |glass| {
                    format!("{} · sets the background", glass.mode.title())
                });
            links.push(self.link_row_state(
                "Widget glass",
                state,
                Message::Rain(crate::settings::rain::Edit::OpenGlass),
                "appearance-glass".into(),
            ));
        }
        links.extend(APPEARANCE_PAGES.iter().map(|&(page, about)| {
            self.link_row_state(page.title(), about, Message::Page(page), page.key().into())
        }));
        group(None, links)
    }
}
