//! Optional desktop tools. Only launch destinations are saved, and only
//! in local preferences. Briefings borrow the existing providers.
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Briefing {
    pub enabled: bool,
    pub show_agenda: bool,
}

impl Default for Briefing {
    fn default() -> Self {
        Self {
            enabled: false,
            show_agenda: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Scratchpad {
    pub enabled: bool,
    pub show_preview: bool,
}
impl Default for Scratchpad {
    fn default() -> Self {
        Self {
            enabled: false,
            show_preview: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct QuickLaunch {
    pub enabled: bool,
    pub show_labels: bool,
    pub items: Vec<Shortcut>,
}
impl Default for QuickLaunch {
    fn default() -> Self {
        Self {
            enabled: false,
            show_labels: true,
            items: vec![],
        }
    }
}

pub const MAX_SHORTCUTS: usize = 16;
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Shortcut {
    pub name: String,
    pub target: Target,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Target {
    App { id: String, icon: String },
    Folder { path: PathBuf },
    Link { url: String },
}

fn web(value: &str) -> Option<reqwest::Url> {
    if !super::valid_label(value, 1024) || value.trim() != value {
        return None;
    }
    let url = reqwest::Url::parse(value).ok()?;
    (matches!(url.scheme(), "https" | "http")
        && url.host().is_some()
        && url.username().is_empty()
        && url.password().is_none())
    .then_some(url)
}

impl Shortcut {
    pub fn application(app: &crate::desktop::apps::AppInfo) -> Self {
        let mut icon = app.icon.clone();
        if !super::valid_label(&icon, 192) || icon.contains('/') {
            icon = "application-x-executable".into();
        }
        Self {
            name: app.name.chars().take(48).collect(),
            target: Target::App {
                id: app.id.clone(),
                icon,
            },
        }
    }
    pub fn destination(name: &str, target: &str) -> Result<Self, &'static str> {
        let text = target.trim();
        let (default, target) = if let Some(url) = web(text) {
            (
                url.host_str()
                    .unwrap_or_default()
                    .trim_start_matches("www.")
                    .to_string(),
                Target::Link { url: text.into() },
            )
        } else {
            let path = if let Some(relative) = text.strip_prefix("~/") {
                dirs::home_dir()
                    .ok_or("Home is unavailable.")?
                    .join(relative)
            } else {
                Path::new(text).to_path_buf()
            };
            if !path.is_absolute() {
                return Err("Paste an http or https address, or an absolute folder path.");
            }
            (
                path.file_name()
                    .map_or_else(|| "/".into(), |p| p.to_string_lossy().into_owned()),
                Target::Folder { path },
            )
        };
        let name = if name.trim().is_empty() {
            default.chars().take(48).collect()
        } else {
            name.trim().to_string()
        };
        let shortcut = Self { name, target };
        shortcut
            .valid()
            .then_some(shortcut)
            .ok_or("Use a short name and a valid address.")
    }
    pub fn icon(&self) -> &str {
        match &self.target {
            Target::App { icon, .. } => icon,
            Target::Folder { .. } => "folder",
            Target::Link { .. } => "web-browser",
        }
    }
    pub fn description(&self) -> String {
        match &self.target {
            Target::App { id, .. } => id.clone(),
            Target::Folder { path } => path.display().to_string(),
            Target::Link { url } => url.clone(),
        }
    }
    pub(crate) fn valid(&self) -> bool {
        super::valid_label(&self.name, 48)
            && match &self.target {
                Target::App { id, icon } => {
                    super::valid_label(id, 240)
                        && !id.starts_with('-')
                        && !id.contains('/')
                        && !id.chars().any(char::is_whitespace)
                        && super::valid_label(icon, 192)
                        && !icon.contains('/')
                }
                Target::Folder { path } => {
                    path.is_absolute() && path.to_str().is_some_and(|s| super::valid_label(s, 1024))
                }
                Target::Link { url } => web(url).is_some(),
            }
    }
    pub fn same_destination(&self, other: &Self) -> bool {
        match (&self.target, &other.target) {
            (Target::App { id: a, .. }, Target::App { id: b, .. }) => a == b,
            (Target::Link { url: a }, Target::Link { url: b }) => web(a) == web(b),
            _ => self.target == other.target,
        }
    }
}

/// Move between stable identities under the preferences lock. A parallel
/// rename or removal invalidates the gesture, unrelated pins are retained.
pub(crate) fn move_shortcut_at(
    path: &Path,
    from: &Shortcut,
    to: &Shortcut,
) -> Result<crate::config::Config, String> {
    let result = crate::config::patch_config(path, |value| {
        let items = value
            .get_mut("quick_launch")
            .and_then(|section| section.get_mut("items"))
            .ok_or("Shortcuts have changed.")?;
        if !valid(items) {
            return Err("Shortcuts have changed.".into());
        }
        let items = items.as_array_mut().ok_or("No shortcuts")?;
        let position = |item: &Shortcut| -> Result<usize, String> {
            let key = serde_json::to_value(item).map_err(|e| e.to_string())?;
            items
                .iter()
                .position(|v| *v == key)
                .ok_or_else(|| "Shortcut has changed.".into())
        };
        let (source, destination) = (position(from)?, position(to)?);
        let item = items.remove(source);
        items.insert(destination, item);
        Ok(())
    })?;
    crate::config::Config::from_saved_value(result)
}

pub fn valid(value: &serde_json::Value) -> bool {
    serde_json::from_value::<Vec<Shortcut>>(value.clone()).is_ok_and(|items| {
        items.len() <= MAX_SHORTCUTS
            && items
                .iter()
                .enumerate()
                .all(|(i, s)| s.valid() && !items[..i].iter().any(|a| a.same_destination(s)))
    })
}

#[derive(Clone, Default)]
pub struct Brief {
    pub weather: Option<(String, String, &'static str)>,
    pub weather_status: Option<String>,
    pub city: Option<String>,
    pub events: Vec<Appointment>,
    pub calendar_note: Option<String>,
    pub reminder: Option<(String, String)>,
}

#[derive(Clone)]
pub struct Appointment {
    pub time: String,
    pub title: String,
    pub key: Option<String>,
}

impl Brief {
    /// A day to show before there is one: the person's own place, if they
    /// chose one, and plans anybody could have.
    pub fn example(config: &crate::config::Config) -> Self {
        Self {
            weather: Some((
                "21°".into(),
                "Partly cloudy".into(),
                "weather-few-clouds-symbolic",
            )),
            weather_status: None,
            city: config.location.as_ref().map(|place| place.name.clone()),
            events: vec![
                Appointment {
                    time: "10:30".into(),
                    title: "Design review".into(),
                    key: None,
                },
                Appointment {
                    time: "14:00".into(),
                    title: "Planning".into(),
                    key: None,
                },
            ],
            calendar_note: None,
            reminder: Some(("Weekend trip".into(), "2 days".into())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quick_launch_moves_preserve_new_pins_and_reject_stale_edits() {
        let path = std::env::temp_dir().join(format!("halcyon-reorder-{}", std::process::id()));
        std::fs::create_dir(&path).unwrap();
        let file = path.join("config.json");
        let make = |n| Shortcut::destination("", &format!("https://example.org/{n}")).unwrap();
        let (a, b, c, d) = (make(1), make(2), make(3), make(4));
        let saved = serde_json::json!({"quick_launch":{"items":[a, d, b, c],"show_labels":false},"clock":{"show_date":false}});
        std::fs::write(&file, saved.to_string()).unwrap();
        let after = move_shortcut_at(&file, &a, &c).unwrap();
        assert_eq!(after.quick_launch.items, vec![d, b, c.clone(), a.clone()]);
        assert!(!after.quick_launch.show_labels && !after.clock.show_date);
        let unchanged = std::fs::read(&file).unwrap();
        let mut stale = a;
        stale.name = "Old name".into();
        assert!(move_shortcut_at(&file, &stale, &c).is_err());
        assert_eq!(std::fs::read(&file).unwrap(), unchanged);
        let invalid = r#"{"quick_launch":false}"#;
        std::fs::write(&file, invalid).unwrap();
        assert!(move_shortcut_at(&file, &stale, &c).is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), invalid);
        std::fs::remove_dir_all(path).unwrap();
    }

    #[test]
    fn shortcuts_are_data_and_remain_local() {
        for bad in [
            "javascript:alert(1)",
            "--run",
            "./unsafe",
            "file:///tmp/x",
            "data:text/html,hi",
            "http://user:pw@host",
            "https://foo\nbar",
        ] {
            assert!(Shortcut::destination("", bad).is_err(), "{bad}");
        }
        let link = Shortcut::destination("", "https://www.example.org").unwrap();
        assert_eq!(link.name, "example.org");
        let folder = Shortcut::destination("", "/tmp/a b").unwrap();
        assert_eq!(folder.name, "a b");
        assert!(valid(&serde_json::json!([link, folder])));
        assert!(!valid(&serde_json::json!([link, link])));
        let args = serde_json::json!([{"name":"Test","target":{"kind":"app","id":"--help","icon":"test"}}]);
        assert!(!valid(&args));
    }
}
