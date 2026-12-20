//! The Activity island's own page: the pill on the panel and what it shows.
use super::home_picture::has_island;
use super::*;
use crate::activity_island::playground::{Demo, Input, Profile, Sample};
use crate::desktop::panels::{Anchor, PanelKind, Region};
use crate::settings::desktop::Message as Edit;

impl Settings {
    pub(in crate::settings) fn sync_activity_demo(&mut self) {
        if self.page != Page::ActivityIsland {
            self.activity_demo = None;
            return;
        }
        use crate::desktop::panels::Background as PanelColor;
        use cosmic::applet::cosmic_panel_config::CosmicPanelBackground as Background;

        let panel = self.desktop.draft(PanelKind::Panel);
        let attached = !panel.is_some_and(|p| p.islands().known().is_some_and(|i| i.enabled));
        // The sample has no panel process to supply its applet context.
        // Take the same color and opacity as the preview on Panel, including edits.
        let background = match panel.and_then(|p| p.background().known().cloned()) {
            Some(color @ (PanelColor::Dark | PanelColor::Light)) => self
                .desktop
                .bar_colors
                .resolve(&color)
                .map(Background::Color)
                .unwrap_or(if color == PanelColor::Dark {
                    Background::Dark
                } else {
                    Background::Light
                }),
            Some(PanelColor::Color(rgb)) if rgb.iter().all(|v| (0.0..=1.0).contains(v)) => {
                Background::Color(rgb)
            }
            _ => Background::ThemeDefault,
        };
        let opacity = panel
            .and_then(|p| p.opacity().known().copied())
            .filter(|alpha| alpha.is_finite())
            .unwrap_or(1.)
            .clamp(0., 1.);
        let demo = self
            .activity_demo
            .get_or_insert_with(|| Demo::new(&self.config, attached));
        demo.sync(&self.config, attached, background, opacity);
    }

    /// The standalone applet can be present while its source of live
    /// activities is stopped. Only watch for a start while that matters.
    pub(in crate::settings) fn viewing_activity_on_top(&self) -> bool {
        self.page == Page::ActivityIsland
            && self.desktop.draft(PanelKind::Panel).is_some_and(|panel| {
                panel.listed() && panel.anchor().known() == Some(&Anchor::Top) && has_island(panel)
            })
    }

    pub(super) fn activity_island_page(&self) -> Element<'_, Message> {
        let panel = self
            .desktop
            .draft(PanelKind::Panel)
            .filter(|draft| draft.listed());
        let present = panel.is_some_and(has_island);
        let on_top = self.viewing_activity_on_top();
        let stopped = on_top && self.widgets_stopped();
        let add = panel.and_then(|draft| self.add_activity_island(draft, draft.applets().known()?));
        let where_on_panel = self.island_position();
        let description = if stopped {
            "On your top panel · Start Halcyon to resume activities"
        } else if on_top {
            match where_on_panel {
                Alignment::Start => "On the left of your top panel",
                Alignment::End => "On the right of your top panel",
                Alignment::Center => "In the middle of your top panel",
            }
        } else if add.is_some() {
            "Adds to the middle of your COSMIC top panel"
        } else {
            "Music, meetings, messages and files on your top panel"
        };
        let title = heading("Activity Island", description);
        let show_help = !on_top && add.is_none();
        let mut parts = if present {
            let remove = button::standard("Remove from panel")
                .id("panel-remove-activity".into())
                .on_press_maybe(
                    (!self.native_busy && !self.desktop.drag.active())
                        .then_some(Message::DesktopEditor(Edit::ActivityApplet(false))),
                );
            // Keep Remove in the same slot when the service changes.
            // Row::with_children drops zero-size children and shifts the
            // named button's hit area on that first frame.
            let start = if stopped {
                button::suggested("Start Halcyon")
                    .id("activity-start-service".into())
                    .on_press_maybe((!self.busy).then_some(Message::Background(true)))
                    .into()
            } else {
                cosmic::widget::space().width(0).height(0).into()
            };
            let controls = cosmic::widget::Row::from_vec(vec![start, remove.into()])
                .spacing(if stopped { 8 } else { 0 });
            vec![split(title, controls.into())]
        } else if let Some(add) = add {
            vec![split(title, add)]
        } else {
            vec![title]
        };
        if show_help {
            parts.push(group(None, vec![self.island_way_on()]));
        }
        // An explicit panel setup link goes straight to its own action.
        // Normal visits start with the applet and its interactive sample.
        let setup = self.search_selected == Some(crate::settings::navigation::ISLANDS_PANEL);
        if setup {
            parts.push(self.islands_activation_card());
        }
        if let Some(demo) = self.activity_demo.as_deref() {
            parts.push(self.island_playground(demo));
        }
        parts.push(self.island_profiles());
        parts.push(self.activity_preferences());
        parts.push(self.activity_gestures());
        if !setup {
            parts.push(self.islands_activation_card());
        }
        use crate::config::edge_menu::{Action, Item};
        parts.push(group(
            Some("Edge menu"),
            vec![
                self.edge_pin_row(Item::action(Action::Timer), "island-pin-timer".into()),
                self.edge_pin_row(
                    Item::action(Action::DoNotDisturb),
                    "island-pin-quiet".into(),
                ),
            ],
        ));
        container(column::with_children(parts).spacing(16))
            .id(cosmic::widget::Id::new("activity-island"))
            .width(Length::Fill)
            .into()
    }

    fn island_position(&self) -> Alignment {
        let kind = PanelKind::Panel;
        let Some(items) = self
            .desktop
            .draft(kind)
            .and_then(|d| d.applets().known().cloned())
        else {
            return Alignment::Center;
        };
        let region = Region::ALL
            .into_iter()
            .find(|&r| {
                items
                    .list(r)
                    .iter()
                    .any(|item| item == crate::activity_island::APPLET_ID)
            })
            .unwrap_or(Region::Center);
        let order = self.desktop.screen_order(kind).regions();
        if order[0] == region {
            Alignment::Start
        } else if order[2] == region {
            Alignment::End
        } else {
            Alignment::Center
        }
    }

    fn island_profiles(&self) -> Element<'_, Message> {
        let p = &self.config.activity_island;
        let current = Profile::ALL.into_iter().find(|profile| profile.matches(p));
        let accent = self.settings_accent();
        let cards: Vec<Element<'_, Message>> = Profile::ALL
            .into_iter()
            .map(|profile| {
                let description = match profile {
                    Profile::Essential => "Music, timers, battery and privacy alerts",
                    Profile::Balanced => "Add meetings, notifications and devices",
                    Profile::Everything => "Include sound, network and device banners",
                };
                let active = Some(profile) == current;
                // The presets build on each other. Keep shared sources in
                // the same order, adding only the new groups at the end.
                let mut symbols = vec![
                    "audio-x-generic-symbolic",
                    "alarm-symbolic",
                    "battery-symbolic",
                    "camera-web-symbolic",
                ];
                if profile != Profile::Essential {
                    symbols.extend([
                        "x-office-calendar-symbolic",
                        "preferences-system-notifications-symbolic",
                        "bluetooth-active-symbolic",
                    ]);
                }
                if profile == Profile::Everything {
                    symbols.extend([
                        "audio-volume-high-symbolic",
                        "network-wireless-signal-good-symbolic",
                    ]);
                }
                let sources = row::with_children(
                    symbols
                        .into_iter()
                        .map(|name| icon::from_name(name).symbolic(true).size(16).icon().into()),
                )
                .spacing(5)
                .wrap();
                let contents = column::with_children(vec![
                    split(
                        label(profile.name(), 15., FG),
                        label(if active { "✓" } else { "" }, 15., accent),
                    ),
                    sources.into(),
                    label(description, 12., MUTED),
                ])
                .spacing(6);
                button::custom(contents)
                    .id(cosmic::widget::Id::new(format!(
                        "island-profile-{}",
                        profile.name()
                    )))
                    .name(if active {
                        format!("{}, selected", profile.name())
                    } else {
                        profile.name().to_string()
                    })
                    .description(description)
                    .padding([8, 11])
                    .width(Length::Fill)
                    .class(profiles::tile_style(active, accent))
                    .selected(active)
                    .on_press_maybe(
                        (!active && !self.busy).then_some(Message::ActivityProfile(profile)),
                    )
                    .into()
            })
            .collect();
        let tiles: Element<'_, Message> = if self.content_width() >= 510. {
            row::with_children(cards).spacing(8).into()
        } else {
            column::with_children(cards).spacing(6).into()
        };
        let header = split(
            label("Activity presets", 16., FG),
            label(
                if current.is_none() {
                    "Custom sources"
                } else {
                    "Saves immediately"
                },
                12.,
                MUTED,
            ),
        );
        self.search_target(
            "island-profiles",
            column::with_children(vec![
                header,
                tiles,
                label(
                    "Phone access, privacy settings and app rules stay the same.",
                    12.,
                    MUTED,
                ),
            ])
            .spacing(7)
            .into(),
        )
    }

    fn island_playground<'a>(&'a self, demo: &'a Demo) -> Element<'a, Message> {
        let p = &self.config.activity_island;
        let accent = self.settings_accent();
        let side = self.content_width() >= 632.;
        let tabs: Vec<Element<'_, Message>> = Sample::ALL
            .into_iter()
            .map(|sample| {
                let active = demo.sample == sample;
                let name = match sample {
                    Sample::Music => "audio-x-generic-symbolic",
                    Sample::Meeting => "x-office-calendar-symbolic",
                    Sample::Notification => "preferences-system-notifications-symbolic",
                    Sample::Transfer => "folder-download-symbolic",
                    Sample::Shelf => "folder-symbolic",
                };
                let title = label(sample.name(), 13., if active { accent } else { FG });
                let content = if side {
                    row::with_children(vec![
                        icon::from_name(name).symbolic(true).size(16).into(),
                        title,
                    ])
                    .align_y(Alignment::Center)
                    .spacing(9)
                    .into()
                } else {
                    title
                };
                button::custom(content)
                    .name(sample.name())
                    .selected(active)
                    .width(if side { Length::Fill } else { Length::Shrink })
                    .padding(if side { [8, 10] } else { [7, 8] })
                    .id(cosmic::widget::Id::new(format!(
                        "island-sample-{}",
                        sample.name()
                    )))
                    .class(nav_style(active, accent))
                    .on_press(Message::ActivitySample(Input::Try(sample)))
                    .into()
            })
            .collect();
        let tabs: Element<'_, Message> = if side {
            column::with_children(tabs).width(174.).spacing(5).into()
        } else {
            row::with_children(tabs)
                .spacing(4)
                .wrap()
                .vertical_spacing(4)
                .into()
        };
        let stage: Element<'_, Message> = if let Some((key, name)) = demo.sample.disabled(p) {
            column::with_children(vec![
                label(format!("{name} · Off"), 15., FG),
                button::standard(format!("Turn on {}", name.to_lowercase()))
                    .id("island-enable-source".into())
                    .on_press_maybe((!self.busy).then_some(Message::ActivityPreference(key, true)))
                    .into(),
            ])
            .spacing(8)
            .align_x(Alignment::Center)
            .into()
        } else if demo.muted() {
            label("Muted in App rules", 15., FG)
        } else {
            if demo.dismissed {
                button::standard(format!("Replay {}", demo.sample.name().to_lowercase()))
                    .id("island-replay".into())
                    .on_press(Message::ActivitySample(Input::Try(demo.sample)))
                    .into()
            } else {
                demo.view().map(Message::ActivitySample)
            }
        };
        // Keep the same footprint while opening, switching or dismissing
        // examples. Only the real capsule belongs on the wallpaper. Disabled
        // sources and app rules need the Settings foreground and background.
        let showing = demo.sample.disabled(p).is_none() && !demo.muted() && !demo.dismissed;
        let pane = container(stage)
            .width(Length::Fill)
            .align_x(if showing {
                self.island_position()
            } else {
                Alignment::Center
            })
            .center_y(if demo.sample == Sample::Shelf {
                210.
            } else {
                184.
            })
            .into();
        let preview = container(if showing {
            self.preview_stage_padded(pane, 0)
        } else {
            pane
        })
        .width(Length::Fill)
        .id("home-glance-activity-island")
        .into();
        let caption = if demo.sample.disabled(p).is_some() {
            "Turning this on also changes your saved island settings."
        } else {
            demo.description()
        };
        let mut top = row::with_children(vec![
            label("Try Activity Island", 16., FG),
            pill("Sample data", MUTED),
            cosmic::widget::space().width(Length::Fill).into(),
        ])
        .align_y(Alignment::Center)
        .spacing(10);
        if showing {
            top = top.push(
                button::text(if demo.open { "Collapse" } else { "Expand" })
                    .id("island-sample-toggle".into())
                    .on_press(Message::ActivitySample(Input::Open(!demo.open))),
            );
        }
        let stage = column::with_children(vec![
            preview,
            container(label(caption, 13., MUTED))
                .center_x(Length::Fill)
                .into(),
        ])
        .spacing(7)
        .width(Length::Fill);
        let center: Element<'_, Message> = if side {
            row::with_children(vec![tabs, stage.into()])
                .align_y(Alignment::Center)
                .spacing(10)
                .into()
        } else {
            column::with_children(vec![tabs, stage.into()])
                .spacing(10)
                .into()
        };
        let body = column::with_children(vec![top.into(), center]).spacing(7);
        self.search_target(
            "island-playground",
            container(body)
                .width(Length::Fill)
                .class(cosmic::theme::Container::Card)
                .padding([10, 14])
                .into(),
        )
    }

    /// The island isn't on the panel: the reason in plain words and what
    /// to do. A top panel adds it here; a panel on another edge moves to the
    /// top here, with the Panel page's own Screen edge setting.
    fn island_way_on(&self) -> Element<'_, Message> {
        let idle = !self.native_busy && !self.desktop.drag.active();
        let open_panel = |state: &'static str| {
            self.link_row_state(
                "Not on your panel",
                state,
                Message::Page(Page::DesktopPanel),
                "island-open-panel".into(),
            )
        };
        let Some(draft) = self.desktop.draft(PanelKind::Panel) else {
            return open_panel("The island sits in the middle of a top panel.");
        };
        if !draft.listed() {
            return split(
                detail_state(
                    "Your top panel is off",
                    "The Activity Island needs a top panel. Turn it on in COSMIC Settings.",
                ),
                button::text("Open COSMIC Settings ↗")
                    .id(cosmic::widget::Id::new("island-panel-settings"))
                    .on_press(Message::OpenDesktop(PanelKind::Panel.system_page()))
                    .into(),
            );
        }
        match draft.anchor().known() {
            Some(&edge) if edge != Anchor::Top => split(
                detail_state(
                    format!("Your panel is on the {} edge", edge.title().to_lowercase()),
                    "The Activity Island needs a top panel.",
                ),
                button::standard("Move panel to the top")
                    .id(cosmic::widget::Id::new("island-move-panel"))
                    .on_press_maybe(
                        idle.then_some(Message::DesktopEditor(Edit::Anchor(Anchor::Top))),
                    )
                    .into(),
            ),
            _ if !self
                .desktop
                .catalog
                .known(crate::activity_island::APPLET_ID) =>
            {
                open_panel("The panel can’t find the Activity Island applet.")
            }
            Some(_) => {
                open_panel("The panel’s items can’t be edited here. See them on the Panel page.")
            }
            None => open_panel("Set the panel’s Screen edge to Top, then add it."),
        }
    }
}
