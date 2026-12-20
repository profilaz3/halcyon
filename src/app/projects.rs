use super::*;
#[cfg(test)]
use cosmic::iced::mouse;
use std::collections::{BTreeMap, BTreeSet};

fn short(value: &str, count: usize) -> String {
    if value.chars().count() > count {
        format!("{}…", value.chars().take(count - 1).collect::<String>())
    } else {
        value.into()
    }
}

/// The room kept for Projects before its first reading when no earlier
/// reading is remembered: the card's cap, which two projects already fill.
const FIRST_READING_HEIGHT: f32 = 300.;
const INSET: u16 = 13;
const SECTION_GAP: u16 = 7;
const HEADER_HEIGHT: u16 = 24;
const COMPACT_ROW_HEIGHT: u16 = 34;
const BRANCH_ROW_HEIGHT: u16 = 38;
const CHROME: f32 = (2 * INSET + HEADER_HEIGHT + SECTION_GAP) as f32;

/// The height the Projects card took last time, for the same folders and
/// width, kept while the first reading runs.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub(super) struct Reserved {
    roots: Vec<String>,
    width: f32,
    height: f32,
}
impl Reserved {
    fn path() -> Option<std::path::PathBuf> {
        // Tests outside a fixture home never remember. A preview keeps the
        // file beside its own configuration.
        if cfg!(test) && std::env::var_os("HALCYON_TEST_ROOT").is_none() {
            return None;
        }
        crate::tools::state_path("projects-height.json")
    }
    pub(super) fn load() -> Option<Self> {
        let bytes = crate::tools::read_bounded(&Self::path()?, 64 * 1024).ok()??;
        serde_json::from_slice(&bytes).ok()
    }
    fn height(&self, roots: &[String], width: f32) -> Option<f32> {
        (self.roots == roots && (self.width - width).abs() < 0.5 && self.height > 0.)
            .then_some(self.height)
    }
    /// Owner-only: the file names the chosen project folders.
    fn save_at(&self, path: &std::path::Path) {
        let result = serde_json::to_vec(self)
            .map_err(|e| e.to_string())
            .and_then(|bytes| crate::tools::write_private(path, &bytes));
        if let Err(error) = result {
            eprintln!("Could not remember the Projects height: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cosmic::Application;
    use cosmic::iced::advanced::widget::Tree;

    fn project(path: &str, title: &str, identity: &str) -> data::Project {
        serde_json::from_value(serde_json::json!({
            "path": path, "name": title, "title": title, "repository_id": identity,
            "group": "projects", "branch": "main", "changed": 0, "untracked": 0,
            "conflicts": 0, "ahead": 0, "behind": 0, "upstream": false,
            "error": false, "servers": [], "recent": 0.0
        }))
        .unwrap()
    }

    /// The right column with Weather, Devbox and Projects on a 1920 x 1080
    /// desktop, for the layout evidence folder.
    fn capture_column(cards: &Cards, name: &str) {
        use cosmic::iced::widget::{pin, stack};
        let black = cosmic::theme::Container::custom(|_| cosmic::iced::widget::container::Style {
            background: Some(Background::Color(Color::BLACK)),
            ..Default::default()
        });
        let mut layers: Vec<Element<'_, Message>> = vec![
            container(cosmic::widget::Space::new())
                .width(1920.)
                .height(1080.)
                .class(black)
                .into(),
        ];
        for w in [Widget::Weather, Widget::Devbox, Widget::Projects] {
            let size = cards.widget_size(w);
            let at = cards.default_position(w);
            let view = match w {
                Widget::Weather => cards.weather_card(),
                Widget::Devbox => cards.devbox(),
                _ => cards.projects_card(),
            };
            layers.push(
                pin(container(view).width(size[0]).height(size[1]))
                    .position(cosmic::iced::Point::new(at[0], at[1]))
                    .into(),
            );
        }
        crate::native_test::Native::new(cosmic::iced::Size::new(1920., 1080.)).capture(
            stack(layers).into(),
            &cosmic::Theme::dark(),
            name,
        );
    }

    fn column(cards: &Cards) -> Vec<[f32; 4]> {
        [Widget::Weather, Widget::Devbox, Widget::Projects]
            .map(|w| {
                let [x, y] = cards.default_position(w);
                let [width, height] = cards.widget_size(w);
                [x, y, width, height]
            })
            .to_vec()
    }

    fn loaded(count: usize) -> ProjectsData {
        ProjectsData {
            updated_at: String::new(),
            projects: (0..count)
                .map(|n| {
                    project(
                        &format!("/fixture/{n}"),
                        &format!("Project {n}"),
                        &format!("repo-{n}"),
                    )
                })
                .collect(),
        }
    }

    fn column_cards() -> Cards {
        let mut config = Config::load();
        config.enabled_widgets = vec!["weather".into(), "devbox".into(), "projects".into()];
        config.project_roots = vec!["/fixture/projects".into()];
        let (mut cards, _) = Cards::init(Core::default(), config);
        super::super::look_render_tests::sample_data(&mut cards);
        cards.projects = None;
        cards
    }

    #[test]
    fn d2_the_right_column_keeps_its_place_when_projects_first_load() {
        if crate::displays::test_support::isolated(
            "app::projects::tests::d2_the_right_column_keeps_its_place_when_projects_first_load",
        ) {
            return;
        }
        // First start: nothing remembered, so the card keeps its full room.
        let mut cards = column_cards();
        let roots = cards.config.project_roots.clone();
        let reading = column(&cards);
        capture_column(&cards, "d2-projects-reading");
        let _ = cards.update(Message::Projects(roots.clone(), Ok(loaded(3))));
        capture_column(&cards, "d2-projects-loaded");
        assert_eq!(
            column(&cards),
            reading,
            "the column moved when Projects loaded"
        );
        // A failed first reading keeps the room as well.
        let mut failed = column_cards();
        let _ = failed.update(Message::Projects(roots.clone(), Err("busy".into())));
        assert_eq!(column(&failed), reading);

        // One project is shorter. The next start remembers its height.
        let _ = cards.update(Message::Projects(roots.clone(), Ok(loaded(1))));
        let one = column(&cards);
        assert!(one[2][3] < reading[2][3]);
        super::super::config_writes::flush();
        let mut restarted = column_cards();
        let remembered = column(&restarted);
        capture_column(&restarted, "d2-projects-restart-reading");
        assert_eq!(remembered, one, "a restart reserves the remembered height");
        let _ = restarted.update(Message::Projects(roots.clone(), Ok(loaded(1))));
        capture_column(&restarted, "d2-projects-restart-loaded");
        assert_eq!(column(&restarted), remembered);
        // Other folders don't borrow that height.
        restarted.config.project_roots = vec!["/elsewhere".into()];
        restarted.projects = None;
        assert_eq!(restarted.widget_size(Widget::Projects)[1], reading[2][3]);
    }

    #[test]
    fn linked_worktrees_share_one_title_and_keep_the_most_relevant_open_target() {
        let main = project(
            "/projects/Voice-Agent",
            "Voice Agent",
            "/projects/Voice-Agent/.git",
        );
        let mut active = project(
            "/worktrees/a1b2c3/Voice-Agent",
            "Voice Agent",
            "/projects/Voice-Agent/.git",
        );
        active.servers.push(data::ProjectServer {
            port: 5173,
            web: true,
        });
        let mut conflict = project(
            "/worktrees/repair-abcdef",
            "Voice Agent",
            "/projects/Voice-Agent/.git",
        );
        conflict.conflicts = 1;
        let input = [main, active, conflict];
        let groups = project_groups(&input);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].title, "Voice Agent");
        assert_eq!(groups[0].selected.path, "/worktrees/repair-abcdef");
        assert_eq!(groups[0].web_ports(), vec![5173]);
        assert_eq!(groups[0].status(), "1 conflict");
    }

    #[test]
    fn tall_projects_card_shows_every_repository_that_fits() {
        let mut cards = column_cards();
        cards.projects = Some(loaded(5));
        cards.projects_fetching = false;
        cards
            .config
            .widget_sizes
            .insert("projects".into(), [360., 680.]);
        let mut native = crate::native_test::Native::new(cosmic::iced::Size::new(360., 680.));
        let text = native.all_text(cards.projects_card());
        assert!(text.iter().any(|label| label == "Project 4"));
        assert!(!text.iter().any(|label| label == "View all 5"));
        assert!(native.scrollables(cards.projects_card()).is_empty());
        let last = native.text_bounds(cards.projects_card(), "Project 4");
        assert!(last.y + last.height < 660.);
    }

    #[test]
    fn expanding_only_uses_the_widget_when_all_branch_rows_fit() {
        let mut cards = column_cards();
        let mut data = loaded(1);
        for index in 1..8 {
            let mut worktree = project(&format!("/worktrees/{index}"), "Project 0", "repo-0");
            worktree.branch = format!("branch-{index}");
            data.projects.push(worktree);
        }
        cards.projects = Some(data);
        for (height, fits) in [(408., false), (480., true)] {
            cards.config.widget_sizes.insert("projects".into(), [380., height]);
            let mut native = crate::native_test::Native::new(cosmic::iced::Size::new(380., height));
            if fits {
                let last = native.bounds(cards.projects_card(), "project-checkout:/worktrees/7");
                assert!(last.height >= f32::from(BRANCH_ROW_HEIGHT));
                assert!(last.y + last.height <= height - f32::from(INSET));
            } else {
                native.text_bounds(cards.projects_card(), "8 branches ↗");
            }
        }
    }

    #[test]
    fn compact_projects_open_a_window_with_every_checkout() {
        let mut cards = column_cards();
        cards.projects = Some(loaded(6));
        cards
            .config
            .widget_sizes
            .insert("projects".into(), [300., 180.]);
        let mut native = crate::native_test::Native::new(cosmic::iced::Size::new(300., 180.));
        let card = cards.projects_card();
        assert!(native.scrollables(card).is_empty());
        let more = native
            .text_bounds(cards.projects_card(), "View all 6")
            .center();
        let third = native.text_bounds(cards.projects_card(), "Project 2");
        assert!(third.y > more.y && third.y + third.height <= 180. - f32::from(INSET));
        let mut actions = Vec::new();
        for event in [
            mouse::Event::ButtonPressed(mouse::Button::Left),
            mouse::Event::ButtonReleased(mouse::Button::Left),
        ] {
            actions.extend(
                native
                    .event(
                        cards.projects_card(),
                        cosmic::iced::Event::Mouse(event),
                        more,
                    )
                    .0,
            );
        }
        assert!(
            actions
                .iter()
                .any(|m| matches!(m, Message::ReadingDetails(Widget::Projects)))
        );
        native.capture(
            cards.projects_card(),
            &cosmic::Theme::dark(),
            "projects-compact",
        );
        let _ = cards.update(Message::ReadingDetails(Widget::Projects));
        let (id, _) = cards.reading_window.unwrap();
        assert!(
            native
                .all_text(cards.view_window(id))
                .iter()
                .any(|text| text == "Project 5")
        );
        let _ = cards.update(Message::ReadingDetails(Widget::Devbox));
        assert_eq!(cards.reading_window, Some((id, Widget::Devbox)));
        let _ = cards.update(Message::SurfaceClosed(id));
        assert!(cards.reading_window.is_none());
        let _ = cards.update(Message::ReadingDetails(Widget::Projects));
        assert_ne!(cards.reading_window.unwrap().0, id);
        let _ = cards.update(Message::CloseReading);
        assert!(cards.reading_window.is_none());
    }

    #[test]
    fn active_then_changed_then_recent_checkouts_are_selected() {
        let mut main = project("/projects/app", "App", "same-repository");
        main.recent = 200.0;
        let mut changed = project("/worktrees/changed", "App", "same-repository");
        changed.changed = 1;
        let mut live = project("/worktrees/live", "App", "same-repository");
        live.servers.push(data::ProjectServer {
            port: 3000,
            web: true,
        });
        let input = [main, changed, live];
        assert_eq!(project_groups(&input)[0].selected.path, "/worktrees/live");
        assert_eq!(
            project_groups(&input[..2])[0].selected.path,
            "/worktrees/changed"
        );
        let mut input = input;
        input[1].changed = 0;
        assert_eq!(
            project_groups(&input[..2])[0].selected.path,
            "/projects/app"
        );
    }

    #[test]
    fn different_repositories_are_not_merged_just_because_their_titles_match() {
        let input = [
            project("/client-one/app", "App", "one"),
            project("/client-two/app", "App", "two"),
        ];
        assert_eq!(project_groups(&input).len(), 2);
    }

    #[test]
    fn old_same_title_snapshots_group_without_exposing_generated_names() {
        let input = [
            project("/projects/Voice-Agent", "Voice-Agent", ""),
            project("/worktrees/1234/Voice-Agent", "Voice-Agent-abcdef12", ""),
        ];
        let groups = project_groups(&input);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].title, "Voice Agent");
    }

    #[test]
    fn legacy_nested_worktree_title_uses_the_repository_name() {
        let mut worktree = project(
            "/projects/Voice-Agent/.claude/worktrees/history-callbacks-design-6f7515",
            "history-callbacks-design-6f7515",
            "",
        );
        worktree.title.clear();
        worktree.group = "worktrees".into();
        let input = [
            project("/projects/Voice-Agent", "Voice-Agent", ""),
            worktree,
        ];
        let groups = project_groups(&input);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].title, "Voice Agent");
    }

    #[test]
    fn unknown_or_path_titles_do_not_leak_paths_or_merge_unrelated_projects() {
        let mut first = project("/projects/one", "/tmp/private/project-abcdef12", "");
        first.name = "Unknown".into();
        let mut second = project("/projects/two", "", "");
        second.name = "".into();
        let input = [first, second];
        let groups = project_groups(&input);
        assert_eq!(groups.len(), 2);
        assert!(groups.iter().all(|group| group.title == "Untitled project"));
    }

    #[test]
    fn titles_preserve_product_capitalization_and_reject_generated_placeholders() {
        assert_eq!(title("iOS Studio"), Some("iOS Studio".into()));
        assert_eq!(title("unknown-deadbeef"), None);
        assert_eq!(title("Untitled project"), None);
    }

    #[test]
    fn branch_labels_drop_generated_suffixes_but_keep_meaningful_branch_names() {
        assert_eq!(
            branch_label("claude/history-callbacks-design-6f7515"),
            "history-callbacks-design"
        );
        assert_eq!(
            branch_label("feature/payment-retry"),
            "feature/payment-retry"
        );
        assert_eq!(branch_label("abc12345 · detached"), "Detached HEAD");
        assert_eq!(branch_label("/tmp/private/checkout"), "Branch unavailable");
    }

    #[test]
    fn only_absolute_local_checkout_paths_can_be_opened() {
        assert_eq!(
            checkout_target("/tmp/Voice Agent"),
            Some("/tmp/Voice Agent".into())
        );
        for path in [
            "https://example.com/project",
            "file:///tmp/project",
            "../project",
            "--help",
            "",
            "/tmp/bad\npath",
        ] {
            assert_eq!(checkout_target(path), None, "{path:?}");
        }
    }

    #[test]
    fn grouped_changes_errors_and_ports_are_not_lost_or_double_counted() {
        let mut first = project("/projects/app", "App", "same");
        first.changed = 2;
        first.servers = vec![data::ProjectServer {
            port: 3000,
            web: true,
        }];
        let mut second = project("/worktrees/app", "App", "same");
        second.untracked = 3;
        second.error = true;
        second.servers = vec![
            data::ProjectServer {
                port: 3000,
                web: true,
            },
            data::ProjectServer {
                port: 9229,
                web: false,
            },
        ];
        let input = [first.clone(), first, second];
        let groups = project_groups(&input);
        assert_eq!(groups[0].checkouts.len(), 2);
        assert_eq!(groups[0].status(), "2 edits · 3 new");
        assert_eq!(groups[0].unavailable(), 1);
        assert_eq!(groups[0].web_ports(), vec![3000]);
        assert_eq!(groups[0].other_ports(), 1);
    }

    #[test]
    fn project_height_fits_grouped_content_and_grows_for_port_rows() {
        let (mut cards, _) = Cards::init(Core::default(), Config::default());
        let placeholder = cards.projects_natural_height();
        let main = project("/projects/app", "Voice Agent", "same");
        let linked = project("/worktrees/app", "Voice Agent", "same");
        cards.projects = Some(ProjectsData {
            updated_at: String::new(),
            projects: vec![main, linked],
        });
        let one_group = cards.projects_natural_height();
        assert!(one_group > placeholder && one_group < 220.);
        cards.projects.as_mut().unwrap().projects.pop();
        assert_eq!(cards.projects_natural_height(), one_group);
        cards.projects.as_mut().unwrap().projects[0].servers = (3000..3003)
            .map(|port| data::ProjectServer { port, web: true })
            .collect();
        let one_port_row = cards.projects_natural_height();
        assert!(one_port_row > one_group);
        cards.projects.as_mut().unwrap().projects[0]
            .servers
            .push(data::ProjectServer {
                port: 3003,
                web: true,
            });
        assert!(cards.projects_natural_height() > one_port_row);
        cards
            .projects
            .as_mut()
            .unwrap()
            .projects
            .extend((0..6).map(|index| {
                project(
                    &format!("/other/{index}"),
                    "Another project",
                    &index.to_string(),
                )
            }));
        assert_eq!(cards.projects_natural_height(), 300.);
    }

    #[test]
    fn project_height_reserves_space_for_wrapped_titles_and_partial_warnings() {
        let (mut cards, _) = Cards::init(Core::default(), Config::default());
        cards.projects = Some(ProjectsData {
            updated_at: String::new(),
            projects: vec![project("/projects/app", "App", "same")],
        });
        let compact = cards.projects_natural_height();
        let mut missing = project("/worktrees/missing", "App", "same");
        missing.error = true;
        cards.projects.as_mut().unwrap().projects.push(missing);
        assert!(cards.projects_natural_height() > compact);
        cards.projects.as_mut().unwrap().projects.pop();
        cards.projects.as_mut().unwrap().projects[0].title =
            "A deliberately long project title that needs another visible line".into();
        assert!(cards.projects_natural_height() > compact);
    }

    #[test]
    fn checkout_updates_and_expansion_preserve_widget_state() {
        let (mut cards, _) = Cards::init(Core::default(), Config::default());
        let mut tree = Tree::new(cards.projects_card().as_widget());
        cards.projects = Some(ProjectsData {
            updated_at: Local::now().to_rfc3339(),
            projects: (0..6)
                .map(|i| data::Project {
                    path: format!("/tmp/project-{i}"),
                    name: format!("Long checkout name {i}"),
                    title: format!("Project {i}"),
                    repository_id: format!("project-{i}"),
                    recent: 0.,
                    group: "worktrees".into(),
                    branch: "feature/a-long-branch-name-for-a-worktree".into(),
                    changed: i,
                    untracked: 1,
                    conflicts: usize::from(i == 1),
                    ahead: 2,
                    behind: 3,
                    upstream: true,
                    error: i == 2,
                    servers: if i == 0 {
                        (3000..3007)
                            .map(|port| data::ProjectServer { port, web: true })
                            .collect()
                    } else {
                        vec![]
                    },
                })
                .collect(),
        });
        tree.diff(cards.projects_card().as_widget_mut());
        tree.diff(cards.full_projects().as_widget_mut());
        tree.diff(cards.projects_card().as_widget_mut());
        cards.projects.as_mut().unwrap().projects.clear();
        tree.diff(cards.projects_card().as_widget_mut());
        cards.projects = None;
        cards.projects_error = true;
        tree.diff(cards.projects_card().as_widget_mut());
    }
}

fn icon_ink(color: Color) -> cosmic::theme::Svg {
    cosmic::theme::Svg::custom(move |_| cosmic::iced::widget::svg::Style { color: Some(color) })
}

fn branch_mark(size: u16, ink: Color) -> Element<'static, Message> {
    cosmic::widget::icon::from_svg_bytes(&include_bytes!("../../assets/projects/branch.svg")[..])
        .symbolic(true)
        .icon()
        .size(size)
        .class(icon_ink(ink))
        .into()
}

fn sync_summary(project: &data::Project) -> String {
    if !project.upstream {
        return String::new();
    }
    match (project.ahead, project.behind) {
        (0, 0) => String::new(),
        (0, behind) => format!("↓{behind}"),
        (ahead, 0) => format!("↑{ahead}"),
        (ahead, behind) => format!("↑{ahead} ↓{behind}"),
    }
}

fn badge<'a>(value: String, color: Color, p: Palette) -> Element<'a, Message> {
    container(label(value, 11., color))
        .padding([3, 6])
        .class(cosmic::theme::Container::custom(move |_| {
            cosmic::iced::widget::container::Style {
                background: Some(Background::Color(mix(color, p.background, 0.10))),
                border: Border {
                    radius: 6.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        }))
        .into()
}

/// Refresh as a quiet round icon, like the Notes card's copy and edit controls.
fn refresh_button<'a>(ink: Color) -> Element<'a, Message> {
    cosmic::widget::button::custom(
        cosmic::widget::icon::from_name("view-refresh-symbolic")
            .size(14)
            .icon()
            .class(icon_ink(ink)),
    )
    .name("Refresh projects")
    .id(cosmic::widget::Id::new("projects-refresh"))
    .class(cosmic::theme::Button::Text)
    .padding(4)
    .on_press(Message::RefreshProjects)
    .into()
}

/// A text link that starts on the card's text edge, unlike `action`'s
/// padded label.
fn text_action<'a>(
    value: impl Into<String>,
    message: Message,
    color: Color,
) -> Element<'a, Message> {
    let value = value.into();
    cosmic::widget::button::custom(label(&value, 12., color))
        .name(value)
        .class(cosmic::theme::Button::Text)
        .padding([2, 0])
        .on_press(message)
        .into()
}

const UNSET_MESSAGE: &str = "Your Git projects show up here.";

fn without_generated_suffix(value: &str) -> &str {
    value
        .rsplit_once(['-', '_'])
        .filter(|(_, suffix)| suffix.len() >= 6 && suffix.chars().all(|c| c.is_ascii_hexdigit()))
        .map_or(value, |(name, _)| name)
}

fn title(value: &str) -> Option<String> {
    if value.chars().any(char::is_control) {
        return None;
    }
    let value = without_generated_suffix(value.trim()).trim();
    if value.is_empty()
        || value.contains(['/', '\\'])
        || matches!(
            value.to_lowercase().as_str(),
            "unknown" | "none" | "null" | "untitled" | "untitled project"
        )
        || (value.len() >= 6 && value.chars().all(|c| c.is_ascii_hexdigit()))
    {
        return None;
    }
    if !value.contains(['-', '_']) {
        return Some(value.split_whitespace().collect::<Vec<_>>().join(" "));
    }
    let value = value.replace(['-', '_'], " ");
    let words = value
        .split_whitespace()
        .map(|word| {
            let mut chars = word.chars();
            chars
                .next()
                .map(|first| first.to_uppercase().chain(chars).collect::<String>())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>();
    (!words.is_empty()).then(|| words.join(" "))
}

fn project_title(project: &data::Project) -> String {
    title(&project.title)
        .or_else(|| {
            // Compatibility with older snapshots: Claude worktrees live inside
            // their primary repository, so their folder slug is not a title.
            (project.group == "worktrees")
                .then(|| {
                    std::path::Path::new(&project.path)
                        .ancestors()
                        .find_map(|ancestor| {
                            if ancestor.file_name()? == "worktrees"
                                && ancestor.parent()?.file_name()? == ".claude"
                            {
                                title(ancestor.parent()?.parent()?.file_name()?.to_str()?)
                            } else {
                                None
                            }
                        })
                })
                .flatten()
        })
        .or_else(|| title(&project.name))
        .unwrap_or_else(|| "Untitled project".into())
}

fn branch_label(branch: &str) -> String {
    if branch.ends_with(" · detached") || branch == "(detached)" {
        return "Detached HEAD".into();
    }
    let branch = branch.trim();
    if branch.is_empty()
        || branch == "Unknown"
        || branch.starts_with(['/', '~'])
        || branch.chars().any(char::is_control)
    {
        return "Branch unavailable".into();
    }
    let branch = branch
        .strip_prefix("claude/")
        .or_else(|| branch.strip_prefix("codex/"))
        .unwrap_or(branch);
    without_generated_suffix(branch).into()
}

fn checkout_target(path: &str) -> Option<String> {
    (std::path::Path::new(path).is_absolute() && !path.chars().any(char::is_control))
        .then(|| path.into())
}

// The desktop surface has no inherited text color. Let COSMIC choose the
// background and its matching foreground together, including in light mode.
fn project_hint(
    content: impl Into<Element<'static, Message>>,
    hint: impl Into<String>,
    position: cosmic::widget::tooltip::Position,
) -> Element<'static, Message> {
    let hint: String = hint.into();
    cosmic::widget::tooltip(content, cosmic::widget::text(hint).size(13), position)
        .class(cosmic::theme::Container::Card)
        .gap(4)
        .into()
}

fn open_checkout(
    content: Element<'static, Message>,
    project: &data::Project,
    config: &Config,
    resume: bool,
    accent: Color,
) -> Element<'static, Message> {
    use cosmic::widget::tooltip;
    let path = &project.path;
    let Some(target) = checkout_target(path) else {
        return content;
    };
    let command = config.project_command(project.launcher_key());
    let hint = format!(
        "Open with {} · {}\n{path}",
        crate::project_command::launcher_name(command),
        branch_label(&project.branch),
    );
    let open = cosmic::widget::button::custom(content)
        .name(hint.clone())
        .class(cosmic::theme::Button::Text)
        .padding(0)
        .width(Length::Fill)
        .on_press(Message::OpenCheckout(target.clone()));
    let open = project_hint(open, hint, tooltip::Position::Top);
    // Use the desktop popup so the actions can extend beyond a compact card.
    // MouseArea publishes right-clicks without consuming them. Stop this press
    // here so the surrounding widget cannot open a second menu.
    let checkout = cosmic::iced::widget::opaque(
        mouse_area(open).on_right_press(Message::CheckoutMenu(target.clone())),
    );
    if !resume {
        return checkout.into();
    }
    let action = Message::ResumeCheckout(target);
    let resume = cosmic::widget::button::custom(
        cosmic::widget::icon::from_name("media-playback-start-symbolic")
            .size(16)
            .icon()
            .class(icon_ink(accent)),
    )
    .id(cosmic::widget::Id::new(format!("resume-checkout:{path}")))
    .name(format!("Resume work in {path}"))
    .class(cosmic::theme::Button::Text)
    .padding([2, 4])
    .on_press(action);
    let resume = project_hint(resume, "Resume work", tooltip::Position::Top);
    row::with_children([checkout.into(), resume.into()])
        .spacing(4)
        .align_y(cosmic::iced::Alignment::Center)
        .into()
}

fn relevance(a: &data::Project, b: &data::Project) -> std::cmp::Ordering {
    let state = |project: &data::Project| {
        (
            project.conflicts > 0,
            !project.error,
            project.servers.iter().any(|s| s.web),
            project.changed + project.untracked > 0,
        )
    };
    let recent = |project: &data::Project| {
        if project.recent.is_finite() {
            project.recent
        } else {
            0.
        }
    };
    state(b)
        .cmp(&state(a))
        .then_with(|| recent(b).total_cmp(&recent(a)))
        .then_with(|| a.path.cmp(&b.path))
}

struct ProjectGroup<'a> {
    id: String,
    title: String,
    selected: &'a data::Project,
    checkouts: Vec<&'a data::Project>,
}

impl ProjectGroup<'_> {
    fn conflicts(&self) -> usize {
        self.checkouts.iter().map(|project| project.conflicts).sum()
    }

    fn unavailable(&self) -> usize {
        self.checkouts
            .iter()
            .filter(|project| project.error)
            .count()
    }

    fn changes(&self) -> usize {
        self.checkouts
            .iter()
            .map(|project| project.changed + project.untracked)
            .sum()
    }

    fn status(&self) -> String {
        let conflicts = self.conflicts();
        if conflicts > 0 {
            return format!(
                "{conflicts} {}",
                if conflicts == 1 {
                    "conflict"
                } else {
                    "conflicts"
                }
            );
        }
        if self.unavailable() == self.checkouts.len() {
            return "Unavailable".into();
        }
        let changed: usize = self.checkouts.iter().map(|project| project.changed).sum();
        let untracked: usize = self.checkouts.iter().map(|project| project.untracked).sum();
        let mut parts = Vec::new();
        if changed > 0 {
            parts.push(format!(
                "{changed} {}",
                if changed == 1 { "edit" } else { "edits" }
            ));
        }
        if untracked > 0 {
            parts.push(format!("{untracked} new"));
        }
        if parts.is_empty() {
            "Clean".into()
        } else {
            parts.join(" · ")
        }
    }

    fn web_ports(&self) -> Vec<u16> {
        self.checkouts
            .iter()
            .flat_map(|project| &project.servers)
            .filter(|server| server.web)
            .map(|server| server.port)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }

    fn other_ports(&self) -> usize {
        self.checkouts
            .iter()
            .flat_map(|project| &project.servers)
            .filter(|server| !server.web)
            .map(|server| server.port)
            .collect::<BTreeSet<_>>()
            .len()
    }

    fn branch_count(&self) -> usize {
        self.checkouts
            .iter()
            .map(|project| project.branch.as_str())
            .collect::<BTreeSet<_>>()
            .len()
    }
}

fn project_groups(projects: &[data::Project]) -> Vec<ProjectGroup<'_>> {
    let mut grouped: BTreeMap<String, Vec<&data::Project>> = BTreeMap::new();
    for (index, project) in projects.iter().enumerate() {
        let title = project_title(project);
        let key = if !project.repository_id.is_empty() {
            format!("repository:{}", project.repository_id)
        } else if title != "Untitled project" {
            format!("title:{}", title.to_lowercase())
        } else {
            format!("unknown:{}:{index}", project.path)
        };
        let checkouts = grouped.entry(key).or_default();
        if !checkouts
            .iter()
            .any(|existing| existing.path == project.path)
        {
            checkouts.push(project);
        }
    }
    let mut groups: Vec<_> = grouped
        .into_iter()
        .map(|(id, mut checkouts)| {
            checkouts.sort_by(|a, b| relevance(a, b));
            let selected = checkouts[0];
            ProjectGroup {
                id,
                title: project_title(selected),
                selected,
                checkouts,
            }
        })
        .collect();
    groups.sort_by(|a, b| relevance(a.selected, b.selected).then_with(|| a.title.cmp(&b.title)));
    groups
}

pub(super) fn has_group(projects: &[data::Project], id: &str) -> bool {
    project_groups(projects)
        .iter()
        .any(|group| group.id == id && group.checkouts.len() > 1)
}

fn checkout_row(
    project: &data::Project,
    p: Palette,
    config: &Config,
    width: f32,
) -> Element<'static, Message> {
    let status = if project.error {
        "Unavailable".into()
    } else if project.conflicts > 0 {
        format!(
            "{} {}",
            project.conflicts,
            if project.conflicts == 1 {
                "conflict"
            } else {
                "conflicts"
            }
        )
    } else if project.changed + project.untracked > 0 {
        format!(
            "{} {}",
            project.changed + project.untracked,
            if project.changed + project.untracked == 1 {
                "change"
            } else {
                "changes"
            }
        )
    } else {
        "Clean".into()
    };
    let branch = branch_label(&project.branch);
    let status = label(
        status,
        11.,
        if project.error || project.conflicts > 0 {
            crate::widget_style::readable_ink(Color::from_rgb8(226, 118, 92), p.background)
        } else {
            p.muted
        },
    );
    let details: Element<'static, Message> = if width >= 320. {
        spread(widget_details::summary_line(branch, 13., p.foreground), status)
    } else {
        column::with_children([label(short(&branch, 32), 12., p.foreground), status])
            .width(Length::Fill)
            .into()
    };
    open_checkout(
        container(
            row::with_children([
                branch_mark(14, p.muted),
                container(details).width(Length::Fill).into(),
                label(sync_summary(project), 11., p.muted),
            ])
            .align_y(Alignment::Center)
            .spacing(6)
            .width(Length::Fill),
        )
        .height(if width >= 320. {
            Length::Fixed(f32::from(BRANCH_ROW_HEIGHT))
        } else {
            Length::Shrink
        })
        .padding([6, 4])
        .align_y(Alignment::Center)
        .id(cosmic::widget::Id::new(format!(
            "project-checkout:{}",
            project.path
        )))
        .width(Length::Fill)
        .into(),
        project,
        config,
        config.project_resume_enabled,
        p.accent,
    )
}

fn estimated_text_lines(value: &str, size: f32, available: f32) -> f32 {
    // Conservative Fira Sans advances, with word wrapping and a glyph fallback
    // for long tokens. This is only used to size the layout editor's surface.
    let available = available.max(1.);
    let mut lines = 1.;
    let mut used = 0.;
    for word in value.split_whitespace() {
        let width: f32 = word
            .chars()
            .map(|character| {
                size * match character {
                    'W' | 'M' | 'w' | 'm' => 0.95,
                    'i' | 'l' | 'I' | '.' | ',' | ':' | '!' | '|' => 0.35,
                    c if !c.is_ascii() => 1.,
                    _ => 0.62,
                }
            })
            .sum();
        let space = if used > 0. { size * 0.35 } else { 0. };
        if used > 0. && used + space + width > available {
            lines += 1.;
            used = 0.;
        } else {
            used += space;
        }
        let wrapped = (width / available).ceil().max(1.);
        lines += wrapped - 1.;
        used += if wrapped > 1. {
            width - (wrapped - 1.) * available
        } else {
            width
        };
    }
    lines
}

/// Immutable inputs shared by desktop and Settings; no jobs or runtime handles.
pub(super) struct Presentation<'a> {
    pub config: &'a Config,
    pub projects: Option<&'a ProjectsData>,
    pub projects_fetching: bool,
    pub projects_error: bool,
    pub project_disclosures: &'a BTreeMap<String, bool>,
}
impl Presentation<'_> {
    pub(super) fn natural_height(&self, width: f32) -> f32 {
        let groups = self
            .projects
            .map(|data| project_groups(&data.projects))
            .unwrap_or_default();
        // The default stacked layout reserves this space before its first scan.
        if groups.len() >= 3 {
            FIRST_READING_HEIGHT
        } else {
            self.content_height(width, &groups)
                .min(FIRST_READING_HEIGHT)
        }
    }

    fn content_height(&self, width: f32, groups: &[ProjectGroup<'_>]) -> f32 {
        if self.projects.is_some() && groups.is_empty() {
            // Title, message, gaps, the Choose folders chip and the frame,
            // as drawn by `unset_view`.
            let content =
                estimated_text_lines(UNSET_MESSAGE, 13., width - 2. * f32::from(INSET) - 6.)
                    * 16.25;
            return (2. * f32::from(INSET) + 23. + 6. + content + 6. + 25.).ceil();
        }
        if groups.is_empty() {
            let message = if self.projects_error {
                "Status unavailable · retrying"
            } else {
                "Reading your projects…"
            };
            let content =
                estimated_text_lines(message, 13., width - 2. * f32::from(INSET) - 6.) * 16.25;
            return (CHROME + content).ceil();
        }
        let count = groups.len().min(3);
        let heights: f32 = groups
            .iter()
            .take(count)
            .map(|g| self.group_height(width, g))
            .sum();
        (CHROME + heights + count.saturating_sub(1) as f32 * f32::from(SECTION_GAP)).ceil()
    }

    fn group_height(&self, width: f32, group: &ProjectGroup<'_>) -> f32 {
        let ports = group.web_ports();
        let resume_width = if self.config.project_resume_enabled {
            28.
        } else {
            0.
        };
        let disclosure_width = if group.checkouts.len() > 1 { 87. } else { 0. };
        let title_width = width - f32::from(2 * INSET) - disclosure_width - resume_width;
        let title_lines = estimated_text_lines(&group.title, 16., title_width);
        let project = group.selected;
        let upstream_width = if project.upstream && project.ahead + project.behind > 0 {
            12. + (project.ahead.to_string().len() + project.behind.to_string().len()) as f32 * 6.
        } else {
            0.
        };
        let branch_lines = estimated_text_lines(
            &short(&branch_label(&project.branch), 30),
            12.,
            title_width - upstream_width,
        );
        let mut height = 69. + (title_lines - 1.) * 21. + (branch_lines - 1.) * 15.;
        if self.project_disclosures.get(&group.id) == Some(&true) {
            height += self.checkout_height(width, group) - (branch_lines - 1.) * 15.;
        }
        height += ports.len().div_ceil(3) as f32 * 28.;
        if group.other_ports() > 0 {
            height += 18.;
        }
        if group.unavailable() > 0 && group.unavailable() < group.checkouts.len() {
            height += 18.;
        }
        height
    }

    fn checkout_height(&self, width: f32, group: &ProjectGroup<'_>) -> f32 {
        // Expanding replaces the 15px branch subtitle with a 1px divider.
        let replaced_height = 14.;
        if width >= 320. {
            return group.checkouts.len() as f32 * f32::from(BRANCH_ROW_HEIGHT + SECTION_GAP)
                - replaced_height;
        }
        let resume = if self.config.project_resume_enabled {
            28.
        } else {
            0.
        };
        group
            .checkouts
            .iter()
            .map(|project| {
                let branch = short(&branch_label(&project.branch), 32);
                49. + (estimated_text_lines(&branch, 12., width - 64. - resume) - 1.) * 15.
            })
            .sum::<f32>()
            - replaced_height
    }

    /// No folders chosen yet: a title, one line of guidance and the way to
    /// choose them. Nothing to refresh, and no room kept for a summary.
    fn unset_view(&self, limit: f32, explicit: bool) -> Element<'static, Message> {
        let p = self.config.palette();
        padded_card_frame(
            column::with_children(vec![
                container(label("Projects", crate::widget_style::TITLE, p.foreground))
                    .height(Length::Fixed(23.))
                    .align_y(Alignment::Center)
                    .into(),
                label(UNSET_MESSAGE, 13., p.muted),
                crate::tools::cards::chip(
                    None,
                    "Choose folders",
                    Some(Message::ProjectSettings),
                    p,
                    true,
                ),
            ])
            .spacing(6)
            .width(Length::Fill)
            .into(),
            p,
            self.config.appearance,
            if explicit {
                Length::Fixed(limit)
            } else {
                Length::Shrink
            },
            Length::Fill,
            INSET,
        )
    }

    pub(super) fn view(&self, limit: f32, explicit: bool) -> Element<'static, Message> {
        self.project_list(limit, explicit, false)
    }

    fn project_list(&self, limit: f32, explicit: bool, full: bool) -> Element<'static, Message> {
        let _style = crate::widget_style::scope(self.config);
        let groups = self
            .projects
            .map(|data| project_groups(&data.projects))
            .unwrap_or_default();
        if self.projects.is_some() && groups.is_empty() {
            return self.unset_view(limit, explicit);
        }
        let p = self.config.palette();
        let header = |show_all: bool| {
            let mut actions = row::with_children([])
                .spacing(10)
                .align_y(Alignment::Center);
            if show_all {
                actions = actions.push(text_action(
                    if groups.len() == 1 {
                        "Open details".to_owned()
                    } else {
                        format!("View all {}", groups.len())
                    },
                    Message::ReadingDetails(Widget::Projects),
                    p.accent,
                ));
            }
            if self.projects_error && self.projects.is_some() {
                actions = actions.push(label("Saved", 11., p.muted));
            }
            actions = actions.push(if self.projects_fetching {
                label("Syncing…", crate::widget_style::SECONDARY, p.muted)
            } else {
                let mut hint = String::from("Refresh projects");
                if let Some(data) = self.projects {
                    if !data.updated_at.is_empty() {
                        let time = timestamp_text(
                            Some(&data.updated_at),
                            false,
                            Local::now(),
                            self.config.clock.format_24h,
                        );
                        hint.push_str(&format!(" · Last update {time}"));
                    }
                    let servers = groups
                        .iter()
                        .flat_map(ProjectGroup::web_ports)
                        .collect::<BTreeSet<_>>()
                        .len();
                    if servers > 0 {
                        hint.push_str(&format!(
                            " · {servers} dev {}",
                            if servers == 1 { "server" } else { "servers" }
                        ));
                    }
                }
                project_hint(
                    refresh_button(p.muted),
                    hint,
                    cosmic::widget::tooltip::Position::Bottom,
                )
            });
            let title = || label("Projects", crate::widget_style::TITLE, p.foreground);
            let active = spread(title(), actions.into());
            if show_all || self.projects_fetching || self.projects_error || groups.is_empty() {
                return active;
            }
            let count = groups.len();
            let summary = if count == 1 {
                "1 repository".into()
            } else {
                format!("{count} repositories")
            };
            let idle = spread(
                title(),
                label(summary, crate::widget_style::SECONDARY, p.muted),
            );
            crate::tools::cards::reveal(idle, active)
        };
        let mut entries = Vec::new();
        let mut show_all = false;
        if self.projects.is_some() {
            let width = self
                .config
                .widget_sizes
                .get(Widget::Projects.key())
                .map_or(360., |size| size[0]);
            let mut used = self.content_height(width, &groups);
            if !full && used > limit {
                if self.project_disclosures.values().any(|expanded| *expanded) {
                    // The reading window can show more checkouts than this desktop card.
                    let closed = self
                        .project_disclosures
                        .iter()
                        .filter(|(_, open)| !**open)
                        .map(|(id, _)| (id.clone(), false))
                        .collect();
                    return Presentation {
                        project_disclosures: &closed,
                        ..*self
                    }
                    .project_list(limit, explicit, false);
                }
                let capacity = ((limit - CHROME + f32::from(SECTION_GAP))
                    / f32::from(COMPACT_ROW_HEIGHT + SECTION_GAP))
                .floor()
                .max(1.) as usize;
                for group in groups.iter().take(capacity) {
                    let (status, ink) = if group.conflicts() > 0 || group.unavailable() > 0 {
                        let status = if group.conflicts() > 0 {
                            "Conflict"
                        } else {
                            "Unavailable"
                        };
                        (
                            status.to_owned(),
                            crate::widget_style::readable_ink(
                                Color::from_rgb8(245, 145, 130),
                                p.background,
                            ),
                        )
                    } else if !group.web_ports().is_empty() {
                        ("Live".into(), p.accent)
                    } else if group.changes() > 0 {
                        (
                            group.status(),
                            crate::widget_style::readable_ink(
                                Color::from_rgb8(233, 192, 124),
                                p.background,
                            ),
                        )
                    } else {
                        (short(&branch_label(&group.selected.branch), 16), p.muted)
                    };
                    let folder = cosmic::widget::icon::from_name("folder-symbolic")
                        .size(16)
                        .icon()
                        .class(icon_ink(p.muted));
                    let row = row::with_children([
                        folder.into(),
                        widget_details::summary_line(group.title.clone(), 15., p.foreground),
                        label(status, 12., ink),
                    ])
                    .height(Length::Fixed(f32::from(COMPACT_ROW_HEIGHT)))
                    .spacing(8)
                    .align_y(Alignment::Center);
                    entries.push(open_checkout(
                        row.into(),
                        group.selected,
                        self.config,
                        self.config.project_resume_enabled,
                        p.accent,
                    ));
                }
                return self.frame(header(true), entries, limit, explicit);
            }
            let mut count = if full {
                groups.len()
            } else {
                groups.len().min(3)
            };
            for group in &groups[count..] {
                let next = used + f32::from(SECTION_GAP) + self.group_height(width, group);
                if next > limit {
                    break;
                }
                used = next;
                count += 1;
            }
            for group in groups.iter().take(count) {
                let project = group.selected;
                let web = group.web_ports();
                let warning = group.unavailable() > 0 || group.conflicts() > 0;
                let color = if warning {
                    crate::widget_style::readable_ink(Color::from_rgb8(245, 145, 130), p.background)
                } else if group.changes() > 0 {
                    crate::widget_style::readable_ink(Color::from_rgb8(233, 192, 124), p.background)
                } else {
                    p.muted
                };
                // Give repositories priority. Use any spare height for their checkouts
                // until the user explicitly opens or closes this group.
                let expanded = self
                    .project_disclosures
                    .get(&group.id)
                    .copied()
                    .unwrap_or_else(|| {
                        if full || !explicit || group.checkouts.len() < 2 {
                            return false;
                        }
                        let extra = self.checkout_height(width, group);
                        if used + extra > limit {
                            return false;
                        }
                        used += extra;
                        true
                    });
                let name = text::body(group.title.clone())
                    .size(16)
                    .font(Font {
                        weight: cosmic::iced::font::Weight::Semibold,
                        ..crate::widget_style::font()
                    })
                    .class(cosmic::theme::Text::Color(p.foreground));
                let mut identity = column::with_children([name.into()]).width(Length::Fill);
                if expanded {
                    identity = identity.push(label(group.status(), 12., color));
                } else {
                    identity = identity.push(spread(
                        label(short(&branch_label(&project.branch), 30), 12., p.muted),
                        label(sync_summary(project), 11., p.muted),
                    ));
                }
                let checkout = open_checkout(
                    identity.spacing(2).into(),
                    project,
                    self.config,
                    self.config.project_resume_enabled && !expanded,
                    p.accent,
                );
                let heading = if group.checkouts.len() > 1 {
                    let count = group.checkouts.len();
                    let noun = if group.branch_count() == count {
                        "branches"
                    } else {
                        "checkouts"
                    };
                    let needs_window =
                        !full && !expanded && used + self.checkout_height(width, group) > limit;
                    let (suffix, action) = if needs_window {
                        ("↗", Message::ReadProjectGroup(group.id.clone()))
                    } else {
                        (
                            if expanded { "↑" } else { "↓" },
                            Message::ProjectExpanded(group.id.clone(), !expanded),
                        )
                    };
                    let title = format!("{count} {noun} {suffix}");
                    let branches = cosmic::widget::button::custom(label(&title, 11., p.accent))
                        .name(format!("{}: {title}", group.title))
                        .id(cosmic::widget::Id::new(format!(
                            "project-branches:{}",
                            group.id
                        )))
                        .class(cosmic::theme::Button::Text)
                        .padding([2, 4])
                        .on_press(action);
                    spread(checkout, branches.into())
                } else {
                    checkout
                };
                let mut lines = vec![heading];
                if !expanded {
                    lines.push(label(group.status(), 12., color));
                }
                if expanded {
                    lines.push(cosmic::iced::widget::rule::horizontal(1).into());
                    lines.extend(group.checkouts.iter().map(|project| {
                        checkout_row(project, p, self.config, width)
                    }));
                }
                for ports in web.chunks(3) {
                    lines.push(
                        row::with_children(ports.iter().map(|port| {
                            cosmic::widget::button::custom(badge(format!(":{port} ↗"), p.accent, p))
                                .name(format!("Open local server on port {port}"))
                                .class(cosmic::theme::Button::Text)
                                .padding(0)
                                .on_press(Message::Open(format!("http://127.0.0.1:{port}")))
                                .into()
                        }))
                        .spacing(6)
                        .into(),
                    );
                }
                let other = group.other_ports();
                if other > 0 {
                    lines.push(label(
                        format!(
                            "{other} other listening {}",
                            if other == 1 { "port" } else { "ports" }
                        ),
                        11.,
                        p.muted,
                    ));
                }
                if group.unavailable() > 0 && group.unavailable() < group.checkouts.len() {
                    lines.push(label(
                        format!(
                            "{} {} unavailable",
                            group.unavailable(),
                            if group.unavailable() == 1 {
                                "branch"
                            } else {
                                "branches"
                            }
                        ),
                        11.,
                        color,
                    ));
                }
                entries.push(
                    column::with_children(lines)
                        .spacing(SECTION_GAP)
                        .width(Length::Fill)
                        .into(),
                );
            }
            show_all = count < groups.len();
        } else {
            entries.push(label(
                if self.projects_error {
                    "Status unavailable · retrying"
                } else {
                    "Reading your projects…"
                },
                13.,
                p.muted,
            ));
        }
        self.frame(header(show_all), entries, limit, explicit)
    }

    fn frame(
        &self,
        header: Element<'static, Message>,
        entries: Vec<Element<'static, Message>>,
        limit: f32,
        explicit: bool,
    ) -> Element<'static, Message> {
        let p = self.config.palette();
        let header = container(header).height(Length::Fixed(f32::from(HEADER_HEIGHT)));
        let entries = column::with_children(entries)
            .spacing(SECTION_GAP)
            .width(Length::Fill);
        let list = container(entries)
            .height(if explicit {
                Length::Fill
            } else {
                Length::Shrink
            })
            .width(Length::Fill);
        padded_card_frame(
            column::with_children(vec![header.into(), list.into()])
                .spacing(SECTION_GAP)
                .width(Length::Fill)
                .height(if explicit {
                    Length::Fill
                } else {
                    Length::Shrink
                })
                .into(),
            p,
            self.config.appearance,
            if explicit {
                Length::Fixed(limit)
            } else {
                Length::Shrink
            },
            Length::Fill,
            INSET,
        )
    }
}

pub(super) struct ResumePicker {
    path: String,
    terminal: &'static str,
    choices: Vec<(String, String)>,
    opened_window: bool,
}

impl Cards {
    pub(super) fn checkout_command(&self, path: &str) -> &str {
        let repository = self
            .projects
            .as_ref()
            .and_then(|data| data.projects.iter().find(|project| project.path == path))
            .map_or(path, data::Project::launcher_key);
        self.config.project_command(repository)
    }
    pub(super) fn resume_checkout(&mut self, path: String) -> Task<Message> {
        if !self.config.project_resume_enabled {
            return Task::none();
        }
        if checkout_target(&path).is_none() || !std::path::Path::new(&path).is_dir() {
            self.raise_notice(
                "Checkout unavailable",
                "Refresh Projects and choose an existing checkout.",
                path,
                None,
            );
            return Task::none();
        }
        let installed = crate::project_command::installed_launchers();
        let Some(terminal) = installed.iter().find(|app| app.name == "Terminal") else {
            self.raise_notice(
                "Terminal unavailable",
                "Install COSMIC Terminal or an x-terminal-emulator provider to resume work.",
                String::new(),
                None,
            );
            return Task::none();
        };
        // An explicit Resume editor wins. In automatic mode, opening a project
        // in Files or Lazygit should still leave the default editor available.
        let usual = &self.config.project_open_command;
        let saved = &self.config.project_resume_editor;
        let editor = if saved.is_empty() {
            crate::project_command::resume_editor(&installed, self.checkout_command(&path), "")
                .or_else(|| crate::project_command::resume_editor(&installed, usual, ""))
        } else {
            crate::project_command::resume_editor(&installed, usual, saved)
        };
        if let Some(editor) = editor {
            return Self::launch_pair(&path, editor, terminal.command);
        }
        self.resume_picker = Some(ResumePicker {
            path,
            terminal: terminal.command,
            choices: crate::project_command::editor_choices(&installed, usual),
            opened_window: self.reading_window.is_none(),
        });
        self.open_reading(Widget::Projects)
    }

    pub(super) fn resume_with_editor(&mut self, command: String) -> Task<Message> {
        let Some(picker) = self.resume_picker.take() else {
            return Task::none();
        };
        if !self.config.project_resume_enabled
            || !picker.choices.iter().any(|(_, choice)| choice == &command)
        {
            return Task::none();
        }
        let launch = Self::launch_pair(&picker.path, &command, picker.terminal);
        let save = self.save_config_later(
            "Resume editor",
            config_writes::Failure::notice(
                "Couldn’t remember the editor",
                "Choose an editor again in Projects settings.",
                None,
            ),
            None,
            move || Config::save_changes(serde_json::json!({"project_resume_editor": command})),
        );
        let close = if picker.opened_window {
            self.update(Message::CloseReading)
        } else {
            Task::none()
        };
        Task::batch([launch, save, close])
    }

    fn launch_pair(path: &str, editor: &str, terminal: &str) -> Task<Message> {
        let mut commands = Vec::with_capacity(2);
        for (name, template) in [("project editor", editor), ("project terminal", terminal)] {
            let opened = Opened {
                name: name.into(),
                hint: "Check Resume work in Projects settings.",
            };
            match crate::project_command::arguments(template, path) {
                Ok((program, args)) => {
                    if program_path(&program).is_none() {
                        return cosmic::task::message(Message::ControlFinished(
                            opened,
                            Err(format!("{program} is unavailable.")),
                        ));
                    }
                    commands.push((program, args, opened));
                }
                Err(error) => {
                    return cosmic::task::message(Message::ControlFinished(opened, Err(error)));
                }
            }
        }
        Task::batch(commands.into_iter().map(|(program, args, opened)| {
            Self::run_opened(program.into(), args, opened, Some(path.to_owned()))
        }))
    }
}

impl Cards {
    pub(super) fn full_projects(&self) -> Element<'static, Message> {
        if self.config.project_resume_enabled
            && let Some(picker) = &self.resume_picker
        {
            let p = self.config.palette();
            let mut rows = vec![
                label("Choose an editor for Resume work", 18., p.foreground),
                label(picker.path.clone(), 13., p.muted),
                label(
                    "Halcyon remembers this editor. You can change it in Projects settings.",
                    13.,
                    p.muted,
                ),
            ];
            rows.extend(picker.choices.iter().map(|(name, command)| {
                cosmic::widget::button::text(name.clone())
                    .on_press(Message::ResumeWithEditor(command.clone()))
                    .into()
            }));
            if picker.choices.is_empty() {
                rows.push(label(
                    "Install an editor or set a custom Open with command in Projects settings.",
                    14.,
                    p.foreground,
                ));
                rows.push(
                    cosmic::widget::button::text("Projects settings")
                        .on_press(Message::ProjectSettings)
                        .into(),
                );
            }
            return column::with_children(rows).spacing(8).into();
        }
        self.projects_presentation().project_list(0., false, true)
    }

    fn projects_presentation(&self) -> Presentation<'_> {
        Presentation {
            config: &self.config,
            projects: self.projects.as_ref(),
            projects_fetching: self.projects_fetching,
            projects_error: self.projects_error,
            project_disclosures: &self.project_disclosures,
        }
    }
    fn projects_width(&self) -> f32 {
        self.explicit_size(Widget::Projects)
            .map(|size| size[0])
            .unwrap_or_else(|| 360_f32.min((self.widget_screen(Widget::Projects)[0] - 48.).max(1.)))
    }
    pub(super) fn projects_natural_height(&self) -> f32 {
        let width = self.projects_width();
        if self.projects.is_none() {
            // Until the first reading, keep the room the projects took last
            // time, so the column doesn't jump when they arrive.
            return self
                .projects_reserved
                .as_ref()
                .and_then(|reserved| reserved.height(&self.config.project_roots, width))
                .unwrap_or(FIRST_READING_HEIGHT);
        }
        self.projects_presentation().natural_height(width)
    }
    /// Remembers the room the projects take in their first view, for the
    /// next start. The file is written off the UI thread.
    pub(super) fn remember_projects_height(&mut self) {
        let width = self.projects_width();
        let expanded = BTreeMap::new();
        let height = Presentation {
            project_disclosures: &expanded,
            ..self.projects_presentation()
        }
        .natural_height(width);
        let reserved = Reserved {
            roots: self.config.project_roots.clone(),
            width,
            height,
        };
        if self.projects_reserved.as_ref() == Some(&reserved) {
            return;
        }
        self.projects_reserved = Some(reserved.clone());
        if let Some(path) = Reserved::path() {
            super::config_writes::in_order(move || reserved.save_at(&path));
        }
    }
    pub(super) fn projects_card(&self) -> Element<'_, Message> {
        let _card = crate::widget_style::for_card(crate::drawer::Widget::Projects);
        self.projects_presentation().view(
            self.card_height(Widget::Projects),
            !self.custom_layout() || self.explicit_size(Widget::Projects).is_some(),
        )
    }
}
