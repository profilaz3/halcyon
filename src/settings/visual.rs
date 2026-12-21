//! Direct manipulation inside the existing Look studio. Drag samples are
//! projections only. A release sends one validated edit to the studio.
use super::*;
use crate::config::{ColorPolicy, ColorSource, MIN_CARD_OPACITY};
use crate::desktop_theme::{Family, Shadow};
use crate::materials::{Finish, Kind, Target};
use crate::rain::{Effect, Glass, GlassMode};
use crate::settings::profiles::studio::{Edit, Element as Part, Pick, Start};

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Tab {
    #[default]
    Style,
    Wallpaper,
    Surface,
    Colors,
    Type,
    Glass,
    More,
}
impl Tab {
    pub const ALL: [Self; 7] = [
        Self::Style,
        Self::Wallpaper,
        Self::Surface,
        Self::Colors,
        Self::Type,
        Self::Glass,
        Self::More,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Style => "Themes",
            Self::Wallpaper => "Wallpaper",
            Self::Surface => "Surfaces",
            Self::Colors => "Color",
            Self::Type => "Type",
            Self::Glass => "Lens",
            Self::More => "More",
        }
    }
}
#[derive(Default)]
pub(super) struct State {
    pub open: bool,
    pub target: Option<Widget>,
    pub tab: Tab,
    pub compare: bool,
    pub slider: Option<Change>,
    picture_dialog: Option<u64>,
}

impl State {
    pub(super) fn cancel_gesture(&mut self) {
        self.slider = None;
        self.compare = false;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dial {
    Opacity,
    Radius,
    Outline,
    Tint,
    Blur,
    Frost,
    Color,
    Density,
    Curve,
}
impl Dial {
    pub fn range(self) -> std::ops::RangeInclusive<u8> {
        match self {
            Self::Opacity => MIN_CARD_OPACITY..=100,
            Self::Outline => 0..=50,
            Self::Radius | Self::Blur | Self::Curve => 0..=32,
            _ => 0..=100,
        }
    }
}

#[derive(Clone, Debug)]
pub enum Change {
    Set(Dial, u8, Option<Widget>),
    Glass(Option<Widget>, Option<GlassMode>),
    Shadow(Option<Shadow>),
    Font(bool, Option<String>),
    Family(Family),
    Material(Option<Kind>),
    Surface(Option<crate::desktop_theme::Surface>),
    ContrastAssist(bool),
    Match([u8; 3], bool),
    Accent([u8; 3]),
}
#[derive(Clone, Debug)]
pub enum Action {
    Open,
    Close,
    Target(Option<Widget>),
    Tab(Tab),
    Compare(bool),
    CancelGesture,
    Try(Change),
    Commit,
    Set(Change),
    Generate,
    Wallpaper(Pick),
    ChoosePicture,
    PictureChosen(u64, Result<Option<std::path::PathBuf>, String>),
}

pub(super) fn glass(c: &Config, target: Option<Widget>) -> Option<Glass> {
    let _target = target.map(crate::widget_style::for_card);
    crate::widget_style::selected_glass(c)
}

fn set_glass(config: &mut Config, target: Option<Widget>, value: Option<Glass>) {
    let rain = &mut config.rain;
    if let Some(widget) = target {
        rain.finishes.set_individual(widget, value);
    } else if value.is_some() {
        rain.enabled = true;
        rain.weather = false;
        rain.widget_glass = false;
        rain.effect = Effect::Lens;
        rain.glass = value;
    } else if rain.effect == Effect::Lens {
        // Turning off the shared lens keeps the settings and per-card choices.
        rain.enabled = false;
    }
}

impl Change {
    /// Return only touched members. A full serialization of the preview
    /// would bring personal settings and placements into a portable look.
    pub(in crate::settings) fn project(
        &self,
        c: &mut Config,
    ) -> Result<Vec<(&'static str, serde_json::Value)>, String> {
        use Dial::*;
        let mut fields = vec![];
        let mut set = |pointer, value| fields.push((pointer, value));
        match self {
            Self::Set(dial, value, target) => {
                let v = *value;
                if !dial.range().contains(&v) {
                    return Err("Choose a value within the slider range.".into());
                }
                let a = &mut c.appearance;
                let key = match dial {
                    Opacity => {
                        a.opacity = v;
                        "/appearance/opacity"
                    }
                    Radius => {
                        a.corner_radius = v.into();
                        "/appearance/corner_radius"
                    }
                    Outline => {
                        a.border_opacity = v;
                        "/appearance/border_opacity"
                    }
                    Tint => {
                        a.widget_tint = v;
                        "/appearance/widget_tint"
                    }
                    _ => {
                        let mut g = glass(c, *target).ok_or("Choose a glass finish first.")?;
                        match dial {
                            Blur => g.blur = v,
                            Frost => g.frost = v,
                            Color => g.tint = v,
                            Density => g.opacity = v,
                            Curve => g.radius = Some(v),
                            _ => unreachable!(),
                        }
                        set_glass(c, *target, Some(g));
                        set("/rain", json!(c.rain));
                        return Ok(fields);
                    }
                };
                set(key, json!(v));
                let bit = crate::desktop::actions::override_for_widget(key);
                if bit != 0 {
                    a.overrides |= bit;
                    set("/appearance/overrides", json!(a.overrides));
                }
            }
            Self::Glass(target, mode) => {
                let next = mode.map(|mode| glass(c, *target).unwrap_or_default().preset(mode));
                set_glass(c, *target, next);
                set("/rain", json!(c.rain));
            }
            Self::Material(kind) => {
                // Widget materials inherit the shared desktop finish until
                // the user explicitly chooses one. Bar overrides stay intact.
                let finish = kind.map(|kind| {
                    c.materials
                        .widgets()
                        .filter(|f| f.kind == kind)
                        .unwrap_or_else(|| Finish::new(kind))
                });
                c.materials.set(Target::Widgets, finish);
                set(Target::Widgets.pointer(), json!(finish));
            }
            Self::Surface(choice) => {
                let a = &mut c.appearance;
                // Legacy palettes do not have a surface role. Keep their colors
                // and saved geometry when opting into a surface for the first time.
                if choice.is_some() && a.family.is_none() {
                    a.family = Some(if a.wallpaper_light {
                        Family::Paper
                    } else {
                        Family::Soft
                    });
                    set("/appearance/family", json!(a.family));
                }
                a.surface = *choice;
                let key = "/appearance/surface";
                let bit = crate::desktop::actions::override_for_widget(key);
                if choice.is_some() {
                    a.overrides |= bit;
                } else {
                    a.overrides &= !bit;
                }
                set(key, json!(choice));
                set("/appearance/overrides", json!(a.overrides));
            }
            Self::ContrastAssist(enabled) => {
                let key = "/appearance/contrast_assist";
                c.appearance.contrast_assist = *enabled;
                c.appearance.overrides |= crate::desktop::actions::override_for_widget(key);
                set(key, json!(enabled));
                set("/appearance/overrides", json!(c.appearance.overrides));
            }
            Self::Shadow(choice) => {
                c.appearance.widget_shadow = *choice;
                set("/appearance/widget_shadow", json!(choice));
            }
            Self::Font(clock, name) => {
                if *clock {
                    c.clock_font = name.clone();
                    set("/clock_font", json!(name));
                } else {
                    c.widget_font = name.clone();
                    set("/widget_font", json!(name));
                }
            }
            Self::Family(family) => {
                let a = &mut c.appearance;
                let keep = crate::desktop::profiles::themes::CardEdits::from(*a);
                a.family = Some(*family);
                (a.opacity, a.corner_radius, a.border_opacity) = family.geometry();
                keep.preview(a);
                set("/appearance/family", json!(family));
                set("/appearance/opacity", json!(a.opacity));
                set("/appearance/corner_radius", json!(a.corner_radius));
                set("/appearance/border_opacity", json!(a.border_opacity));
            }
            Self::Match(rgb, _) | Self::Accent(rgb) => {
                let auto = matches!(self, Self::Match(..));
                let a = &mut c.appearance;
                a.color_source = ColorSource::Custom;
                a.color_policy = Some(if auto {
                    ColorPolicy::Wallpaper
                } else {
                    ColorPolicy::Custom
                });
                a.wallpaper_colors = auto;
                a.accent = Some(*rgb);
                set("/appearance/color_source", json!(a.color_source));
                set("/appearance/color_policy", json!(a.color_policy));
                set("/appearance/wallpaper_colors", json!(auto));
                set("/appearance/accent", json!(rgb));
                if let Self::Match(_, light) = self {
                    a.wallpaper_light = *light;
                    a.widget_tint = if *light { 60 } else { 78 };
                    set("/appearance/wallpaper_light", json!(a.wallpaper_light));
                    set("/appearance/widget_tint", json!(a.widget_tint));
                    // Preserve the user's selected style. Legacy colors acquire
                    // a wallpaper-aware family for the first time.
                    if a.family.is_none() {
                        a.family = Some(if *light { Family::Mist } else { Family::Orbit });
                        set("/appearance/family", json!(a.family));
                    }
                }
            }
        }
        Ok(fields)
    }
}

impl Settings {
    pub(super) fn painting(&self) -> bool {
        self.page == Page::AppearanceMenu || self.visual.open
    }

    fn paint_draft(&mut self, edit: Edit) -> Task<Message> {
        if self.page == Page::AppearanceMenu && self.profiles.studio.is_none() {
            // Create the sparse draft only on the first edit. Never capture
            // the user's other desktop domains as a side effect of browsing.
            self.profiles
                .update(profiles::Message::Studio(Edit::Start(Start::Appearance)));
        }
        self.update_profiles(profiles::Message::Studio(edit))
    }

    pub(super) fn update_visual(&mut self, action: Action) -> Task<Message> {
        let studio = |edit| profiles::Message::Studio(edit);
        if matches!(action, Action::Open) {
            if self.native_busy || self.profiles.busy() {
                return Task::none();
            }
            let task = if self.page == Page::Themes {
                self.update_profiles(studio(Edit::Start(Start::Desktop)))
            } else {
                Task::none()
            };
            if self.page == Page::DesktopProfiles
                && self.profiles.studio.as_ref().is_some_and(|d| !d.reviewing)
            {
                self.visual = State {
                    open: true,
                    tab: Tab::Glass,
                    ..State::default()
                };
            }
            return task;
        }
        if self.page != Page::AppearanceMenu
            && (self.page != Page::DesktopProfiles
                || !self.visual.open
                || self.profiles.studio.is_none())
        {
            return Task::none();
        }
        if matches!(action, Action::CancelGesture) {
            self.visual.cancel_gesture();
            return Task::none();
        }
        if self
            .profiles
            .studio
            .as_ref()
            .is_some_and(|d| d.reviewing || d.picking.is_some())
        {
            return Task::none();
        }
        if let Action::Compare(value) = action {
            self.visual.compare = value;
            return Task::none();
        }
        self.visual.compare = false;
        if self.native_busy || self.profiles.busy() {
            self.visual.slider = None;
            return Task::none();
        }
        let change = match action {
            Action::Open | Action::CancelGesture | Action::Compare(_) => None,
            Action::Close => {
                self.visual = State::default();
                None
            }
            Action::Target(widget) => {
                self.visual.target = widget;
                self.visual.tab = Tab::Glass;
                self.visual.slider = None;
                None
            }
            Action::Tab(tab) => {
                self.visual.tab = tab;
                self.visual.slider = None;
                if tab == Tab::Type && self.font_catalog.is_none() && !self.font_loading {
                    self.font_loading = true;
                    return cosmic::task::future(async {
                        Message::FontCatalogReady(
                            tokio::task::spawn_blocking(
                                crate::desktop::appearance::catalog::FontCatalog::installed,
                            )
                            .await
                            .unwrap_or_default(),
                        )
                    });
                }
                None
            }
            Action::Try(change) => {
                self.visual.slider = Some(change);
                None
            }
            Action::Commit => self.visual.slider.take(),
            Action::Set(change) => Some(change),
            Action::ChoosePicture => {
                if self.visual.picture_dialog.is_some() {
                    return Task::none();
                }
                static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
                let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                self.visual.picture_dialog = Some(id);
                return wallpaper::dialog(wallpaper::Request { id, folder: false }, |result| {
                    let wallpaper::Message::Picked(id, result) = result else {
                        unreachable!()
                    };
                    Message::Visual(Action::PictureChosen(id, result))
                });
            }
            Action::PictureChosen(id, result) => {
                if self.visual.picture_dialog != Some(id) {
                    return Task::none();
                }
                self.visual.picture_dialog = None;
                match result {
                    Ok(Some(path)) => {
                        return self.paint_draft(Edit::Pick(Part::Wallpaper, Pick::Picture(path)));
                    }
                    Ok(None) => (),
                    Err(error) => self.profiles.notice = Some(desktop::Notice::Error(error)),
                }
                None
            }
            Action::Wallpaper(pick) => {
                self.visual.slider = None;
                return self.paint_draft(Edit::Pick(Part::Wallpaper, pick));
            }
            Action::Generate => {
                use crate::desktop::wallpaper::automatic;
                self.profiles.visible_palette().and_then(|palette| {
                    let family = self.profiles.preview()?.config.as_ref()?.appearance.family;
                    Some(Change::Match(
                        automatic::recommended_for(palette, family)?,
                        automatic::light(palette),
                    ))
                })
            }
        };
        if let Some(change) = change {
            self.visual.slider = None;
            return self.paint_draft(Edit::Paint(change));
        }
        Task::none()
    }
}
