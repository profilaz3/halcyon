use super::*;
use cosmic::Apply;

/// How strongly a found row is tinted with the accent.
const SEARCH_TINT: f32 = 0.1;

impl Settings {
    pub(super) fn sidebar_links(
        &self,
        root: Page,
    ) -> Vec<(&'static str, &'static str, bool, Message)> {
        if root == Page::General {
            return AppSettingsPage::ALL
                .into_iter()
                .map(|section| {
                    (
                        section.key(),
                        section.title(),
                        self.page == root && self.app_settings_page == section,
                        Message::SidebarSection(section),
                    )
                })
                .collect();
        }
        let pages: Vec<_> = if root == Page::DesktopMenu {
            crate::settings::navigation::DESKTOP_GROUPS
                .iter()
                .flat_map(|(_, pages)| pages.iter())
                .map(|&(page, _)| page)
                .collect()
        } else if root == Page::AppearanceMenu {
            std::iter::once(Page::Themes)
                .chain(
                    crate::settings::navigation::APPEARANCE_PAGES
                        .iter()
                        .map(|&(page, _)| page),
                )
                .collect()
        } else {
            let mut pages: Vec<_> = Page::ALL
                .into_iter()
                .filter(|page| *page != root && page.canonical() == *page && page.menu() == root)
                .collect();
            pages.sort_by_key(|page| page.nav_title());
            pages
        };
        // A nested editor highlights the nearest destination the submenu offers.
        let mut active = self
            .page
            .canonical()
            .navigation_owner(self.rain.glass_editor);
        while !pages.contains(&active) {
            let Some(parent) = active.parent() else { break };
            active = parent;
        }
        pages
            .into_iter()
            .map(|page| {
                (
                    page.key(),
                    page.nav_title(),
                    active == page,
                    Message::SidebarPage(page),
                )
            })
            .collect()
    }

    pub(super) fn search_target<'a>(
        &'a self,
        id: &str,
        content: Element<'a, Message>,
    ) -> Element<'a, Message> {
        let selected = self.search_selected.is_some_and(|hit| hit.anchor() == id);
        let accent = self.settings_accent();
        // Leave enough room between the highlight and the first glyph,
        // and between its rounded corners and the last control.
        container(content)
            .padding(if selected { [6, 10] } else { [0, 0] })
            .id(cosmic::widget::Id::new(id.to_owned()))
            .width(Length::Fill)
            .class(cosmic::theme::Container::custom(move |_| {
                cosmic::iced::widget::container::Style {
                    background: selected.then_some(Background::Color(Color {
                        a: SEARCH_TINT,
                        ..accent
                    })),
                    border: Border {
                        color: if selected { accent } else { Color::TRANSPARENT },
                        width: if selected { 2. } else { 0. },
                        radius: 12.into(),
                    },
                    ..Default::default()
                }
            }))
            .into()
    }
    pub(super) fn page_settings_advanced<'a>(
        &'a self,
        page: Page,
        children: Vec<Element<'a, Message>>,
    ) -> Element<'a, Message> {
        let open = self.advanced_open(page);
        // Say what is inside, so nobody has to open it to find out.
        let title = match page {
            Page::Calendar => "Sync and sign-in setup",
            Page::Weather => "Dew point and how often it updates",
            Page::Clock | Page::Projects | Page::Devbox => "How often it updates",
            Page::Appearance
                if self
                    .config
                    .materials
                    .effective(crate::materials::Target::Widgets)
                    .is_none() =>
            {
                "Widget corners, opacity and outline"
            }
            Page::Appearance => "Widget corners",
            _ => "More options",
        };
        let mut rows = vec![
            button::custom(split(
                label(title, 14., FG),
                icon::from_name(if open {
                    "go-up-symbolic"
                } else {
                    "go-down-symbolic"
                })
                .size(16)
                .icon()
                .into(),
            ))
            .class(nav_style(false, self.settings_accent()))
            .width(Length::Fill)
            // Same inset as card rows, like every fold-open section.
            .padding([4, 10])
            .on_press(Message::ToggleAdvanced(page))
            .into(),
        ];
        let mut body = vec![separator()];
        body.extend(children);
        rows.push(super::reveal::reveal(
            container(column::with_children(body).spacing(10))
                .padding([10, 0, 0, 0])
                .into(),
            open,
            self.config.settings_animations && self.system_animations,
        ));
        self.search_target(
            "settings-advanced",
            pages::section(vec![column::with_children(rows).into()]),
        )
    }

    pub(super) fn navigation_header(&self) -> Element<'_, Message> {
        let mut items = Vec::new();
        let searching = !self.search_query.trim().is_empty() || self.search_open;
        let mut top: Vec<Element<'_, Message>> = Vec::new();
        // Back goes where Alt+← goes and names it: the page you came from,
        // or where this one sits. A page opened from the sidebar has none.
        if let Some((title, message)) = self.up_link().filter(|_| !searching) {
            top.push(
                button::text(title)
                    .id(cosmic::widget::Id::new("settings-back"))
                    .leading_icon(icon::from_name("go-previous-symbolic").size(16))
                    .apply(|control| {
                        // Leaving the arranging view keeps its changes; it
                        // isn't a step back, so Alt+← doesn't do it.
                        let tip = if matches!(message, Message::Back) {
                            "Back (Alt+←)"
                        } else {
                            "Done arranging"
                        };
                        super::tip::tip(control.on_press(message), tip)
                    }),
            );
        }
        if !searching && self.inline_bar_title() {
            top.push(self.desktop_dock_header());
        }
        if !searching {
            top.extend(self.page_title());
        }
        if !top.is_empty() {
            items.push(
                row::with_children(top)
                    .spacing(6)
                    .align_y(Alignment::Center)
                    .into(),
            );
        }
        if !searching && !self.page.destinations().is_empty() {
            items.push(self.destination_switcher());
        }
        if let Some(problem) = &self.session_drafts.error {
            items.push(label(
                format!(
                    "Draft recovery: {}",
                    crate::desktop::store::message::plain_failure(problem)
                ),
                11.,
                Color::from_rgb8(245, 149, 138),
            ));
        }
        container(column::with_children(items).spacing(4))
            .padding([8, 20, 0, 20])
            .width(Length::Fill)
            .into()
    }

    /// Browse, Saved, Mix and Schedules: flat tabs of one root.
    fn setups_tabs(&self) -> Element<'_, Message> {
        use crate::settings::profiles::Message as Edit;
        let accent = self.settings_accent();
        let editor = &self.profiles;
        let on_list = self.page == Page::DesktopProfiles;
        let mix = on_list && editor.mix.is_some();
        let kept = self.kept_previews();
        let tab = |title: &'static str,
                   id: &'static str,
                   selected: bool,
                   waiting: bool,
                   message: Message|
         -> Element<'_, Message> {
            let mut parts = vec![label(title, 14., if selected { FG } else { MUTED })];
            if waiting {
                parts.push(dot(accent, 6.));
            }
            button::custom(
                row::with_children(parts)
                    .spacing(6)
                    .align_y(Alignment::Center),
            )
            .id(cosmic::widget::Id::new(id))
            .class(nav_style(selected, accent))
            .selected(selected)
            .padding([7, 10])
            .on_press(message)
            .into()
        };
        let waiting = |target: &dyn Fn(&crate::settings::navigation::KeptTarget) -> bool| {
            kept.iter().any(|item| target(&item.target))
        };
        row::with_children(vec![
            tab(
                "Browse",
                "setups-explore",
                on_list && !mix && !editor.saved_collection,
                waiting(&|t| matches!(t, crate::settings::navigation::KeptTarget::Setup(_))),
                Message::SetupsTab(false),
            ),
            tab(
                "Saved",
                "setups-saved",
                on_list && !mix && editor.saved_collection,
                false,
                Message::SetupsTab(true),
            ),
            tab(
                "Mix",
                "mix-start",
                mix,
                false,
                Message::Profiles(Edit::MixStart),
            ),
            tab(
                Page::DesktopAutomation.title(),
                "destination-desktop-automation",
                !on_list,
                waiting(&|t| {
                    matches!(
                        t,
                        crate::settings::navigation::KeptTarget::Adaptive
                            | crate::settings::navigation::KeptTarget::Page(
                                Page::DesktopAutomation
                            )
                    )
                }),
                Message::FlatPage(Page::DesktopAutomation),
            ),
        ])
        .spacing(4)
        .wrap()
        .into()
    }

    fn destination_switcher(&self) -> Element<'_, Message> {
        if self.page.sidebar() == Page::DesktopProfiles {
            return self.setups_tabs();
        }
        let current = if self.page.destinations().contains(&self.page) {
            self.page
        } else {
            self.page.nav()
        };
        row::with_children(
            self.page
                .destinations()
                .iter()
                .map(|&page| {
                    let selected = current == page;
                    let mut parts = vec![label(
                        page.nav_title(),
                        14.,
                        if selected { FG } else { MUTED },
                    )];
                    if self.kept_previews().iter().any(|item| {
                        matches!(
                            (&item.target, page),
                            (
                                crate::settings::navigation::KeptTarget::Colors,
                                Page::Themes
                            ) | (
                                crate::settings::navigation::KeptTarget::Setup(_),
                                Page::DesktopProfiles
                            ) | (
                                crate::settings::navigation::KeptTarget::Adaptive,
                                Page::DesktopAutomation
                            )
                        ) || item.target == crate::settings::navigation::KeptTarget::Page(page)
                    }) {
                        parts.push(dot(self.settings_accent(), 6.));
                    }
                    button::custom(
                        row::with_children(parts)
                            .spacing(6)
                            .align_y(Alignment::Center),
                    )
                    .id(cosmic::widget::Id::new(format!(
                        "destination-{}",
                        page.key()
                    )))
                    .class(nav_style(selected, self.settings_accent()))
                    .selected(selected)
                    .padding([7, 10])
                    .on_press(Message::FlatPage(page))
                    .into()
                })
                .collect::<Vec<_>>(),
        )
        .spacing(4)
        .wrap()
        .into()
    }

    pub(super) fn search_results_page(&self) -> Element<'_, Message> {
        let super::super::navigation::Matches { hits: matches, partial } =
            super::super::navigation::find(&self.search_query);
        let mut rows = vec![heading("Find a setting", "")];
        if self.collapsed_rail() {
            let mut search =
                cosmic::widget::text_input::search_input("Search settings", &self.search_query)
                    .id(super::super::navigation::search_id())
                    .on_input(Message::SearchSettings)
                    .on_submit(|_| Message::SearchFirst)
                    .width(Length::Fill);
            if !self.search_query.is_empty() {
                search = search.on_clear(Message::SearchSettings(String::new()));
            }
            rows.push(
                row::with_children(vec![
                    search.into(),
                    button::text("Close search")
                        .id("close-settings-search".into())
                        .on_press(Message::Back)
                        .into(),
                ])
                .spacing(8)
                .align_y(Alignment::Center)
                .into(),
            );
        }
        if matches.is_empty() && !self.search_query.trim().is_empty() {
            rows.push(label(
                format!(
                    "No results for “{}”. Try fewer words or a different name.",
                    self.search_query.trim()
                ),
                14.,
                MUTED,
            ));
        } else if partial {
            rows.push(label(
                "Closest matches for part of your search.",
                14.,
                MUTED,
            ));
        }
        for hit in matches {
            rows.push(
                button::custom(split(
                    row::with_children(vec![
                        dot(self.settings_accent(), 8.),
                        detail_state(hit.label, hit.crumb()),
                    ])
                    .spacing(12)
                    .align_y(Alignment::Center)
                    .into(),
                    icon::from_name("go-next-symbolic").size(16).icon().into(),
                ))
                .class(nav_style(false, self.settings_accent()))
                .padding(14)
                .width(Length::Fill)
                .on_press(Message::SearchResult(hit))
                .into(),
            );
        }
        column::with_children(rows).spacing(10).into()
    }

    /// Each waiting change has one decision: use it, or keep what's on
    /// screen. Its values open only for someone who wants to edit them.
    pub(super) fn pending_changes_page(&self) -> Element<'_, Message> {
        let kept = self.not_applied_section();
        let mut rows = vec![heading(
            "Unfinished changes",
            if self.recovery_sheet.rows.is_empty() && kept.is_some() {
                "Resume a draft to review it before applying."
            } else if self.recovery_sheet.rows.is_empty() {
                ""
            } else {
                "Review changes left over from the last update. Your desktop stays as it is until you choose."
            },
        )];
        for (index, proposal) in self.recovery_sheet.rows.iter().enumerate() {
            let mut parts = vec![detail_state(proposal.kind.title(), &proposal.summary)];
            if let Some(problem) = &proposal.problem {
                parts.push(label(problem, 12., desktop::ERROR));
            }
            let fields = proposal.fields();
            if proposal.editing {
                for (field, (name, value)) in fields.iter().cloned().enumerate() {
                    parts.push(split(
                        label(name, 13., FG),
                        cosmic::widget::text_input("#RRGGBB", value)
                            .on_input(move |text| Message::RecoveryText(index, field, text))
                            .width(180)
                            .into(),
                    ));
                }
            }
            let mut actions = vec![
                button::text("Keep what’s on screen")
                    .id(cosmic::widget::Id::new(format!("pending-keep-{index}")))
                    .on_press(Message::RecoveryDiscard(index))
                    .into(),
            ];
            // Colors are edited here; other forms open on their own page.
            if !fields.is_empty() {
                actions.push(
                    button::text(if proposal.editing {
                        "Hide values"
                    } else {
                        "Edit values"
                    })
                    .id(cosmic::widget::Id::new(format!("pending-edit-{index}")))
                    .on_press(Message::RecoveryEdit(index, !proposal.editing))
                    .into(),
                );
            } else if proposal.problem.is_some() {
                actions.push(
                    button::text("Edit values")
                        .id(cosmic::widget::Id::new(format!("pending-edit-{index}")))
                        .on_press(Message::RecoveryOpen(index))
                        .into(),
                );
            }
            parts.push(split(
                row::with_children(actions).spacing(8).wrap().into(),
                button::suggested("Use this choice")
                    .id(cosmic::widget::Id::new(format!("pending-use-{index}")))
                    .on_press(Message::RecoveryApplyOne(index))
                    .into(),
            ));
            rows.push(group(None, parts));
        }
        if let Some(section) = kept {
            rows.push(section);
        } else if self.recovery_sheet.rows.is_empty() {
            rows.push(group(
                None,
                vec![detail_state(
                    "Nothing waiting",
                    "This appears only if an update or change was interrupted.",
                )],
            ));
        }
        column::with_children(rows).spacing(12).into()
    }

    /// Keep the footer shortcut on pages without a way back to this draft.
    /// The setup card or recovery row already names it and offers Resume.
    fn page_has_resume(&self, target: &crate::settings::navigation::KeptTarget) -> bool {
        use crate::settings::navigation::KeptTarget;
        if self.search_open || !self.search_query.trim().is_empty() {
            return false;
        }
        let setup = self.setup_kept && *target == KeptTarget::SetupChoices;
        match self.page {
            Page::Changes | Page::PendingChanges => self
                .kept_previews()
                .iter()
                .any(|item| &item.target == target),
            Page::Home if setup => self.home_edit.look.is_none(),
            Page::Overview if setup => !self.canvas_visible(),
            _ => false,
        }
    }

    pub(super) fn simple_status(&self) -> Element<'_, Message> {
        if let Some(review) = &self.undo_review {
            // Names keep their case: "Undo look “Paper”", not "paper".
            let summary = self.latest_summary().filter(|s| s.id == review.id());
            let mut lines = vec![label(
                &format!(
                    "Some of these settings were changed after {}. Choose what to keep.",
                    crate::settings::support::change_name(summary, &review.label)
                ),
                13.,
                desktop::WARN,
            )];
            // Each in its page's words: "Between items: now 9 px, was 4 px".
            lines.extend(
                review
                    .conflicts
                    .iter()
                    .take(3)
                    .map(|conflict| label(conflict, CAPTION, Color::from_rgb8(170, 175, 184))),
            );
            lines.push(
                row::with_children(vec![
                    button::text("Not now")
                        .id("undo-not-now".into())
                        .on_press(Message::UndoReviewLater)
                        .into(),
                    button::text("Don’t undo anything")
                        .id("undo-keep-current".into())
                        .on_press(Message::ResolveUndoShown(review.clone(), false))
                        .into(),
                    button::suggested("Undo the rest, keep the changed ones")
                        .id("undo-reviewed".into())
                        .on_press(Message::ResolveUndoShown(review.clone(), true))
                        .into(),
                ])
                .spacing(8)
                .wrap()
                .into(),
            );
            // Keeping everything settles the Undo; Not now leaves it.
            lines.push(label(
                "Don’t undo anything also removes this Undo.",
                CAPTION,
                Color::from_rgb8(170, 175, 184),
            ));
            return container(column::with_children(lines).spacing(6))
                .padding([8, 22])
                .width(Length::Fill)
                .into();
        }
        if let Some((id, page)) = self.undo_elsewhere_shown() {
            // Ctrl+Z on a page that didn't make the latest change.
            return container(
                row::with_children(vec![
                    container(label(
                        &format!("The latest change was on {}", page.title()),
                        12.,
                        MUTED,
                    ))
                    .id("settings-undo-elsewhere")
                    .width(Length::Fill)
                    .into(),
                    button::text("Open Changes")
                        .id("undo-elsewhere-changes".into())
                        .on_press(Message::OpenRoot(Page::Changes))
                        .into(),
                    button::text("Undo it")
                        .id("undo-elsewhere".into())
                        .leading_icon(icon::from_name("edit-undo-symbolic").size(14))
                        .on_press(Message::UndoDesktopShown(Some(id)))
                        .into(),
                ])
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding([8, 22])
            .width(Length::Fill)
            .into();
        }
        // There the picture itself shows a change arrive.
        let quiet = self.page.undo_on_top();
        if self.native_busy && !quiet {
            // The rendered target stays visible while a write finishes; it is
            // admitted in order and refuses if that write makes it stale.
            let mut items = vec![
                container(label(&self.status, 12., MUTED))
                    .id("settings-saving")
                    .width(Length::Fill)
                    .into(),
            ];
            items.extend(self.page_undo_button());
            return container(
                row::with_children(items)
                    .spacing(8)
                    .align_y(Alignment::Center),
            )
            .padding([8, 22])
            .width(Length::Fill)
            .into();
        }
        let error = self.page_error();
        let mut items: Vec<Element<'_, Message>> = Vec::new();
        let mut empty = true;
        let progress = self
            .page_notice()
            .filter(|notice| {
                use crate::settings::desktop::Notice;
                matches!(notice, Notice::Busy(_) | Notice::Warning(_))
            });
        if let Some(error) = error {
            empty = false;
            items.push(self.error_line(error));
        } else if let Some(notice) = progress {
            empty = false;
            items.push(
                container(label(notice.text(), 12., MUTED))
                    .id("settings-progress")
                    .width(Length::Fill)
                    .into(),
            );
            if notice.suggests_islands_setup() {
                items.push(
                    button::text("Panel setup")
                        .id("saved-islands-setup".into())
                        .on_press(Message::SearchResult(
                            crate::settings::navigation::ISLANDS_PANEL,
                        ))
                        .into(),
                );
            }
        } else if let Some((note, target)) = &self.kept_note
            && !self.page_has_resume(target)
        {
            empty = false;
            items.push(
                container(label(note, 12., MUTED))
                    .width(Length::Fill)
                    .into(),
            );
            items.push(
                button::text("Resume")
                    .id(cosmic::widget::Id::new("settings-resume"))
                    .on_press(Message::ResumeKept(target.clone()))
                    .into(),
            );
        } else {
            // A kept unfinished layout says so rather than "Saved", on a
            // quiet page too: nobody just made that change.
            let kept = self.layout_kept.is_some()
                && self.last_desktop_change.as_ref().map(|(_, _, id)| id)
                    == self.layout_kept.as_ref();
            let fresh = self
                .latest_change_name()
                .filter(|_| self.latest_change_fresh() && (kept || !quiet))
                .map(|name| {
                    if kept {
                        crate::settings::placement::KEPT_LAYOUT.to_string()
                    } else {
                        format!("Saved · {}", crate::settings::support::capitalized(&name))
                    }
                });
            if let Some(status) = fresh {
                empty = false;
                // The latest save opens the full list of changes.
                items.push(
                    container(
                        // Reads as the quiet status line it replaces.
                        button::custom(label(status, 12., MUTED))
                            .id(cosmic::widget::Id::new("settings-saved-changes"))
                            .class(cosmic::theme::Button::Text)
                            .padding([2, 4])
                            .on_press(Message::OpenRoot(Page::Changes)),
                    )
                    .width(Length::Fill)
                    .into(),
                );
            } else {
                items.push(container(label("", 12., MUTED)).width(Length::Fill).into());
            }
        }
        if let Some(undo) = self.page_undo_button() {
            empty = false;
            items.push(undo);
        }
        // Nothing to say: no empty bar at the bottom of the page.
        if empty {
            return cosmic::iced::widget::space().height(0).into();
        }
        container(
            row::with_children(items)
                .spacing(8)
                .align_y(Alignment::Center),
        )
        .padding([8, 22])
        .width(Length::Fill)
        .into()
    }

    /// A failure in plain words, with its technical text one click away.
    pub(super) fn error_line<'a>(&'a self, error: &'a str) -> Element<'a, Message> {
        let line = label(error, 12., desktop::ERROR);
        // Try again, where it can work, for the footer's own error.
        let retry = self
            .footer_failure()
            .filter(|failure| failure.retry.is_some() && self.page_error() == Some(error))
            .map(|_| {
                button::text("Try again")
                    .id(cosmic::widget::Id::new("settings-error-retry"))
                    .on_press_maybe((!self.busy).then_some(Message::FooterRetry))
                    .into()
            });
        let details = self.page_error_details();
        if details.is_none() && retry.is_none() {
            return container(line).width(Length::Fill).into();
        }
        let open = details.is_some() && self.error_details.as_deref() == details;
        let mut first: Vec<Element<'a, Message>> = vec![container(line).width(Length::Fill).into()];
        first.extend(retry);
        if details.is_some() {
            first.push(
                button::text(if open { "Hide details" } else { "Details" })
                    .id(cosmic::widget::Id::new("settings-error-details"))
                    .class(cosmic::theme::Button::Text)
                    .padding([2, 4])
                    .on_press(Message::ToggleErrorDetails)
                    .into(),
            );
        }
        let mut lines = vec![
            row::with_children(first)
                .spacing(8)
                .align_y(Alignment::Center)
                .into(),
        ];
        if let Some(details) = details.filter(|_| open) {
            lines.push(label(details, 11., MUTED));
        }
        container(column::with_children(lines).spacing(4))
            .width(Length::Fill)
            .into()
    }

    /// The latest change's summary, when it is the change Undo targets.
    fn latest_summary(&self) -> Option<&crate::desktop::store::activity::Summary> {
        let (_, _, id) = self.last_desktop_change.as_ref()?;
        self.last_desktop_summary.as_ref().filter(|s| s.id == *id)
    }
    /// The latest change as the footer names it (see `support::change_name`).
    fn latest_change_name(&self) -> Option<String> {
        let (_, label, _) = self.last_desktop_change.as_ref()?;
        Some(crate::settings::support::change_name(self.latest_summary(), label))
    }
    /// Made since this page opened (page changes reset the baseline).
    fn latest_change_fresh(&self) -> bool {
        self.last_desktop_change
            .as_ref()
            .is_some_and(|(_, _, id)| self.undo_baseline.as_ref() != Some(id))
    }
    /// The page the latest change belongs to, as Changes files it.
    fn latest_change_page(&self) -> Option<Page> {
        let (owner, label, _) = self.last_desktop_change.as_ref()?;
        Some(match self.latest_summary() {
            Some(summary) => crate::settings::support::change_page(summary),
            None => crate::settings::support::owner_page(
                Some(*owner),
                crate::desktop::store::activity::Applied::of_label(label),
                None,
            ),
        })
    }
    /// After Ctrl+Z on a page that didn't make the latest change: that
    /// change and its page, while it is still the latest and nothing more
    /// pressing fills the footer.
    pub(in crate::settings) fn undo_elsewhere_shown(&self) -> Option<(String, Page)> {
        let (_, _, id) = self.last_desktop_change.as_ref()?;
        if self.undo_elsewhere.as_ref() != Some(id)
            || self.owns_latest_change()
            || self.native_busy
            || self.page_error().is_some()
        {
            return None;
        }
        Some((id.clone(), self.latest_change_page()?))
    }
    /// Whether this page made the latest change: made here since it opened,
    /// or recorded for this page. Only here do Ctrl+Z and the footer undo
    /// it; elsewhere Changes does.
    pub(in crate::settings) fn owns_latest_change(&self) -> bool {
        if self.last_desktop_change.is_none() {
            return false;
        }
        if self.latest_change_fresh() {
            return true;
        }
        let Some(page) = self.latest_change_page() else {
            return false;
        };
        // Widget pages share the Widgets root but are pages of their own.
        // Wallpaper and Weather apply one draft, so either undoes it.
        if page.edits_wallpaper() {
            self.page.edits_wallpaper()
        } else if page.sidebar() == Page::Overview {
            page.canonical() == self.page.canonical()
        } else {
            page.undo_group() == self.page.undo_group()
        }
    }

    /// The same target Ctrl+Z uses, on the page that owns it; local scopes
    /// draw their own Undo.
    pub(in crate::settings) fn page_undo_button(&self) -> Option<Element<'_, Message>> {
        let (id, name) = self.page_undo().filter(|_| !self.page.undo_on_top())?;
        Some(
            button::text(format!("Undo {name}"))
                .id(cosmic::widget::Id::new("settings-undo"))
                .leading_icon(icon::from_name("edit-undo-symbolic").size(14))
                .on_press(Message::UndoDesktopShown(Some(id)))
                .into(),
        )
    }

    /// The change this page's Undo takes back, and its name.
    pub(in crate::settings) fn page_undo(&self) -> Option<(String, String)> {
        let crate::settings::navigation::UndoTarget::Desktop(id, _) = self.undo_target() else {
            return None;
        };
        self.owns_latest_change().then_some(())?;
        Some((id, self.latest_change_name()?))
    }

    /// The accent bar of a preview screen: one Undo, Discard and one named Apply.
    pub(in crate::settings) fn preview_bar<'a>(
        &'a self,
        status: Element<'a, Message>,
        can_undo: bool,
        extra: Vec<Element<'a, Message>>,
        discard: Message,
        discard_id: &'static str,
        apply: Element<'a, Message>,
    ) -> Element<'a, Message> {
        // Each action sits in an unnamed slot (see `slot`), so a named button
        // that comes or goes never shifts its neighbours onto the wrong state.
        let slot = super::slot;
        let undo = slot(
            button::text("Undo")
                .id(cosmic::widget::Id::new("preview-undo"))
                .leading_icon(icon::from_name("edit-undo-symbolic").size(14))
                .on_press_maybe((can_undo && !self.native_busy).then_some(Message::UndoPreviewStep))
                .into(),
        );
        // Keep the optional action group in its own stable slot. Saving a
        // Mix removes its Save button; Discard and Apply must not inherit the
        // state of the old named neighbour when that happens.
        let extras = slot(row::with_children(extra).spacing(8).wrap().into());
        let discard = slot(
            // The builder is an edit mode, like arranging: it cancels.
            button::text(if discard_id == "recipe-discard" {
                "Cancel"
            } else if discard_id == "studio-close" {
                "Close"
            } else {
                "Discard"
            })
                .id(cosmic::widget::Id::new(discard_id))
                .on_press_maybe((!self.native_busy).then_some(discard))
                .into(),
        );
        let apply = slot(apply);
        let status: Element<'a, Message> = container(status).width(Length::Fill).into();
        // At enlarged text sizes the compact rail leaves less room than the
        // normal minimum window. Keep Apply's full label and hit target intact.
        let actions: Element<'a, Message> = if self.content_width() < 640. {
            column::with_children(vec![
                row::with_children(vec![status, extras])
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .into(),
                row::with_children(vec![
                    undo,
                    cosmic::widget::space().width(Length::Fill).into(),
                    discard,
                    apply,
                ])
                .spacing(8)
                .align_y(Alignment::Center)
                .into(),
            ])
            .spacing(6)
            .into()
        } else {
            row::with_children(vec![status, undo, extras, discard, apply])
                .spacing(8)
                .align_y(Alignment::Center)
                .into()
        };
        container(actions)
            .padding([10, 18])
            .width(Length::Fill)
            .into()
    }

    /// The notice the footer shows: a failure, work in progress or a
    /// warning. Done notices are said by the Saved line instead.
    fn page_notice(&self) -> Option<&crate::settings::desktop::Notice> {
        use crate::settings::desktop::Notice;
        let notices = match self.page {
            // The bars save together: Panel's Islands gap and the island's
            // Add Activity island report here as the Dock's edits do.
            Page::Bars | Page::DesktopDock | Page::DesktopPanel | Page::ActivityIsland => {
                [self.desktop.notice.as_ref(), None, None]
            }
            Page::DesktopAppearance => [self.system_appearance.notice.as_ref(), None, None],
            Page::DesktopWindows => [self.windows.notice(), self.workspaces.notice(), None],
            Page::DesktopWorkspaces => [self.workspaces.notice(), None, None],
            Page::DesktopIcons => [self.desktop_icons.notice(), None, None],
            Page::DesktopWindowRules => [self.window_rules.notice(), None, None],
            Page::DesktopShortcuts => [self.shortcuts.notice(), None, None],
            Page::DesktopProfiles => [self.profiles.notice.as_ref(), None, None],
            Page::DesktopAutomation => [self.automation.notice.as_ref(), None, None],
            Page::AdaptiveLooks => [
                self.automation.notice.as_ref(),
                self.profiles.notice.as_ref(),
                None,
            ],
            Page::Themes => [
                self.profiles.notice.as_ref(),
                self.system_appearance.notice.as_ref(),
                self.wallpaper.notice(),
            ],
            Page::DesktopWallpaper | Page::WeatherEffects | Page::Appearance => {
                [self.wallpaper.notice(), None, None]
            }
            _ => [None, None, None],
        };
        let mut notices = notices.into_iter().flatten();
        // A failure on any part of the page comes before progress.
        notices
            .clone()
            .find(|notice| matches!(notice, Notice::Error(_)))
            .or_else(|| notices.find(|notice| !matches!(notice, Notice::Done(_))))
    }
    /// The failure the footer shows, as a plain sentence.
    pub(super) fn page_error(&self) -> Option<&str> {
        use crate::settings::desktop::Notice;
        match self.page_notice() {
            Some(notice @ Notice::Error(_)) => Some(notice.text()),
            _ => None,
        }
        .or_else(|| self.error.then_some(self.status.as_str()))
    }
    /// The technical text behind the footer's error, for Details.
    pub(in crate::settings) fn page_error_details(&self) -> Option<&str> {
        use crate::settings::desktop::Notice;
        match self.page_notice() {
            Some(notice @ Notice::Error(_)) => notice.details(),
            _ => self.footer_failure()?.details.as_deref(),
        }
    }
}
