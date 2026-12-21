//! Optional settings for the widgets someone selected. The widget list,
//! setup review and the links after Apply share the same readiness checks.
use super::super::{Page, navigation};
use crate::{config::Config, drawer::Widget};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    Weather,
    Calendar,
    Projects,
    Github,
    Countdown,
    Habits,
    Clipboard,
    Folder,
    Markets,
    Tiles,
}

impl Task {
    pub const ALL: [Self; 10] = [
        Self::Weather,
        Self::Calendar,
        Self::Projects,
        Self::Github,
        Self::Countdown,
        Self::Habits,
        Self::Clipboard,
        Self::Folder,
        Self::Markets,
        Self::Tiles,
    ];

    pub fn widget(self) -> Widget {
        match self {
            Self::Weather => Widget::Weather,
            Self::Calendar => Widget::Calendar,
            Self::Projects => Widget::Projects,
            Self::Github => Widget::Github,
            Self::Countdown => Widget::Countdown,
            Self::Habits => Widget::Habits,
            Self::Clipboard => Widget::Clipboard,
            Self::Folder => Widget::Folder,
            Self::Markets => Widget::Markets,
            Self::Tiles => Widget::Tiles,
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Weather => "Choose a city",
            Self::Calendar => "Connect your calendar",
            Self::Projects => "Choose project folders",
            Self::Github => "Choose a GitHub repository",
            Self::Countdown => "Set a countdown date",
            Self::Habits => "Add your first habit",
            Self::Clipboard => "Clipboard history is off",
            Self::Folder => "Choose a folder",
            Self::Markets => "Add a symbol",
            Self::Tiles => "Add a data source",
        }
    }
    pub fn description(self) -> &'static str {
        match self {
            Self::Weather => "See the forecast for your city.",
            Self::Calendar => "See upcoming events on your desktop.",
            Self::Projects => "List your local projects and open them in your editor.",
            Self::Github => "Follow pull requests and checks for one repository.",
            Self::Countdown => "Name an event and choose when it happens.",
            Self::Habits => "Choose a daily goal to check off.",
            Self::Clipboard => "Copies stay out of history unless you turn it on.",
            Self::Folder => "Pick the folder to show on your desktop.",
            Self::Markets => "Choose the prices to follow.",
            Self::Tiles => "Choose what your tiles display.",
        }
    }
    pub fn action(self) -> &'static str {
        match self {
            Self::Weather => "Choose city",
            Self::Calendar => "Set up calendar",
            Self::Projects => "Choose folders",
            Self::Github => "Set up GitHub",
            Self::Countdown => "Set date",
            Self::Habits => "Add habit",
            Self::Clipboard => "Review privacy",
            Self::Folder => "Choose folder",
            Self::Markets => "Add symbol",
            Self::Tiles => "Set up tiles",
        }
    }
    pub fn page(self) -> Page {
        navigation::widget_page(self.widget())
    }
    pub fn missing(widget: Widget, config: &Config, calendar_connected: bool) -> Option<Self> {
        Some(match widget {
            Widget::Weather if config.location.is_none() => Self::Weather,
            Widget::Calendar if !calendar_connected => Self::Calendar,
            Widget::Projects if config.project_roots.is_empty() => Self::Projects,
            Widget::Github if config.github.repository.is_none() => Self::Github,
            Widget::Countdown if config.countdown.event.is_none() => Self::Countdown,
            Widget::Habits if config.habits.items.is_empty() => Self::Habits,
            Widget::Clipboard if !config.clipboard.capture => Self::Clipboard,
            Widget::Folder if config.folder.path.is_none() => Self::Folder,
            Widget::Markets if config.markets.symbols.is_empty() => Self::Markets,
            Widget::Tiles if config.tiles.tiles.is_empty() => Self::Tiles,
            _ => return None,
        })
    }
    pub fn needed(self, config: &Config, calendar_connected: bool) -> bool {
        config.data_visible(self.widget())
            && Self::missing(self.widget(), config, calendar_connected) == Some(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pending(config: &Config, calendar_connected: bool) -> Vec<Task> {
        Task::ALL
            .into_iter()
            .filter(|task| task.needed(config, calendar_connected))
            .collect()
    }
    #[test]
    fn setup_suggestions_follow_local_choices_without_enabling_collection() {
        use crate::widgets::{countdown, github, habits};

        let mut config = Config::default();
        config.widgets_visible = true;
        config.glance.enabled = false;
        config.enabled_widgets.clear();
        config.github.enabled = true;
        config.countdown.enabled = true;
        config.clipboard.enabled = true;
        config.habits.enabled = true;
        assert_eq!(
            pending(&config, false),
            vec![Task::Github, Task::Countdown, Task::Habits, Task::Clipboard,]
        );
        assert!(!config.clipboard.capture);
        config.widgets_visible = false;
        assert!(pending(&config, false).is_empty());
        config.widgets_visible = true;
        config.github.repository = Some(github::Repository::new("example/studio", false).unwrap());
        config.countdown.event =
            Some(countdown::Event::new("Trip", "2031-06-09", "", chrono::Local::now()).unwrap());
        config
            .habits
            .items
            .push(habits::Habit::new("Practice", &[]).unwrap());
        assert_eq!(pending(&config, false), vec![Task::Clipboard]);
        config.clipboard.capture = true;
        assert!(pending(&config, false).is_empty());
    }

    #[test]
    fn polish050_followups_only_include_selected_unconfigured_content() {
        let mut config = Config::default();
        config.widgets_visible = true;
        config.glance.enabled = false;
        config.enabled_widgets = vec!["clock".into(), "weather".into(), "projects".into()];
        config.location = None;
        config.project_roots.clear();
        assert_eq!(pending(&config, false), vec![Task::Weather, Task::Projects]);
        config.project_roots.push("~/Projects".into());
        assert_eq!(pending(&config, false), vec![Task::Weather]);
        config.widgets_visible = false;
        assert!(pending(&config, false).is_empty());
        assert!(config.widget_selected(Widget::Weather));
    }
    #[test]
    fn polish050_followups_honor_group_sections() {
        let mut config = Config::default();
        config.widgets_visible = true;
        config.glance.enabled = true;
        config.glance.show_weather = true;
        config.glance.show_calendar = true;
        config.location = None;
        config.enabled_widgets.clear();
        assert_eq!(pending(&config, false), vec![Task::Weather, Task::Calendar]);
        assert_eq!(pending(&config, true), vec![Task::Weather]);
        config.glance.show_calendar = false;
        config.glance.show_weather = false;
        assert!(pending(&config, false).is_empty());
    }
}
