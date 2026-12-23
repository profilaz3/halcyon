//! Settings ownership, search and the shared pending/Undo controls.
#[cfg(test)]
pub(super) use super::preference_undo::PreferenceUndo;
use super::{AppSettingsPage, Message, Page, Settings};
use crate::desktop::panels::PanelKind;
use cosmic::app::Task;

#[cfg(test)]
#[path = "navigation_ux_tests.rs"]
mod ux_regressions;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum SearchOpen {
    StarterLook(&'static str),
    WidgetGlass,
    WidgetThemes,
    Library {
        on_desktop: bool,
    },
    #[default]
    None,
    City,
    Effects,
    Styles,
    Readability,
    /// The widget material's see-through control.
    Transparency,
    Metric(crate::config::DevboxSection),
    /// Arrange widgets: the editor on the desktop (see `ArrangeWidgets`).
    Arrange,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SearchHit {
    pub page: Page,
    pub label: &'static str,
    pub terms: &'static str,
    pub advanced: bool,
    anchor: &'static str,
    destination: AppSettingsPage,
    pub(super) bar: Option<crate::desktop::panels::PanelKind>,
    pub(super) open: SearchOpen,
    /// The folded section that holds an advanced control, as the screen
    /// names it. Left out when its name depends on the page’s state.
    section: Option<&'static str>,
    /// The label is the name of the page, tab or bar the result opens. Such
    /// a result comes before the rows on that page.
    names_page: bool,
}

impl SearchHit {
    pub(super) fn app_destination(self) -> AppSettingsPage {
        self.destination
    }
    /// Which object tab holds this control.
    pub(super) fn object_tab(self) -> ObjectTab {
        match self.anchor {
            "widget-design" | "dock-advanced" | "dock-corners" | "music-visualizers"
            | "music-spectrum" | "music-album-light" => {
                ObjectTab::Design
            }
            _ => ObjectTab::Content,
        }
    }
    /// The page this result opens: a bar's result opens that bar's page.
    pub fn target(self) -> Page {
        match self.bar {
            Some(bar) if self.page.bar().is_some() => Page::of_bar(bar),
            _ => self.page,
        }
    }

    pub fn anchor(self) -> &'static str {
        self.anchor
    }
    #[cfg(test)]
    pub(super) fn names_page_result(&self) -> bool {
        self.names_page
    }
    /// This result opens the screen `screen` shows.
    #[cfg(test)]
    pub(super) fn opens(&self, screen: &Self) -> bool {
        self.page.canonical() == screen.page.canonical()
            && (self.page != Page::General || self.destination == screen.destination)
            && (self.bar.is_none() || self.bar == screen.bar)
    }
    /// Both open the same row on the same screen.
    fn same_row(&self, other: &Self) -> bool {
        self.page.canonical() == other.page.canonical()
            && self.label == other.label
            && self.bar == other.bar
            && (self.page != Page::General || self.destination == other.destination)
    }
    const fn at(mut self, anchor: &'static str) -> Self {
        self.anchor = anchor;
        self
    }
    const fn destination(mut self, destination: AppSettingsPage) -> Self {
        self.destination = destination;
        self
    }
    const fn open(mut self, open: SearchOpen) -> Self {
        self.open = open;
        self
    }
    const fn bar(mut self, bar: crate::desktop::panels::PanelKind) -> Self {
        self.bar = Some(bar);
        self
    }
    const fn section(mut self, section: &'static str) -> Self {
        self.section = Some(section);
        self
    }
    const fn names_page(mut self) -> Self {
        self.names_page = true;
        self
    }
    /// Where the result is, as the sidebar, tab and section name it. A
    /// step that repeats the one before it is left out.
    pub(super) fn crumb(self) -> String {
        let owner = self.page.navigation_owner(self.open == SearchOpen::WidgetGlass);
        let page = if self.page == Page::General {
            self.destination.tab_title()
        } else if let Some(bar) = self.bar.filter(|_| self.page.bar().is_some()) {
            bar.title()
        } else {
            owner.nav_title()
        };
        let section = self.section.filter(|_| self.advanced);
        let mut steps: Vec<&str> = Vec::new();
        for step in [Some(self.page.menu().nav_title()), Some(page), section]
            .into_iter()
            .flatten()
        {
            if steps.last() != Some(&step) && step != self.label {
                steps.push(step);
            }
        }
        steps.join(" › ")
    }
}

impl Settings {
    pub(super) fn prepare_search_control(&mut self, hit: SearchHit) {
        match hit.open {
            SearchOpen::StarterLook(id) => {
                self.home_edit.tab = super::home_edit::Tab::Looks;
                self.point_at_look(Some(id));
            }
            SearchOpen::WidgetThemes => {
                self.visual.cancel_gesture();
                self.visual.tab = super::visual::Tab::Style;
            }
            SearchOpen::Library { on_desktop } => {
                self.library_query.clear();
                self.library_on_desktop = on_desktop;
            }
            SearchOpen::WidgetGlass if hit.anchor() == EFFECT_POWER.anchor() => {
                self.open_sections.insert("customize-widget-glass");
            }
            SearchOpen::Readability | SearchOpen::Transparency => {
                self.material_target = crate::materials::Target::Widgets;
                self.material_adjust = true;
            }
            _ => {}
        }
    }
}

pub fn reveal(target: &'static str) -> Task<Message> {
    use cosmic::iced::runtime::{Action, task};
    task::effect(Action::widget(Reveal {
        target: Some(cosmic::widget::Id::new(target)),
        show_context: true,
        ..Default::default()
    }))
}

/// The sidebar's scroll area.
pub(super) const SIDEBAR: &str = "settings-sidebar";

/// Scrolls the sidebar until the entry for `page` is in view.
pub(super) fn reveal_in_sidebar(page: Page) -> Task<Message> {
    use cosmic::iced::runtime::{Action, task};
    let root = page.menu();
    let id = if root == Page::PINNED {
        "nav-changes".to_owned()
    } else {
        format!("nav-{}", root.key())
    };
    task::effect(Action::widget(Reveal {
        target: Some(cosmic::widget::Id::new(id)),
        ..Default::default()
    }))
}

/// Reveal inside every containing scroll area, including independent inspectors.
/// The same operation handles keyboard focus; resizing does not reset offsets.
#[derive(Default)]
pub(super) struct Reveal {
    show_context: bool,
    target: Option<cosmic::widget::Id>,
    offset: cosmic::iced::Vector,
    scopes: Vec<(cosmic::widget::Id, cosmic::iced::Rectangle, f32, f32)>,
    pending: Option<(
        Option<cosmic::widget::Id>,
        cosmic::iced::Rectangle,
        cosmic::iced::Rectangle,
        cosmic::iced::Vector,
    )>,
    moves: Vec<(cosmic::widget::Id, f32)>,
}
impl Reveal {
    #[cfg(test)]
    pub(super) fn target(id: &str) -> Self {
        Self {
            target: Some(cosmic::widget::Id::new(id.to_owned())),
            ..Default::default()
        }
    }
    fn show(&mut self, bounds: cosmic::iced::Rectangle) {
        let mut top = bounds.y - self.offset.y;
        for (id, view, scroll, maximum) in self.scopes.iter().rev() {
            let height = bounds.height.min((view.height - 12.).max(1.));
            let margin = if self.show_context {
                ((view.height - height) * 0.25).clamp(6., 120.)
            } else {
                6.
            };
            let delta = if top < view.y + margin {
                top - view.y - margin
            } else if top + height > view.y + view.height - margin {
                top + height - view.y - view.height + margin
            } else {
                0.
            };
            let next = (scroll + delta).clamp(0., *maximum);
            if (next - scroll).abs() > 0.5 {
                self.moves.push((id.clone(), next));
                top -= next - scroll;
            }
        }
    }
}
impl cosmic::iced::advanced::widget::Operation for Reveal {
    fn traverse(&mut self, f: &mut dyn FnMut(&mut dyn cosmic::iced::advanced::widget::Operation)) {
        let previous = (self.offset, self.scopes.len());
        if let Some((id, mut bounds, content, translation)) = self.pending.take() {
            bounds.x -= self.offset.x;
            bounds.y -= self.offset.y;
            if let Some(id) = id {
                self.scopes.push((
                    id,
                    bounds,
                    translation.y,
                    (content.height - bounds.height).max(0.),
                ));
            }
            self.offset += translation;
        }
        f(self);
        self.offset = previous.0;
        self.scopes.truncate(previous.1);
    }
    fn scrollable(
        &mut self,
        id: Option<&cosmic::widget::Id>,
        bounds: cosmic::iced::Rectangle,
        content: cosmic::iced::Rectangle,
        translation: cosmic::iced::Vector,
        _: &mut dyn cosmic::iced::advanced::widget::operation::Scrollable,
    ) {
        self.pending = Some((id.cloned(), bounds, content, translation));
    }
    fn container(&mut self, id: Option<&cosmic::widget::Id>, bounds: cosmic::iced::Rectangle) {
        if self.target.is_some() && id == self.target.as_ref() {
            self.show(bounds);
        }
    }
    fn focusable(
        &mut self,
        id: Option<&cosmic::widget::Id>,
        bounds: cosmic::iced::Rectangle,
        state: &mut dyn cosmic::iced::advanced::widget::operation::Focusable,
    ) {
        if (self.target.is_none() && state.is_focused())
            || (self.target.is_some() && id == self.target.as_ref())
        {
            self.show(bounds);
        }
    }
    fn finish(&self) -> cosmic::iced::advanced::widget::operation::Outcome<()> {
        use cosmic::iced::advanced::widget::operation::Outcome;
        if self.moves.is_empty() {
            Outcome::None
        } else {
            Outcome::Chain(Box::new(ScrollTargets(self.moves.clone())))
        }
    }
}
struct ScrollTargets(Vec<(cosmic::widget::Id, f32)>);
impl cosmic::iced::advanced::widget::Operation for ScrollTargets {
    fn traverse(&mut self, f: &mut dyn FnMut(&mut dyn cosmic::iced::advanced::widget::Operation)) {
        f(self);
    }
    fn scrollable(
        &mut self,
        id: Option<&cosmic::widget::Id>,
        _: cosmic::iced::Rectangle,
        _: cosmic::iced::Rectangle,
        _: cosmic::iced::Vector,
        state: &mut dyn cosmic::iced::advanced::widget::operation::Scrollable,
    ) {
        if let Some((_, y)) = self.0.iter().find(|(target, _)| Some(target) == id) {
            state.scroll_to(
                cosmic::iced::advanced::widget::operation::scrollable::AbsoluteOffset {
                    x: None,
                    y: Some(*y),
                },
            );
        }
    }
}

/// The dock and panel’s folded section, as its toggle and search name it.
pub(super) const BAR_ADVANCED: &str = "Corners, spacing and timing";
/// The Windows page’s folded section, as its toggle and search name it.
const WINDOW_DETAILS: &str = "Corners, outline color and shadows";

// Every label is the name its screen shows for the row or heading a result
// opens; other words people may use belong in the terms.
pub(super) const WIDGET_READABILITY: SearchHit = hit(
    Page::Appearance,
    "Easier to read",
    "widget readability contrast readable bright wallpaper small text on busy wallpapers daily overview",
    true,
)
.at("contrast-assist")
.open(SearchOpen::Readability);

/// The Weather page's city, ready to type; Time of day links here.
pub(super) const WEATHER_LOCATION: SearchHit = hit(
    Page::Weather,
    "Location",
    "weather location city forecast belgrade search",
    false,
)
.open(SearchOpen::City);
/// The folded theme colors on Colors & typography, where a style's window
/// background can be set by hand. Appearance's Window tone links here. It
/// stays out of the search index: its toggle's name carries an arrow.
pub(super) const ADVANCED_THEME_COLORS: SearchHit =
    hit(Page::DesktopAppearance, "Advanced theme colors", "", true)
        .at("appearance-advanced-colors");
/// The dock's hide timing, in its folded section; Accessibility links here.
pub(super) const DOCK_HIDE_TIMING: SearchHit = hit(
    Page::DesktopDock,
    "Hide timing",
    "dock timing hide delay slide speed duration reveal autohide",
    true,
)
.at("dock-timing")
.bar(PanelKind::Dock)
.section(BAR_ADVANCED);
pub(super) const HOME: SearchHit = hit(
    Page::Home,
    "Looks",
    "looks home overview start everything whole desktop picture parts colors themes",
    false,
)
.names_page();
pub(super) const LOOKS: SearchHit = hit(
    Page::DesktopProfiles,
    "Looks",
    "setups profiles presets starter looks saved keep my constellation constellations cosmic colors and wallpaper calm evening focus workbench paper rose clean desktop presentation welcome rain snow fog weather mix combine import share file save current export backup start workspace choose apps launch",
    false,
)
.names_page();
pub(super) const STARTUP: SearchHit = hit(
    Page::General,
    "Running and startup",
    // Uninstall and remove find Stop using Halcyon, the row on this page.
    "general halcyon app settings startup login sign in background service running stopped stop start on off setup again",
    false,
)
.names_page();
/// The featured style gallery leads these same destinations in the Appearance directory.
pub(super) const APPEARANCE_PAGES: &[(Page, &str)] = &[
    (Page::Appearance, "Glass, tint and corners"),
    (Page::DesktopAppearance, "Accent, fonts and icons"),
    (Page::DesktopWallpaper, "Picture, color or slideshow"),
    (Page::WeatherEffects, "Rain, snow, fog and clouds"),
];

/// The Desktop submenu follows the same order as its directory.
pub(super) const DESKTOP_GROUPS: &[(&str, &[(Page, &str)])] = &[
    (
        "Bars and menus",
        &[
            (Page::Bars, "Edge, size, hiding and applets"),
            (Page::ActivityIsland, "Music, timers and devices"),
            (Page::EdgeMenu, "App and folder shortcuts"),
        ],
    ),
    (
        "Workspace",
        &[
            (Page::DesktopWindows, "Workspaces, tiling and shortcuts"),
            (Page::DesktopIcons, "Files, folders and drives"),
            (Page::DesktopMotion, "Motion and readability"),
        ],
    ),
];

pub(super) const fn bar_shape(bar: PanelKind) -> SearchHit {
    let page = Page::of_bar(bar);
    hit(page, "Shape", "floating groups islands split bar segments", false)
        .at("bar-shape")
        .bar(bar)
}

pub(super) const fn bar_applets(bar: PanelKind) -> SearchHit {
    hit(Page::of_bar(bar), "Applets", "", false)
        .at(match bar {
            PanelKind::Dock => "dock-items",
            PanelKind::Panel => "panel-items",
        })
        .bar(bar)
}

pub(super) const fn wallpaper_blend(bar: PanelKind) -> SearchHit {
    let page = Page::of_bar(bar);
    hit(
        page,
        "Blend into wallpaper",
        "penumbra fade gradient wallpaper blend",
        false,
    )
    .at("penumbra-controls")
    .bar(bar)
}
pub(super) const WORKSPACE_IDENTITIES: SearchHit = hit(
    Page::DesktopWindows,
    "Workspace identities",
    "work personal gaming switch widget layout and style by workspace",
    false,
)
.at("workspace-identities");
pub(super) const ISLANDS_PANEL: SearchHit = hit(
    Page::ActivityIsland,
    "Floating panel groups",
    "islands panel floating groups enable disable islands turn on turn off activate reinstall setup switch back standard cosmic panel sign out sign in",
    false,
)
.at("islands-activation");
pub(super) const RESUME_WORK: SearchHit =
    hit(Page::Projects, "Resume work", "editor terminal workspace checkout", false).at("project-resume");
pub(super) const ACTIVITY_ISLAND: SearchHit = hit(
    Page::ActivityIsland,
    "Activity Island",
    "activity pill island add remove from panel capsule notifications do not disturb dnd camera microphone privacy bluetooth devices battery low battery device connected headphones meetings music media style dark theme shelf files drop tray",
    false,
)
.names_page()
.at("activity-island");
pub(super) const ACCENT_COLOR: SearchHit = hit(
    Page::Themes,
    "Accent color",
    "accent colour colors highlight buttons wallpaper custom keep fixed suggestions",
    false,
)
.at("appearance-accent");
pub(super) const KEEP_WALLPAPER_COLOR: SearchHit = hit(
    Page::Themes,
    "Keep a wallpaper color",
    "fixed accent swatches suggestions pick picture colour",
    false,
)
.at("appearance-wallpaper-color");
pub(super) const WIDGET_STYLE: SearchHit = hit(
    Page::Themes,
    "Widget style",
    "widget cards card styles shape corners borders type soft outline paper bare glass dark glass shader grain sheen tinted frosted midnight terminal neon editorial retro pastel bauhaus",
    false,
)
.at("widget-style-picker");
pub(super) const SEE_THROUGH: SearchHit = hit(
    Page::Appearance,
    "Materials",
    "glass and transparency see-through widgets widget finish transparent transparency see through opacity clear glass frosted materials",
    false,
)
.names_page()
.at("material-scope")
.open(SearchOpen::Transparency);
/// The dock’s own see-through slider, which Materials links to.
pub(super) const DOCK_SEE_THROUGH: SearchHit = hit(
    Page::DesktopDock,
    "See-through",
    "dock transparent transparency opacity glass see through",
    false,
)
.at("native-bar-opacity")
.bar(crate::desktop::panels::PanelKind::Dock);
pub(super) const PANEL_SEE_THROUGH: SearchHit = hit(
    Page::DesktopPanel,
    "See-through",
    "panel transparent transparency opacity glass see through",
    false,
)
.at("native-bar-opacity")
.bar(crate::desktop::panels::PanelKind::Panel);
/// Blur behind frosted windows, which Materials links to.
pub(super) const WINDOW_BLUR: SearchHit = hit(
    Page::DesktopWindows,
    "Frosted surfaces and blur",
    "desktop effects blur frosted glass shadows windows transparent transparency",
    true,
)
.at("appearance-effects")
.open(SearchOpen::Effects)
.section(WINDOW_DETAILS);

pub(super) const SCREEN_SHARING: SearchHit = hit(
    Page::General,
    "Screen sharing mode",
    "privacy hide private content presentation stream share screen keyboard shortcut mask notifications clipboard",
    false,
)
.destination(AppSettingsPage::Privacy)
.at("sharing-options");
pub(super) const DAILY_BRIEFING: SearchHit = hit(
    Page::Briefing,
    "Daily Briefing",
    "morning today agenda weather countdown reminders",
    false,
)
.names_page();
pub(super) const QUICK_LAUNCH: SearchHit = hit(
    Page::QuickLaunch,
    "Quick Launch",
    "launch open apps shortcuts favorites files folder link bookmark drag reorder",
    false,
)
.names_page();
pub(super) const SCRATCHPAD: SearchHit = hit(
    Page::Scratchpad,
    "Scratchpad",
    "temporary snippets clipboard paste drop text links pictures edit note",
    false,
)
.names_page();
pub(super) const VISUAL_EDITOR: SearchHit = hit(
    Page::Themes,
    "Visual editor",
    "borderless widgets cards",
    false,
)
.at("theme-visual-editor");

pub(super) const PRIVACY: SearchHit = hit(
    Page::General,
    "Help improve Halcyon",
    "share usage data privacy sharing reporting anonymous telemetry statistics crashes system daily reports opt out",
    false,
)
.destination(AppSettingsPage::Privacy);

pub(super) const CHANGES: SearchHit = hit(
    Page::Changes,
    "Changes",
    "why did my desktop change history automatic scheduled undo recent changes log",
    false,
)
.names_page();
pub(super) const TIME_OF_DAY: SearchHit = hit(
    Page::DesktopAutomation,
    "Time of day",
    "change with time of day day and night style widget style moments clock night style adaptive daily cycle day evening night moments automation schedule automatic time displays monitors rules preset sun solar dawn sunrise noon golden hour sunset city timezone",
    false,
)
.names_page();
/// The widget font, with the other fonts; the Widgets page and the
/// Clock's "Same as widgets" link here.
pub(super) const WIDGET_FONT: SearchHit =
    hit(Page::DesktopAppearance, "Widget font", "", false).at("widget-font");
/// The day and night widget styles on Time of day; the Widgets page links
/// here.
pub(super) const DAY_AND_NIGHT_STYLES: SearchHit =
    hit(Page::Moments, "Showing now", "", false).at("moment-preview");
pub(super) const SCENE_COVERS_CLOCK: SearchHit =
    hit(Page::Clock, "Let the scene cover the clock", "", false);
pub(super) const MATCH_WEATHER: SearchHit =
    hit(Page::WeatherEffects, "Match the weather", "", false);
pub(super) const DEVICES: SearchHit = hit(
    Page::Devices,
    "Devices",
    "devices battery bluetooth headphones mouse keyboard controller phone kde connect gsconnect",
    false,
)
.names_page();
pub(super) const MESSAGES: SearchHit = hit(
    Page::Messages,
    "Messages",
    "messages texts text sms chat conversations phone android kde connect",
    false,
)
.names_page();
pub(super) const MESSAGES_TEXT: SearchHit = hit(
    Page::Messages,
    "Show message text",
    "hide message text privacy preview",
    false,
);
pub(super) const GET_MORE_ICONS: SearchHit = hit(
    Page::DesktopAppearance,
    "Get more icons",
    "download install icon packs themes papirus tela pling",
    false,
)
.at("icons-get-more");
pub(super) const WEATHER_LAYOUT: SearchHit = hit(
    Page::Weather,
    "Widget layout",
    "weather classic outlook art forecast range compare larger smaller previews saved design",
    false,
)
.at("weather-layout");
pub(super) const LOCAL_FOLDER: SearchHit = hit(
    Page::Folder, "Local folder", "folder widget choose recent files thumbnails directory", false,
);
pub(super) const MARKETS_WATCHLIST: SearchHit = hit(
    Page::Markets, "Watchlist", "stocks symbols ticker shares exchange currency pairs EUR/USD list", false,
).at("markets-watchlist");
pub(super) const DOCK_MAGNIFICATION: SearchHit = hit(
    Page::DesktopDock, "Dock magnification", "dock icons grow zoom hover magnify", false,
).at("dock-magnification").bar(PanelKind::Dock);
pub(super) const WIDGET_GLASS: SearchHit = hit(
    Page::WeatherEffects,
    "Widget glass",
    "edit widget glass smoked polished crystal frosted prism adaptive smoked glass frosted silk refraction shader blur liquid lens tint color shape corner radius saved finishes",
    false,
)
.open(SearchOpen::WidgetGlass);
pub(super) const EFFECT_POWER: SearchHit = hit(
    Page::WeatherEffects,
    crate::rain::BATTERY_LABEL,
    "pause glass on battery laptop power saving weather effects",
    false,
)
.at("effect-pause-on-battery");
pub(super) const GLASS_POWER: SearchHit = EFFECT_POWER.open(SearchOpen::WidgetGlass);
pub(super) const WEATHER_EFFECTS: SearchHit = hit(
    Page::WeatherEffects,
    "Weather effects",
    "weather effects wallpaper effects rain snow fog clouds cloud shadows living animated wallpaper",
    false,
)
.names_page();
pub(super) const DATA_TILES: SearchHit = hit(
    Page::Tiles,
    "Data tiles",
    "custom data json file web address url status build download progress goal gauge graph",
    false,
)
.names_page();
pub(super) const BACKGROUND_SERVICES: SearchHit = hit(
    Page::Devbox,
    "Background services",
    "system monitor watch service unit systemd container podman docker port restart start",
    false,
)
.at("devbox-watched");
pub(super) const PRICE_ALERTS: SearchHit = hit(
    Page::Markets,
    "Price alerts",
    "markets alert notify notification target price above below",
    false,
)
.at("markets-alerts");
pub(super) const NOTE_PAGES: SearchHit = hit(
    Page::Notes,
    "Pages",
    "notes pages tabs several notes headings sections",
    false,
)
.at("notes-pages");
pub(super) const WIDGET_BUILDER: SearchHit = hit(
    Page::Builder,
    "Widget builder",
    "make your own widget recipe custom design with ai assistant codex claude opencode clock weather calendar agenda cpu memory disk network gpu uptime power watts system readings native parts compose notes devices batteries",
    false,
)
.names_page();
pub(super) const EDGE_MENU: SearchHit = hit(
    Page::EdgeMenu,
    "Edge menu",
    // It was called Widget controls; that name still finds it.
    "edge menu widget controls open now flyout sidebar drawer side panel strip screen edge shortcuts apps folders actions widget peek customize hover click off disable left right position slide animation",
    false,
)
.names_page();

const SEARCH: &[SearchHit] = &[
    hit(
        Page::General,
        "Help",
        "help diagnostics support problem report status troubleshoot how things are running",
        false,
    )
    .names_page()
    .destination(AppSettingsPage::Help),
    CHANGES,
    hit(
        Page::Themes,
        "Mode",
        "dark light automatic night sunset theme",
        false,
    )
    .at("appearance-mode"),
    hit(Page::Themes, "Living themes", "widget lighting displays", false)
        .at("living-themes"),
    hit(Page::Themes, "Evening warmth", "night daytime warm widget backgrounds", false)
        .at("living-warmth"),
    hit(Page::Themes, "Pointer highlight", "mouse cursor light edges widgets hover", false)
        .at("living-pointer"),
    hit(
        Page::Themes,
        "Window tone",
        "window background darker lighter dark light tone brightness apps panels",
        false,
    )
    .at("appearance-window-tone"),
    hit(
        Page::Themes,
        "Themes",
        "styles and looks style ready-made colors colours deep purple rainy lake theme",
        false,
    ).names_page(),
    WIDGET_STYLE,
    VISUAL_EDITOR,
    hit(Page::Themes, "Create a look…", "look studio start design your own theme make custom looks resume", false)
        .at("theme-create-look"),
    hit(Page::Home, "Finish", "frosted clear smoked liquid glass material surface widgets", false).at("looks-finish"),
    hit(Page::Home, "See-through", "opacity widgets looks", false).at("looks-see-through"),
    hit(Page::Home, "Tint", "color amount widgets looks", false).at("looks-tint"),
    hit(Page::Home, "Halcyon", "starter theme look wallpaper halcyon wing feather violet midnight lilac glass crystal dark signature indigo github readme", false).at("appearance-look-halcyon-wing").open(SearchOpen::StarterLook("halcyon-wing")),
    hit(Page::Home, "Sunwake", "starter theme look wallpaper morning planning sunrise sailboat peach coral glass light calendar clock", false).at("appearance-look-sunwake").open(SearchOpen::StarterLook("sunwake")),
    hit(Page::Home, "Folio", "starter theme look wallpaper notes timer focus writing paper ivory sage olive light", false).at("appearance-look-folio").open(SearchOpen::StarterLook("folio")),
    hit(Page::Home, "B Side", "starter theme look wallpaper vinyl ruby red records music listening album playback turntable black dark", false).at("appearance-look-b-side").open(SearchOpen::StarterLook("b-side")),
    hit(Page::Home, "Treeline", "starter theme look wallpaper forest green mint mountain system devices battery status trees dark glass", false).at("appearance-look-treeline").open(SearchOpen::StarterLook("treeline")),
    hit(Page::Home, "Eclipse", "starter theme look wallpaper space planet orbit stars night horizon minimal clean clock dark blue", false).at("appearance-look-eclipse").open(SearchOpen::StarterLook("eclipse")),
    hit(Page::Home, "Blue Orbit", "starter theme look wallpaper cobalt crystal navy glass blue dark", false).at("appearance-look-blue-orbit").open(SearchOpen::StarterLook("blue-orbit")),
    hit(Page::Home, "Rose Silk", "starter theme look wallpaper pink soft light rose pastel frosted glass", false).at("appearance-look-rose-silk").open(SearchOpen::StarterLook("rose-silk")),
    hit(Page::Home, "Inkstone", "starter theme look wallpaper grey gray graphite charcoal silver moon monochrome black smoked dark", false).at("appearance-look-inkstone").open(SearchOpen::StarterLook("inkstone")),
    hit(Page::Home, "Lemon Coast", "starter theme look wallpaper coast summer white blue paper bright light sea lemon yellow", false).at("appearance-look-lemon-coast").open(SearchOpen::StarterLook("lemon-coast")),
    hit(Page::Home, "Racing Orange", "starter look wallpaper graphite", false).at("appearance-look-racing-orange").open(SearchOpen::StarterLook("racing-orange")),
    hit(Page::Home, "Tidal Jade", "starter look wallpaper jade frosted sea", false).at("appearance-look-tidal-jade").open(SearchOpen::StarterLook("tidal-jade")),
    hit(Page::Home, "Dune Paper", "starter look wallpaper light cream", false).at("appearance-look-dune-paper").open(SearchOpen::StarterLook("dune-paper")),
    hit(Page::Home, "Violet Hour", "starter look wallpaper plum lilac evening", false).at("appearance-look-violet-hour").open(SearchOpen::StarterLook("violet-hour")),
    hit(Page::Themes, "Color palettes", "ready made palettes", false),
    hit(Page::Themes, "Mica Slate", "windows 11 fluent blue graphite style", false)
        .open(SearchOpen::Styles).at("preset-theme-mica-slate"),
    hit(Page::Themes, "Tape Deck", "hifi stereo amber charcoal instruments style", false)
        .open(SearchOpen::Styles).at("preset-theme-tape-deck"),
    hit(Page::Themes, "Porcelain", "ceramic cobalt rounded light style", false)
        .open(SearchOpen::Styles).at("preset-theme-porcelain"),
    hit(Page::Themes, "Blueprint", "drafting cyan square ink blue style", false)
        .open(SearchOpen::Styles).at("preset-theme-blueprint"),
    hit(Page::Themes, "Ink", "deep ink, lit from one side style", false)
        .open(SearchOpen::Styles).at("preset-theme-ink"),
    hit(Page::Themes, "Mist", "pearl highlights on pale glass style", false)
        .open(SearchOpen::Styles).at("preset-theme-mist"),
    hit(Page::Themes, "Edge", "fine color around graphite style", false)
        .open(SearchOpen::Styles).at("preset-theme-edge"),
    hit(Page::Themes, "Orbit", "a watch dial and ring gauges style", false)
        .open(SearchOpen::Styles).at("preset-theme-orbit"),
    hit(Page::Themes, "Aurora", "two tones of luminous glass style", false)
        .open(SearchOpen::Styles).at("preset-theme-aurora"),
    hit(Page::Themes, "Signal", "led clock and segmented meters style", false)
        .open(SearchOpen::Styles).at("preset-theme-signal"),
    hit(Page::Themes, "Folio Print", "warm paper and printed ink style", false)
        .open(SearchOpen::Styles).at("preset-theme-folio"),
    hit(Page::Themes, "Soda", "candy colors and bold outlines style", false)
        .open(SearchOpen::Styles).at("preset-theme-soda"),
    hit(Page::Themes, "Air", "open type over the wallpaper style", false)
        .open(SearchOpen::Styles).at("preset-theme-air"),
    hit(Page::Themes, "Compare styles", "widget tint wallpaper themes preview", false)
        .at("compare-styles"),
    ACCENT_COLOR,
    KEEP_WALLPAPER_COLOR,
    hit(
        Page::Themes,
        "Use these colors in apps",
        "colors colours apps applications cosmic sync",
        false,
    )
    .at("colors-scope"),
    hit(
        Page::Themes,
        "Corners",
        "corners roundness rounded square pill radius windows widgets dock panel",
        false,
    )
    .at("appearance-corners"),
    hit(
        Page::Themes,
        "Density",
        "density compact standard spacious spacing apps",
        false,
    )
    .at("appearance-density"),
    WIDGET_READABILITY,
    hit(
        Page::General,
        "Animate settings",
        "settings animations motion transitions disclosure",
        false,
    )
    .at("settings-motion")
    .destination(AppSettingsPage::Interface),
    hit(
        Page::General,
        "Window style",
        "window style softer cosmic rounded corners tint this app look theme skin",
        false,
    )
    .at("settings-window-style")
    .destination(AppSettingsPage::Interface),
    hit(
        Page::General,
        "Show explanations",
        "show explanations help descriptions hints question mark tooltips text",
        false,
    )
    .at("settings-explanations")
    .destination(AppSettingsPage::Interface),
    hit(
        Page::Devbox,
        "Reorder",
        "system monitor devbox reorder readings drag move order",
        false,
    )
    .at("devbox-reorder-anchor"),
    WEATHER_LOCATION,
    WEATHER_LAYOUT,
    hit(
        Page::Weather,
        "Units",
        "weather units celsius fahrenheit temperature wind speed",
        false,
    ),
    hit(
        Page::Weather,
        "Dew point",
        "weather dew point dewpoint humidity moisture temperature daily overview",
        // The switch sits in the Weather page's folded "Dew point and how
        // often it updates" section; search opens it.
        true,
    )
    .at("weather-dew-point")
    .section("Dew point and how often it updates"),
    hit(
        Page::Weather,
        "Update every",
        "weather refresh update interval frequency how often",
        true,
    )
    .section("Dew point and how often it updates"),
    hit(
        Page::Devbox,
        "Processor (CPU)",
        "system monitor devbox cpu processor temperature readings history graph sparkline",
        false,
    )
    .at("devbox-cpu")
    .open(SearchOpen::Metric(crate::config::DevboxSection::Cpu)),
    hit(
        Page::Devbox,
        "Memory",
        "system monitor devbox ram memory usage cache swap readings bar",
        false,
    )
    .at("devbox-memory")
    .open(SearchOpen::Metric(crate::config::DevboxSection::Memory)),
    hit(
        Page::Devbox,
        "Disk",
        "system monitor devbox disk usage storage readings bar",
        false,
    )
    .at("devbox-disk")
    .open(SearchOpen::Metric(crate::config::DevboxSection::Disk)),
    hit(
        Page::Devbox,
        "Network",
        "system monitor devbox network activity speed readings history graph sparkline",
        false,
    )
    .at("devbox-network")
    .open(SearchOpen::Metric(crate::config::DevboxSection::Network)),
    hit(
        Page::Devbox,
        "Graphics (GPU)",
        "system monitor devbox gpu graphics readings history graph sparkline",
        false,
    )
    .at("devbox-gpu")
    .open(SearchOpen::Metric(crate::config::DevboxSection::Gpu)),
    hit(
        Page::Devbox,
        "Update every",
        "system monitor devbox refresh update interval how often",
        true,
    )
    .section("How often it updates"),
    // Before the widget corners: transparency is what someone searching it wants.
    SEE_THROUGH,
    hit(
        Page::Appearance,
        "Widget corners",
        "appearance widget card corners radius rounded square opacity border outline style finish",
        true,
    )
    .at("widget-corners"),
    hit(
        Page::Overview,
        "Arrange",
        "arrange on desktop widgets layout drag drop move resize size width height placement position grid snap guides arrange",
        false,
    )
    .at("arrange-widgets")
    .open(SearchOpen::Arrange),
    hit(
        Page::Overview,
        "Edit layout",
        // It was Arrange with keyboard; those words still find it.
        "arrange in this window with keyboard arrow keys list accessible layout here settings window add to stack widgets",
        false,
    )
    .at("canvas-start"),
    hit(
        Page::Calendar,
        "Add a calendar",
        "calendars today tomorrow meetings join highlights add link source file account",
        false,
    ),
    hit(
        Page::Calendar,
        "Update every",
        "calendar sync refresh update interval account how often",
        true,
    )
    .section("Sync and sign-in setup"),
    hit(
        Page::Clock,
        "Time and date",
        "clock time date hour format 12 24",
        false,
    ),
    hit(
        Page::Clock,
        "Face",
        "clock face typography size scale alignment center analog digital stacked split words minimal numbers numerals typeface weight italic surface design font depth landscape lighting light ridge hills follow look style",
        false,
    )
    .at("widget-design"),
    hit(
        Page::Glance,
        "Daily overview",
        "at a glance daily overview combined separate cards clock weather calendar",
        false,
    ),
    hit(
        Page::Glance,
        "Look",
        "at a glance daily overview font background surface layout spacing opacity design follow look style",
        false,
    )
    .at("widget-design"),
    hit(
        Page::Projects,
        "Project folders",
        "projects folders servers branches repositories worktrees",
        false,
    ),
    hit(
        Page::Music,
        "Player",
        "music audio media player artwork progress show music from automatic recent app",
        false,
    ),
    hit(
        Page::Music,
        "Animation",
        "music audio visualizer visualiser",
        false,
    )
    .at("music-spectrum"),
    hit(
        Page::Music,
        "Bars along the bottom",
        "music audio spectrum analyzer bars sound visualizer",
        false,
    )
    .at("music-spectrum"),
    hit(
        Page::Widgets,
        "Widgets",
        "widgets show hide turn on off add remove delete cards my widgets display monitor screen second external output",
        false,
    )
    .names_page()
    .at("desktop-widgets"),
    hit(
        Page::Notes,
        "Notes",
        "notes notebook text checklists checklist",
        false,
    )
    .names_page(),
    hit(
        Page::Focus,
        "Focus timer",
        "focus timer pomodoro breaks notifications",
        false,
    )
    .names_page(),
    DEVICES,
    hit(Page::Devices, "Hide device names", "battery bluetooth privacy", false)
        .at("devices-hide-names"),
    MESSAGES,
    MESSAGES_TEXT,
    hit(
        Page::Markets,
        "Markets",
        "stocks stock watchlist shares currency currencies exchange rates forex ECB price charts finance twelve data",
        false,
    )
    .names_page(),
    LOCAL_FOLDER,
    hit(Page::Folder, "Show hidden files", "dotfiles folder visibility", false),
    DATA_TILES,
    hit(Page::Mixer, "Audio mixer", "volume microphone sound speakers output mute applications", false).names_page(),
    hit(Page::Storage, "Storage", "disk free used drive mount large folders home scan", false).names_page(),
    hit(Page::Github, "GitHub", "code repository contributions pull request actions builds commits checks gh", false).names_page(),
    hit(Page::Network, "Network", "bandwidth signal speed wifi latency ping traffic upload download usage", false).names_page(),
    hit(Page::Clipboard, "Clipboard", "copy paste history text links images privacy pause clear", false).names_page(),
    hit(Page::Countdown, "Countdown", "date event days remaining trip timer milestone", false).names_page(),
    hit(Page::Habits, "Habits", "habit tracker daily routine checklist streaks completion", false).names_page(),
    DAILY_BRIEFING,
    QUICK_LAUNCH,
    SCRATCHPAD,
    hit(Page::Tiles, "Show last update", "data tiles last updated timestamp age", false)
        .at("tiles-show-updated"),
    hit(Page::Tiles, "Your tiles", "data tiles list remove", false).at("tiles-list"),
    hit(Page::Tiles, "Add a tile", "data tile json file field template gauge progress graph", false)
        .at("tiles-add"),
    hit(Page::Tiles, "Start from", "data tile template server status build download goal", false)
        .at("tiles-add"),
    hit(Page::Tiles, "Source", "data tile json file path choose web address url http https", false)
        .at("tiles-add"),
    hit(Page::Tiles, "Field", "data tile json key path value", false).at("tiles-add"),
    hit(Page::Tiles, "Name", "data tile label title", false).at("tiles-add"),
    hit(Page::Tiles, "Show as", "data tile text progress bar gauge dial graph", false)
        .at("tiles-add"),
    hit(Page::Tiles, "Smallest value", "data tile gauge minimum range", false).at("tiles-add"),
    hit(Page::Tiles, "Largest value", "data tile progress gauge maximum range", false)
        .at("tiles-add"),
    hit(Page::Tiles, "Unit", "data tile unit percent suffix", false).at("tiles-add"),
    hit(Page::Tiles, "Read every", "data tile refresh interval how often", false)
        .at("tiles-add"),
    hit(Page::WeatherEffects, "Rain on widget glass", "raindrops wallpaper widgets only", false),
    finish_hit(Page::Calendar),
    finish_hit(Page::Clock),
    finish_hit(Page::Devbox),
    finish_hit(Page::Devices),
    finish_hit(Page::Focus),
    finish_hit(Page::Folder),
    finish_hit(Page::Glance),
    finish_hit(Page::Markets),
    finish_hit(Page::Messages),
    finish_hit(Page::Music),
    finish_hit(Page::Notes),
    finish_hit(Page::Projects),
    finish_hit(Page::Tiles),
    finish_hit(Page::Mixer),
    finish_hit(Page::Storage),
    finish_hit(Page::Github),
    finish_hit(Page::Network),
    finish_hit(Page::Clipboard),
    finish_hit(Page::Countdown),
    finish_hit(Page::Habits),
    finish_hit(Page::Briefing),
    finish_hit(Page::QuickLaunch),
    finish_hit(Page::Scratchpad),
    finish_hit(Page::Weather),
    hit(Page::Markets, "Data source", "public yahoo ECB exchange rates free no key provider", false),
    hit(Page::Markets, "Show on widget", "markets display options", false).at("markets-display"),
    hit(Page::Markets, "Daily change", "markets percentage previous quote", false).at("markets-change"),
    hit(Page::Markets, "Price chart", "markets graph price history", false).at("markets-chart"),
    hit(Page::Markets, "Chart range", "markets week month 3 months history period timeframe", false)
        .at("markets-range"),
    PRICE_ALERTS,
    hit(Page::Markets, "Publication date", "markets quote time timestamp", false).at("markets-date"),
    hit(Page::Markets, "Source and chart details", "markets provider chart dates low high prices", false).at("markets-details"),
    MARKETS_WATCHLIST,
    hit(Page::Markets, "Twelve Data", "provider api key connection", false),
    DOCK_SEE_THROUGH,
    PANEL_SEE_THROUGH,
    hit(
        Page::DesktopAppearance,
        "Text size",
        "font text size bigger smaller larger zoom scaling scale display read",
        false,
    ),
    hit(
        Page::General,
        "Set up again",
        "setup setting up wizard onboarding first run start over welcome tour again",
        false,
    ),
    hit(
        Page::DesktopAutomation,
        "Where you are",
        "city location timezone sunrise sunset sun times",
        false,
    ),
    hit(
        Page::DesktopAppearance,
        "Colors & typography",
        // No singular "font": typed, it matches this page's own name, so it
        // opens the page before rows that say Font.
        "desktop colors colours fonts and icons typeface typography interface fixed width icons icon theme",
        false,
    )
    .names_page()
    .at("appearance-fonts"),
    hit(
        Page::DesktopWindows,
        "Window corners",
        "window corners roundness rounded outline shadows",
        true,
    )
    .at("window-corners")
    .open(SearchOpen::Effects)
    .section(WINDOW_DETAILS),
    WINDOW_BLUR,
    hit(
        Page::Projects,
        "Update every",
        "projects refresh update interval frequency how often",
        true,
    )
    .section("How often it updates"),
    hit(
        Page::DesktopDock,
        "Spacing",
        "dock padding spacing gap between items inner edge",
        true,
    )
    .at("dock-advanced")
    .bar(crate::desktop::panels::PanelKind::Dock)
    .section(BAR_ADVANCED),
    hit(
        Page::DesktopPanel,
        "Spacing",
        "panel padding spacing gap between items inner edge",
        true,
    )
    .at("dock-advanced")
    .bar(crate::desktop::panels::PanelKind::Panel)
    .section(BAR_ADVANCED),
    DOCK_HIDE_TIMING,
    DOCK_MAGNIFICATION,
    hit(
        Page::DesktopPanel,
        "Hide timing",
        "panel timing hide delay slide speed duration reveal autohide",
        true,
    )
    .at("dock-timing")
    .bar(crate::desktop::panels::PanelKind::Panel)
    .section(BAR_ADVANCED),
    hit(
        Page::DesktopDock,
        "Dock corners",
        "dock corners radius rounded square pill",
        true,
    )
    .at("dock-corners")
    .bar(crate::desktop::panels::PanelKind::Dock)
    .section(BAR_ADVANCED),
    hit(
        Page::DesktopPanel,
        "Panel corners",
        "panel corners radius rounded square pill",
        true,
    )
    .at("dock-corners")
    .bar(crate::desktop::panels::PanelKind::Panel)
    .section(BAR_ADVANCED),
    WEATHER_EFFECTS,
    WIDGET_GLASS,
    EFFECT_POWER,
    HOME,
    hit(
        Page::WeatherEffects,
        "Moving effect",
        "wallpaper effects rain snow fog cloud shadows living droplets flakes opacity mist wind refraction animation rain on widget glass water droplets shader liquid lens clear refractive rim",
        false,
    )
    .at("rain-controls"),
    hit(
        Page::DesktopWallpaper,
        "Wallpaper",
        "wallpaper background pictures slideshow gradient widget color colors palette accent sync automatic follow desktop pop os",
        false,
    )
    .names_page(),
    hit(
        Page::DesktopIcons,
        "Desktop icons",
        "icons on the desktop files folders trash home mounted drives size spacing",
        false,
    )
    .names_page(),
    hit(
        Page::DesktopDock,
        "Dock",
        "dock applets position size autohide blend gradient shape compact full width floating",
        false,
    )
    .names_page(),
    hit(
        Page::DesktopPanel,
        "Panel",
        "top bar panel islands island order reset arrange applets position size autohide shape compact full width",
        false,
    )
    .names_page(),
    hit(
        Page::DesktopDock,
        "Background",
        "dock background match style follow look dark light color",
        false,
    )
    .at("dock-background")
    .bar(crate::desktop::panels::PanelKind::Dock),
    hit(
        Page::DesktopPanel,
        "Background",
        "panel background match style follow look dark light color",
        false,
    )
    .at("dock-background")
    .bar(crate::desktop::panels::PanelKind::Panel),
    hit(
        Page::DesktopDock,
        "Visibility",
        "dock autohide auto-hide hide if covered when overlap behind windows always visible",
        false,
    )
    .at("dock-visibility")
    .bar(crate::desktop::panels::PanelKind::Dock),
    hit(
        Page::DesktopPanel,
        "Visibility",
        "panel autohide auto-hide hide if covered when overlap behind windows always visible",
        false,
    )
    .at("dock-visibility")
    .bar(crate::desktop::panels::PanelKind::Panel),
    ACTIVITY_ISLAND,
    ISLANDS_PANEL,
    hit(
        Page::DesktopWindows,
        "Tile windows automatically",
        "windows tiling tile arranging gaps focus controls snapping",
        false,
    ),
    hit(
        Page::DesktopWorkspaces,
        "Workspaces",
        "workspaces horizontal vertical navigation wrap",
        false,
    ),
    WORKSPACE_IDENTITIES,
    hit(
        Page::DesktopWindowRules,
        "Apps that don’t tile",
        "floating apps exceptions window rules tiling",
        false,
    )
    .names_page(),
    hit(
        Page::DesktopShortcuts,
        "Keyboard shortcuts",
        "shortcuts keyboard keys commands bindings hotkeys",
        false,
    )
    .names_page(),
    hit(
        Page::DesktopMotion,
        "Reduce motion",
        "accessibility motion animations supported apps gtk reduced",
        false,
    ),
    LOOKS,
    WIDGET_BUILDER,
    TIME_OF_DAY,
    STARTUP,
    EDGE_MENU,
    PRIVACY,
    hit(
        Page::General,
        "Updates",
        "updates installation guide version islands addon add-on diagnostics check package manager system updater source unknown",
        false,
    )
    .names_page()
    .destination(AppSettingsPage::Updates),
    hit(
        Page::General,
        "What’s new",
        "release notes new features changes changelog version whats",
        false,
    )
    .names_page()
    .destination(AppSettingsPage::WhatsNew),
    hit(
        Page::Changes,
        "Desktop from before Halcyon",
        "recovery restore reset previous desktop wallpaper hide widgets earlier setups before halcyon",
        false,
    )
    .at("changes-earlier"),
];

/// Row titles and section headings the pages draw that no result above
/// names. `search_finds_every_title_the_pages_draw` fails when a page draws
/// a title that neither this table nor the results above hold.
const ROWS: &[SearchHit] = &[
    hit(Page::ActivityIsland, "Activity presets", "Essential Balanced Everything sources", false).at("island-profiles"),
    hit(Page::ActivityIsland, "Try Activity Island", "try the island playground demo preview music meeting notification file transfer", false).at("island-playground"),
    hit(Page::ActivityIsland, "Battery", "", false).at("island-row-battery"),
    hit(Page::ActivityIsland, "Bluetooth devices", "", false).at("island-row-bluetooth"),
    hit(Page::ActivityIsland, "Brief automatic reveals", "", false).at("island-row-reveals"),
    hit(Page::ActivityIsland, "Camera in use", "", false).at("island-row-camera"),
    hit(Page::ActivityIsland, "Device connected", "", false).at("island-row-device_banners"),
    hit(Page::ActivityIsland, "File shelf", "", false).at("island-row-shelf"),
    hit(Page::ActivityIsland, "Screenshot actions", "annotate copy markup images", false).at("island-row-screenshots"),
    hit(Page::ActivityIsland, "Island style", "", false).at("island-row-style"),
    hit(Page::ActivityIsland, "Low battery", "", false).at("island-row-low_battery"),
    hit(Page::ActivityIsland, "Meeting reminder", "", false).at("island-row-reminder"),
    hit(Page::ActivityIsland, "Microphone in use", "", false).at("island-row-microphone"),
    hit(Page::ActivityIsland, "Network", "", false).at("island-row-network"),
    hit(Page::ActivityIsland, "Notifications", "", false).at("island-row-notifications"),
    hit(
        Page::ActivityIsland,
        "Open on hover",
        "island pointer pointing click",
        false,
    )
    .at("island-row-open_on_hover"),
    hit(Page::ActivityIsland, "Playing media", "", false).at("island-row-media"),
    hit(
        Page::ActivityIsland,
        "Phone messages",
        "kde connect sms unread conversations",
        false,
    )
    .at("island-row-messages"),
    hit(Page::ActivityIsland, "Show message text", "", false).at("island-row-notification_text"),
    hit(Page::ActivityIsland, "Software updates", "", false).at("island-row-updates"),
    hit(Page::ActivityIsland, "Sound output", "", false).at("island-row-sound"),
    hit(Page::ActivityIsland, "System activities", "", false).at("island-row-system"),
    hit(Page::ActivityIsland, "Upcoming meetings", "", false).at("island-row-calendar"),
    hit(
        Page::ActivityIsland,
        "Use the island instead of popups",
        "",
        false,
    )
    .at("island-row-replace_popups"),
    hit(
        Page::ActivityIsland,
        "Using the island",
        "gestures click right-click middle-click swipe touchpad esc play pause",
        false,
    )
    .at("activity-gestures"),
    hit(Page::Appearance, "Clear glass", "", false),
    hit(Page::Appearance, "Frosted", "", false),
    hit(Page::Appearance, "Liquid", "", false),
    hit(Page::Appearance, "Other surfaces", "", false),
    hit(Page::Appearance, "Smoked glass", "", false),
    hit(Page::Appearance, "Widget corners, opacity and outline", "", false),
    hit(Page::Builder, "Add a part", "", false),
    hit(Page::Builder, "Clock face", "", false),
    hit(Page::Builder, "Date", "", false),
    hit(Page::Builder, "Go back to the built-in clock", "", false),
    hit(Page::Builder, "Make a copy", "", false),
    hit(Page::Builder, "More", "", false),
    hit(Page::Builder, "Name", "basics rename widget", false).at("recipe-name"),
    hit(Page::Builder, "Parts, top to bottom", "", false),
    hit(Page::Builder, "Save without using it", "", false),
    hit(Page::Builder, "Size", "", false),
    hit(Page::Builder, "Type", "", false),
    hit(Page::Calendar, "All-day events", "", false),
    hit(Page::Calendar, "Calendar colors", "", false),
    hit(Page::Calendar, "Hide event details", "", false),
    hit(Page::Calendar, "Hide finished events", "", false),
    hit(Page::Calendar, "Highlight meetings", "", false),
    hit(Page::Calendar, "Days shown", "today tomorrow week next 7 days range", false),
    hit(Page::Calendar, "Show event location", "place", false),
    hit(Page::Calendar, "Sync and sign-in setup", "", false),
    hit(Page::Calendar, "Tomorrow", "", false),
    hit(Page::Clock, "24-hour time", "clock format 12-hour", false).at("clock-time-format"),
    hit(Page::Clock, "Pass clicks through clock faces", "click-through right click edit menu pointer mouse glance", false)
        .at("clock-click-through"),
    hit(Page::Clock, "Alignment", "", false),
    hit(Page::Clock, "Font", "typeface clock font", false),
    SCENE_COVERS_CLOCK,
    hit(Page::Clock, "Match the desktop style", "", false),
    hit(Page::Clock, "Show the date", "", false),
    hit(Page::Clock, "Text", "", false),
    hit(Page::Clock, "Text size", "", false),
    hit(Page::DesktopAppearance, "Fixed-width font", "", false),
    hit(
        Page::DesktopAppearance,
        "Icons",
        "icon theme icon pack themes",
        false,
    )
    .at("appearance-icons"),
    GET_MORE_ICONS,
    hit(
        Page::DesktopAppearance,
        "App icon shape",
        "icons circle squircle rounded square shape",
        false,
    )
    .at("icon-shape"),
    hit(
        Page::DesktopAppearance,
        "Folders use the accent color",
        "folder icons accent colour tint",
        false,
    )
    .at("icon-folders"),
    hit(Page::DesktopAppearance, "Interface font", "", false),
    hit(Page::DesktopAppearance, "Match style", "", false),
    WIDGET_FONT,
    hit(Page::DesktopAutomation, "Set times and screens", "", false),
    hit(Page::DesktopAutomation, "At sunrise or sunset", "solar dawn dusk", false).at("automation-add-solar"),
    hit(Page::DesktopAutomation, "At a set time", "schedule day hour fixed time", false).at("automation-add-time"),
    hit(Page::DesktopAutomation, "When a display connects", "screen monitor plug in display rule", false).at("automation-add-display"),
    DAY_AND_NIGHT_STYLES,
    hit(Page::DesktopAutomation, "What changes", "", false),
    hit(Page::DesktopAutomation, "Where you are", "", false),
    hit(Page::Bars, "Applets", "dock panel items add remove order", false),
    hit(Page::Bars, "Islands", "dock panel split separate groups", false),
    hit(Page::Bars, "Screen edge", "", false),
    hit(Page::Bars, "See-through", "", false),
    hit(Page::Bars, "Size", "", false),
    hit(Page::Bars, "Visibility", "", false),
    hit(Page::DesktopDock, "Between items", "", true)
        .at("dock-advanced")
        .bar(PanelKind::Dock)
        .section(BAR_ADVANCED),
    wallpaper_blend(PanelKind::Dock),
    hit(Page::DesktopDock, BAR_ADVANCED, "", true)
        .at("dock-advanced")
        .bar(PanelKind::Dock)
        .section(BAR_ADVANCED),
    hit(Page::DesktopDock, "Floating", "", false).bar(PanelKind::Dock),
    hit(Page::DesktopDock, "Hide after", "", true)
        .at("dock-timing")
        .bar(PanelKind::Dock)
        .section(BAR_ADVANCED),
    hit(Page::DesktopDock, "Inner padding", "", true)
        .at("dock-advanced")
        .bar(PanelKind::Dock)
        .section(BAR_ADVANCED),
    hit(Page::DesktopDock, "Keep style when maximized", "", true)
        .at("dock-advanced")
        .bar(PanelKind::Dock)
        .section(BAR_ADVANCED),
    hit(Page::DesktopDock, "Position", "", false).bar(PanelKind::Dock),
    hit(Page::DesktopDock, "Reveal edge", "", true)
        .at("dock-timing")
        .bar(PanelKind::Dock)
        .section(BAR_ADVANCED),
    hit(Page::DesktopDock, "Screen edge", "", false).bar(PanelKind::Dock),
    hit(Page::DesktopDock, "See-through", "", false).bar(PanelKind::Dock),
    bar_shape(PanelKind::Dock),
    hit(Page::DesktopDock, "Show after", "", true)
        .at("dock-timing")
        .bar(PanelKind::Dock)
        .section(BAR_ADVANCED),
    hit(Page::DesktopDock, "Size", "", false).bar(PanelKind::Dock),
    hit(Page::DesktopDock, "Slide duration", "", true)
        .at("dock-timing")
        .bar(PanelKind::Dock)
        .section(BAR_ADVANCED),
    hit(Page::DesktopDock, "Style", "", false).bar(PanelKind::Dock),
    hit(Page::DesktopPanel, "Between items", "", true)
        .at("dock-advanced")
        .bar(PanelKind::Panel)
        .section(BAR_ADVANCED),
    wallpaper_blend(PanelKind::Panel),
    hit(Page::DesktopPanel, BAR_ADVANCED, "", true)
        .at("dock-advanced")
        .bar(PanelKind::Panel)
        .section(BAR_ADVANCED),
    hit(Page::DesktopPanel, "Floating", "", false).bar(PanelKind::Panel),
    hit(Page::DesktopPanel, "Hide after", "", true)
        .at("dock-timing")
        .bar(PanelKind::Panel)
        .section(BAR_ADVANCED),
    hit(Page::DesktopPanel, "Inner padding", "", true)
        .at("dock-advanced")
        .bar(PanelKind::Panel)
        .section(BAR_ADVANCED),
    hit(Page::DesktopPanel, "Keep style when maximized", "", true)
        .at("dock-advanced")
        .bar(PanelKind::Panel)
        .section(BAR_ADVANCED),
    hit(Page::DesktopPanel, "Position", "", false).bar(PanelKind::Panel),
    hit(Page::DesktopPanel, "Reveal edge", "", true)
        .at("dock-timing")
        .bar(PanelKind::Panel)
        .section(BAR_ADVANCED),
    hit(Page::DesktopPanel, "Screen edge", "", false).bar(PanelKind::Panel),
    hit(Page::DesktopPanel, "See-through", "", false).bar(PanelKind::Panel),
    bar_shape(PanelKind::Panel),
    hit(Page::DesktopPanel, "Show after", "", true)
        .at("dock-timing")
        .bar(PanelKind::Panel)
        .section(BAR_ADVANCED),
    hit(Page::DesktopPanel, "Size", "", false).bar(PanelKind::Panel),
    hit(Page::DesktopPanel, "Slide duration", "", true)
        .at("dock-timing")
        .bar(PanelKind::Panel)
        .section(BAR_ADVANCED),
    hit(Page::DesktopPanel, "Style", "", false).bar(PanelKind::Panel),
    hit(Page::DesktopIcons, "Show on the desktop", "", false),
    hit(Page::DesktopIcons, "Size", "", false),
    hit(Page::DesktopMotion, "Easier-to-read widgets", "", false),
    hit(Page::DesktopMotion, "Keyboard", "", false),
    hit(
        Page::DesktopMotion,
        "Keys in this window",
        "keyboard settings",
        false,
    ),
    hit(Page::DesktopMotion, "Motion", "", false),
    hit(Page::DesktopMotion, "Reading", "", false),
    hit(Page::DesktopMotion, "Show explanations", "", false),
    MATCH_WEATHER,
    hit(Page::DesktopWallpaper, "Picture size", "", false),
    hit(Page::DesktopWallpaper, "Same on all displays", "", false),
    hit(Page::DesktopWindows, "Active window outline", "", false),
    hit(Page::DesktopWindows, "Arranging windows", "", false),
    hit(Page::DesktopWindows, "Choosing a window", "", false),
    hit(Page::DesktopWindows, "Corners, outline color and shadows", "", false),
    hit(Page::DesktopWindows, "Direction", "", false),
    hit(Page::DesktopWindows, "Effects", "", false),
    hit(Page::DesktopWindows, "Maximize button", "", false),
    hit(Page::DesktopWindows, "Minimize button", "", false),
    hit(Page::DesktopWindows, "Move the pointer to the window you switch to", "", false),
    hit(Page::DesktopWindows, "Outline the active window", "", false),
    hit(Page::DesktopWindows, "Outline width", "", false),
    hit(Page::DesktopWindows, "Overview", "", false),
    hit(Page::DesktopWindows, "Round floating window corners", "", false),
    hit(Page::DesktopWindows, "Round tiled window corners", "", false),
    hit(Page::DesktopWindows, "Select a window by pointing at it", "", false),
    hit(Page::DesktopWindows, "Shadows on tiled windows", "", false),
    hit(Page::DesktopWindows, "Snap to screen edges", "", false),
    hit(Page::DesktopWindows, "Switch workspaces", "", false),
    hit(Page::DesktopWindows, "Title bar and outline", "", false),
    hit(Page::DesktopWindows, "When you start typing", "", false),
    hit(Page::DesktopWindows, "Wrap around", "", false),
    hit(Page::DesktopWindowRules, "Your apps", "", false),
    BACKGROUND_SERVICES,
    hit(Page::Devbox, "Power", "battery charging watts wattage discharge remaining amd soc", false)
        .open(SearchOpen::Metric(crate::config::DevboxSection::Power)),
    hit(Page::Devbox, "How often it updates", "", false),
    hit(
        Page::Devbox,
        "Uptime",
        "time since start computer started running",
        false,
    ),
    hit(Page::Focus, "Break", "", false),
    hit(Page::Focus, "Focus", "", false),
    hit(Page::Focus, "How long", "", false),
    hit(Page::Focus, "Long break", "", false),
    hit(Page::Focus, "Long break after", "", false),
    hit(Page::Focus, "Send a notification", "", false),
    hit(Page::Focus, "Start the break automatically", "", false),
    hit(Page::Focus, "When time is up", "", false),
    hit(Page::General, "How things are running", "", false).destination(AppSettingsPage::Help),
    hit(Page::General, "Report a problem", "", false).destination(AppSettingsPage::Help),
    hit(Page::General, "Running in the background", "", false).destination(AppSettingsPage::Help),
    hit(Page::General, "This window", "", false).destination(AppSettingsPage::Interface),
    hit(Page::General, "Background service", "start stop widgets schedules running", false).destination(AppSettingsPage::Operation),
    hit(
        Page::General,
        "Stop using Halcyon",
        "uninstall remove removal stop quit leave delete get rid go back stock cosmic",
        false,
    )
    .at("stop-using")
    .destination(AppSettingsPage::Operation),
    hit(Page::General, "Start when you sign in", "", false).destination(AppSettingsPage::Operation),
    SCREEN_SHARING,
    hit(Page::General, "Privacy policy", "", false).destination(AppSettingsPage::Privacy),
    hit(Page::General, "Connected services", "widget contents and accounts calendar notes projects markets stocks weather privacy local data stays on computer outside usage reports", false).destination(AppSettingsPage::Privacy),
    hit(Page::General, "Custom widget designs", "get ready for your own designs review update builder", false).destination(AppSettingsPage::Updates),
    hit(Page::General, "Floating panel groups", "islands panel troubleshooting updates", false).destination(AppSettingsPage::Updates).at("panel-host"),
    hit(Page::General, "Version", "this version more about", false).destination(AppSettingsPage::Updates),
    hit(Page::Glance, "Background", "", false),
    hit(Page::Glance, "Clock font", "", false),
    hit(Page::Glance, "Font", "", false),
    hit(Page::Glance, "Include in this card", "", false),
    hit(Page::Glance, "Same as text", "", false),
    hit(Page::Glance, "Same as widgets", "", false),
    hit(Page::Glance, "Spacing", "", false),
    hit(Page::Glance, "Text", "", false),
    hit(Page::Glance, "Tomorrow’s events", "", false),
    hit(Page::Music, "Album art", "", false),
    hit(Page::Music, "Album lighting", "album-lit glass artwork tint glow", false).at("music-album-light"),
    hit(Page::Music, "Light the card with the album cover", "reflection", false).at("music-album-light"),
    hit(Page::Music, "Player style", "around the cover circular player card radial bars orbit dots pulse rings visualizer visualiser", false).at("music-visualizers"),
    hit(Page::Music, "Card", "", false),
    hit(Page::Messages, "Show in activity island", "panel phone sms", false),
    hit(Page::Messages, "Your phone", "kde connect pair", false),
    hit(Page::Messages, "KDE Connect", "pair phone install", false),
    hit(Page::Messages, "Names", "contacts", false),
    hit(Page::Music, "Progress bar", "", false),
    hit(Page::Notes, "Card size", "", false),
    NOTE_PAGES,
    hit(Page::Notes, "Your note", "", false),
    hit(Page::Overview, "Set up your desktop", "open guided setup first run onboarding wizard", false).at("guided-setup"),
    hit(Page::Overview, "On desktop", "widgets enabled active placed selected", false)
        .at("library-selected").open(SearchOpen::Library { on_desktop: true }),
    hit(Page::Overview, "All widgets", "more widgets show list find library gallery", false)
        .at("library-all").open(SearchOpen::Library { on_desktop: false }),
    hit(Page::Overview, "Show widgets", "find my widget locate missing hidden lost stopped", false).at("widgets-show-all"),
    hit(Page::PendingChanges, "Unfinished changes", "", false).names_page(),
    RESUME_WORK,
    hit(Page::Projects, "Per-project apps", "project launcher by repository override default app checkout worktree folder command", false).at("project-apps"),
    hit(Page::Projects, "Open with", "project checkout launcher editor VS Code VSCodium Zed Cursor Sublime COSMIC Text Editor Neovim Lazygit terminal custom command file manager", false).at("project-open-with"),
    hit(Page::Projects, "Add a folder", "", false),
    hit(Page::Projects, "How often it updates", "", false),
    hit(Page::Themes, "Dock layout", "dock size position behavior", false).at("style-dock-layout"),
    hit(Page::Themes, "Panel layout", "panel position spacing applets", false).at("style-panel-layout"),
    hit(Page::Themes, "Color", "", false),
    hit(Page::Themes, "Surfaces", "", false),
    hit(Page::Themes, "Apps", "", false),
    hit(Page::Weather, "Dew point and how often it updates", "", false),
    hit(Page::Widgets, "How widgets behave", "", false).at("widgets-behave"),
    hit(
        Page::Widgets,
        "Widget details",
        "widgets look glass transparency font day night styles",
        false,
    )
    .at("widgets-look"),
    hit(
        Page::Clock,
        "Same as widgets",
        "clock font widget font",
        false,
    )
    .at("clock-widget-font"),
    hit(Page::AppearanceMenu, "Widget theme", "choose themes appearance styles", false)
        .at("visual-widget-theme").open(SearchOpen::WidgetThemes),
    hit(Page::ActivityIsland, "Timer", "pin edge menu", false).at("island-pin-timer"),
    hit(Page::ActivityIsland, "Do not disturb", "pin edge menu quiet", false).at("island-pin-quiet"),
    hit(Page::WeatherEffects, "Weather effect", "pin edge menu", false).at("effects-pin-edge"),
    hit(Page::General, "Keyboard shortcut", "share sharing screen toggle", false)
        .destination(AppSettingsPage::Privacy).at("sharing-options"),
    hit(Page::Briefing, "Calendar agenda", "events", false).at("widget-display-options"),
    hit(Page::Clipboard, "Remember new copies", "pause history capture", false).at("widget-display-options"),
    hit(Page::Clipboard, "Show previews", "privacy", false).at("widget-display-options"),
    hit(Page::Countdown, "Count down to", "event title date", false).at("personal-form"),
    hit(Page::Countdown, "Progress bar", "", false).at("widget-display-options"),
    hit(Page::Github, "Activity graph", "commits", false).at("widget-display-options"),
    hit(Page::Github, "Repository activity", "", false).at("personal-form"),
    hit(Page::Github, "Use GitHub CLI", "gh", false).at("personal-form"),
    hit(Page::Habits, "Daily list", "", false).at("personal-form"),
    hit(Page::Habits, "Streaks", "", false).at("widget-display-options"),
    hit(Page::Mixer, "Microphone", "mute input", false).at("widget-display-options"),
    hit(Page::Network, "Traffic totals", "", false).at("widget-display-options"),
    hit(Page::QuickLaunch, "Labels", "shortcut names", false).at("widget-display-options"),
    hit(Page::QuickLaunch, "Shortcuts", "apps folders targets", false).at("personal-form"),
    hit(Page::Scratchpad, "Show previews", "privacy", false).at("widget-display-options"),
    hit(Page::Storage, "Used space", "disk", false).at("widget-display-options"),
    hit(Page::EdgeMenu, "Toggle edge menu", "global keyboard shortcut", false).at("edge-menu-strip"),
    hit(Page::EdgeMenu, "Appearance", "", false).at("edge-menu-appearance"),
    hit(Page::EdgeMenu, "Style", "icons only grid list", false).at("edge-menu-appearance"),
    hit(Page::EdgeMenu, "List", "menu style", false).at("edge-menu-appearance"),
    hit(Page::EdgeMenu, "Icons", "menu style icons only", false).at("edge-menu-appearance"),
    hit(Page::EdgeMenu, "Grid", "menu style columns", false).at("edge-menu-appearance"),
    hit(Page::EdgeMenu, "Icon size", "", false).at("edge-menu-appearance"),
    hit(Page::EdgeMenu, "Section titles", "headings", false).at("edge-menu-appearance"),
    hit(Page::EdgeMenu, "Background opacity", "transparent", false).at("edge-menu-appearance"),
    hit(Page::EdgeMenu, "Corner roundness", "radius", false).at("edge-menu-appearance"),
    hit(Page::EdgeMenu, "Handle", "strip", false).at("edge-menu-strip"),
    hit(Page::EdgeMenu, "Side", "", false).at("edge-menu-strip"),
    hit(Page::EdgeMenu, "Position", "", false).at("edge-menu-strip"),
    hit(Page::EdgeMenu, "Length", "", false).at("edge-menu-strip"),
    hit(Page::EdgeMenu, "Visible handle", "strip show", false).at("edge-menu-strip"),
    hit(Page::EdgeMenu, "Behavior", "", false).at("edge-menu-behavior"),
    hit(Page::EdgeMenu, "Opens", "", false).at("edge-menu-behavior"),
    hit(Page::EdgeMenu, "Hover delay", "", false).at("edge-menu-behavior"),
    hit(Page::EdgeMenu, "Close after use", "", false).at("edge-menu-behavior"),
    hit(Page::EdgeMenu, "Animation", "slide", false).at("edge-menu-behavior"),
    hit(Page::EdgeMenu, "Animation speed", "", false).at("edge-menu-behavior"),
    hit(Page::EdgeMenu, "Displays", "monitors outputs", false).at("edge-menu-behavior"),
    hit(Page::EdgeMenu, "Menu items", "", false).at("edge-menu-items"),
];

/// Shared vocabulary for Settings search and the widget library.
pub(super) fn all_search_hits() -> &'static [SearchHit] {
    index()
}
/// Put the real text field in view on a new or already open Weather page.
pub(super) fn focus_city() -> Task<Message> {
    Task::batch([
        reveal("weather-city"),
        cosmic::widget::text_input::focus(cosmic::widget::Id::new("weather-city")),
    ])
}

/// The Weather page's city search, as its search result opens it: the
/// field shown, scrolled to and focused.
pub(super) fn city_hit() -> SearchHit {
    *SEARCH
        .iter()
        .find(|hit| hit.open == SearchOpen::City)
        .expect("a search result opens the city search")
}
/// A result that opens one page, tab and fold, for tests that walk every
/// screen.
#[cfg(test)]
pub(super) fn probe(
    page: Page,
    destination: AppSettingsPage,
    bar: Option<crate::desktop::panels::PanelKind>,
    advanced: bool,
) -> SearchHit {
    let mut probe = hit(page, "", "", advanced).destination(destination);
    probe.bar = bar;
    probe
}
/// Row titles that are not settings, and why search leaves them out.
#[cfg(test)]
pub(super) const NOT_INDEXED: &[(&str, &str)] = &[
    (
        "Dock options",
        "opens the Dock page, which search finds by name",
    ),
    (
        "Panel options",
        "opens the Panel page, which search finds by name",
    ),
    (
        "Add to stack",
        "a shortcut shown only for an eligible widget. Search finds Edit layout for stack actions",
    ),
    (
        "Edit stack",
        "only shown for a widget that already belongs to a stack. Search finds Edit layout",
    ),
    (
        "Accent color",
        "the type page shortcut opens the indexed accent palette on Themes",
    ),
    (
        "Choose widget style",
        "cross-page shortcut to the indexed Widget style picker",
    ),
    (
        "Dock › See-through",
        "Materials links to DOCK_SEE_THROUGH, indexed at the slider",
    ),
    (
        "Panel › See-through",
        "Materials links to PANEL_SEE_THROUGH, indexed at the slider",
    ),
    (
        "Windows › Frosted surfaces and blur",
        "Materials links to WINDOW_BLUR, indexed in Windows",
    ),
    ("Bars and menus", "desktop directory heading"),
    (
        "Workspace",
        "directory heading for windows, desktop icons and accessibility",
    ),
    (
        "Style",
        "directory heading for styles, glass, fonts and icons",
    ),
    (
        "Background",
        "directory heading for Wallpaper and Weather effects",
    ),
    (
        "Desktop",
        "a heading on Wallpaper over Icons on the desktop, which has its own result",
    ),
    (
        "Clock type",
        "a part of the day’s own value; search opens the Clock setting",
    ),
    (
        "Clock weight",
        "a part of the day’s own value; search opens the Clock setting",
    ),
    (
        "Clock italic",
        "a part of the day’s own value; search opens the Clock setting",
    ),
    (
        "Clock background",
        "a part of the day’s own value; search opens the Clock setting",
    ),
    (
        "Widget look",
        "a part of the day’s own value; search opens Materials",
    ),
    (
        "Style default",
        "a choice in the glass picker; “glass” finds it",
    ),
    (
        "Layout",
        "a section of the widget builder; “layout” opens Arrange widgets",
    ),
    (
        "Size and place",
        "on every widget’s Position tab; the widget’s name finds it",
    ),
    (
        "Move or resize",
        "on every widget page; the widget’s name finds it",
    ),
    (
        "Widget font",
        "also the Widgets page's link to the row on Colors & typography, which search opens",
    ),
    (
        "Day and night styles",
        "the Widgets page's link to Time of day, which search finds",
    ),
    (
        "Widget glass",
        "the Widgets page's link to the glass editor, which search opens",
    ),
    (
        "Text on busy wallpapers",
        "Daily overview links to Easier to read in Materials. Search opens that switch directly.",
    ),
    (
        "Make your own design",
        "a link on every widget page; “Widget builder” finds it",
    ),
    ("More in COSMIC Settings", "a link out of Halcyon"),
    (
        "Dock and panel",
        "Appearance's link to the bars' See-through; “see-through” finds it",
    ),
    (
        "Dock and panel hide timing",
        "Accessibility's link to the dock's Hide timing, which search opens itself",
    ),
    (
        "Not on your panel",
        "the Activity Island page's empty state; “island” finds the page",
    ),
    (
        "Point or click",
        "a line under Using the island, which search finds",
    ),
    (
        "Right-click",
        "a line under Using the island, which search finds",
    ),
    (
        "Middle-click",
        "a line under Using the island, which search finds",
    ),
    (
        "Swipe on a touchpad",
        "a line under Using the island, which search finds",
    ),
    ("Esc", "a line under Using the island, which search finds"),
    (
        "Restore",
        "a group in Changes with separate desktop and wallpaper actions",
    ),
    ("Changed Daily overview", "an entry in the Changes list"),
    ("Wallpaper from before Halcyon", "an entry in the Changes list"),
    ("Nothing to recover", "shown only when there is nothing to list"),
    ("No apps yet", "shown only when there is nothing to list"),
    ("Nothing waiting", "shown only when there is nothing to list"),
    ("No shortcuts of your own yet", "shown only when there is nothing to list"),
    ("Tiling is off", "a notice, not a setting"),
    ("Update your widgets?", "a question that opens from Apply design in the widget builder"),
    ("Displays", "a status row on Help that opens the setting it’s about"),
    ("Islands panel", "a status row on Help that opens the setting it’s about; Updates has the group"),
    ("Set up your desktop", "a card shown until setup is finished; Home has it in search"),
    ("Status", "a status row that opens the setting it’s about"),
    ("Check again", "a button"),
    ("Search settings", "a key listed under Keys in this window on Accessibility, which search finds"),
    ("Undo", "a key listed under Keys in this window on Accessibility, which search finds"),
    ("Go back", "a key listed under Keys in this window on Accessibility, which search finds"),
    ("Move between controls", "a key listed under Keys in this window on Accessibility, which search finds"),
    ("Close", "a key listed under Keys in this window on Accessibility, which search finds"),
];

/// Labels the screen draws only in a state the test fixture lacks, and why.
#[cfg(test)]
pub(super) const UNCHECKED_LABELS: &[(&str, &str)] = &[
    (
        "Smallest value",
        "in Data tiles' Add a tile, shown once Gauge is chosen",
    ),
    (
        "Largest value",
        "in Data tiles' Add a tile, shown once Progress bar or Gauge is chosen",
    ),
    ("Tomorrow", "in Calendar, shown once a calendar is connected"),
    ("Days shown", "in Calendar, shown once a calendar is connected"),
    ("All-day events", "in Calendar, shown once a calendar is connected"),
    ("Hide finished events", "in Calendar, shown once a calendar is connected"),
    ("Show event location", "in Calendar, shown once a calendar is connected"),
    ("Hide event details", "in Calendar, shown once a calendar is connected"),
    ("Calendar colors", "in Calendar, shown once a calendar is connected"),
    ("Highlight meetings", "in Calendar, shown once a calendar is connected"),
    (
        "Window tone",
        "on Appearance under Mode, shown once a style is applied; \
         window_tone_native_captures reveals it",
    ),
];

const fn finish_hit(page: Page) -> SearchHit {
    hit(
        page,
        "Widget finish",
        "saved shared glass finish crystal refraction material",
        false,
    )
    .at("widget-glass-finish")
}

const fn hit(page: Page, label: &'static str, terms: &'static str, advanced: bool) -> SearchHit {
    SearchHit {
        page,
        label,
        terms,
        advanced,
        anchor: if advanced {
            "settings-advanced"
        } else {
            "page-start"
        },
        destination: AppSettingsPage::Operation,
        open: SearchOpen::None,
        bar: None,
        section: None,
        names_page: false,
    }
}

/// What a search found. `partial` says no result matched every word, so the
/// results are the ones that match the most words.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Matches {
    pub hits: Vec<SearchHit>,
    pub partial: bool,
}

/// Every result: the hand-written ones with their anchors and synonyms, then
/// each row title and heading the pages draw that none of them names.
fn index() -> &'static [SearchHit] {
    static INDEX: std::sync::OnceLock<Vec<SearchHit>> = std::sync::OnceLock::new();
    INDEX.get_or_init(|| {
        let mut index = SEARCH.to_vec();
        for hit in &mut index {
            let title = if hit.page == Page::General {
                hit.destination.title()
            } else {
                hit.page.title()
            };
            hit.names_page |= hit.label == title && hit.bar.is_none() && !hit.advanced;
        }
        // Every page is found by its title, ahead of the rows on it.
        let pages = Page::ALL
            .into_iter()
            .filter(|page| *page == page.canonical() && *page != Page::General)
            // Headed “Unfinished changes” and “Keyboard shortcuts”, which find them.
            .filter(|page| !matches!(page, Page::PendingChanges | Page::DesktopShortcuts))
            .map(|page| hit(page, page.title(), "", false).names_page())
            .chain(
                [AppSettingsPage::Home]
                    .into_iter()
                    .chain(AppSettingsPage::ALL)
                    .chain([AppSettingsPage::WhatsNew])
                    .map(|destination| {
                        hit(Page::General, destination.title(), "", false)
                            .destination(destination)
                            .names_page()
                    }),
            );
        for row in pages.chain(ROWS.iter().copied()) {
            if !index.iter().any(|hit| hit.same_row(&row)) {
                index.push(row);
            }
        }
        index
    })
}

/// Search stays entirely local. Whole words and prefixes come before aliases
/// and spelling corrections; a typo never displaces a literal result. A
/// result named after its page comes before the rows on pages.
/// How many row titles one page lists when only its name matches.
const PAGE_ROWS: usize = 6;

pub fn search(query: &str) -> Vec<SearchHit> {
    find(query).hits
}

/// [`search`], and whether the results match only some of the words.
pub fn find(query: &str) -> Matches {
    use std::cmp::Reverse;

    let mut query = query_words(query);
    if query.is_empty() {
        return Matches::default();
    }
    // Repeating a word must not inflate its relevance.
    let mut seen = std::collections::HashSet::new();
    query.retain(|word| seen.insert(word.clone()));
    let phrase = query.join(" ");
    // Renaming a destination must not steal common shortcuts. More specific
    // phrases such as “desktop icons” still go through ordinary ranking.
    let shortcut = match phrase.as_str() {
        "font" | "fonts" | "icons" | "fonts icons" | "colors type" => Some(Page::DesktopAppearance),
        "glass" | "glass transparency" | "transparency" => Some(Page::Appearance),
        "styles looks" => Some(Page::Themes),
        _ => None,
    };
    let mut complete = Vec::new();
    let mut some = Vec::new();
    for (index, entry) in index().iter().copied().enumerate() {
        let label = search_words(entry.label);
        let owner = entry.page.navigation_owner(entry.open == SearchOpen::WidgetGlass);
        let page = search_words(owner.title());
        let terms = search_words(entry.terms);
        let parent = search_words(owner.nav().title());
        let fields = [(&label, 12), (&page, 8), (&terms, 6), (&parent, 2)];
        let mut corrections = 0;
        let mut aliases = 0;
        let mut prefixes = 0;
        let mut relevance = 0;
        let mut found = 0;
        // Each word found is in this result's own name.
        let mut in_label = true;
        // Some word found is in this result's own name.
        let mut named = false;
        for word in &query {
            let best = fields
                .iter()
                .enumerate()
                .flat_map(|(field, (tokens, weight))| {
                    tokens.iter().filter_map(move |token| {
                        word_match(word, token).map(|(typo, alias, prefix)| {
                            (typo, alias, prefix, Reverse(*weight), field)
                        })
                    })
                })
                .min();
            if let Some((typo, alias, prefix, Reverse(weight), field)) = best {
                corrections += usize::from(typo);
                aliases += usize::from(alias);
                prefixes += usize::from(prefix);
                relevance += weight;
                found += 1;
                in_label &= field == 0 && !typo;
                named |= field == 0;
            }
        }
        if found == 0 {
            continue;
        }
        // Every word found is in the page's name, typed and not a synonym.
        let names_page = entry.names_page && in_label && aliases == 0;
        // “Layout” is the old name for the desktop arrangement editor.
        if label.join(" ") == phrase || (phrase == "layout" && entry.open == SearchOpen::Arrange) {
            relevance += 100;
        }
        if page.len() == query.len()
            && query
                .iter()
                .zip(&page)
                .all(|(word, token)| word_match(word, token).is_some())
        {
            relevance += 40;
            // A broad page query should open its common controls before its
            // update interval, even if that interval repeats the page name.
            if !entry.advanced {
                relevance += 6;
            }
        }
        // A word in a category title should not crowd out actual controls.
        // For example, every font row now also belongs to Colors & typography.
        let category_only = !named && !entry.names_page && page.len() > 1
            && !query.iter().any(|word| terms.contains(word));
        let rank = (
            Reverse(found),
            !(entry.names_page && shortcut == Some(entry.page)),
            // Typing a page's name, not a synonym of it, opens that page.
            !names_page,
            corrections,
            aliases,
            prefixes,
            category_only,
            Reverse(relevance),
            // On a tie, a hand-written result before a row title.
            index >= SEARCH.len(),
            entry.advanced,
            index,
        );
        // A row title found only through its page's name.
        let by_page = !named && index >= SEARCH.len();
        if found == query.len() {
            complete.push((rank, entry, by_page));
        } else {
            some.push((rank, entry, by_page));
        }
    }
    // Nothing matches every word: show what matches the most of them.
    let partial = complete.is_empty();
    let mut matches = if partial { some } else { complete };
    matches.sort_unstable_by_key(|(rank, _, _)| *rank);
    // A page with many rows lists only its first few for its name, so
    // results from other pages still show.
    let mut by_page: Vec<(Page, usize)> = Vec::new();
    matches.retain(|(_, hit, only_page)| {
        if !only_page {
            return true;
        }
        match by_page.iter_mut().find(|(page, _)| *page == hit.page) {
            Some((_, count)) => {
                *count += 1;
                *count <= PAGE_ROWS
            }
            None => {
                by_page.push((hit.page, 1));
                true
            }
        }
    });
    Matches {
        partial: partial && !matches.is_empty(),
        hits: matches
            .into_iter()
            .take(10)
            .map(|(_, hit, _)| hit)
            .collect(),
    }
}

fn search_words(text: &str) -> Vec<String> {
    text.split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// Words that say nothing about which setting someone wants.
const STOP_WORDS: &[&str] = &[
    "a", "an", "and", "are", "at", "be", "by", "can", "do", "does", "for", "from", "how", "i",
    "in", "is", "it", "its", "me", "my", "of", "on", "or", "the", "this", "to", "when", "where",
    "which", "with", "you", "your",
];

/// Phrases people type for something the screens name in other words.
const PHRASES: &[(&str, &str)] = &[
    ("widget colors", "accent color"),
    ("widget colours", "accent color"),
    ("time zone", "timezone"),
    ("sign in", "signin"),
    ("log in", "signin"),
    ("first run", "wizard"),
    ("start over", "wizard"),
    ("see through", "seethrough"),
    ("night mode", "dark"),
    ("dark mode", "dark"),
    ("light mode", "light"),
    ("do not disturb", "dnd"),
    ("add widget", "widgets"),
    ("add widgets", "widgets"),
    ("add a widget", "widgets"),
];

/// The query's words, without stop words unless that leaves nothing.
fn query_words(query: &str) -> Vec<String> {
    let mut text = format!(" {} ", search_words(query).join(" "));
    for (phrase, word) in PHRASES {
        text = text.replace(&format!(" {phrase} "), &format!(" {word} "));
    }
    let words = search_words(&text);
    let meaningful: Vec<String> = words
        .iter()
        .filter(|word| !STOP_WORDS.contains(&word.as_str()))
        .cloned()
        .collect();
    if meaningful.is_empty() { words } else { meaningful }
}

/// Other words for what the screens call something.
fn synonyms(word: &str) -> &'static [&'static str] {
    match word {
        "transparent" | "transparency" | "seethrough" | "translucent" => {
            &["opacity", "transparency", "glass"]
        }
        "colour" => &["color"],
        "colours" => &["colors"],
        "autostart" | "boot" | "signin" | "login" => &["startup", "sign"],
        "hotkey" | "hotkeys" | "keybinding" | "keybindings" => &["shortcuts"],
        "wallpapers" | "background" | "backdrop" => &["wallpaper"],
        "taskbar" | "launcher" => &["dock", "panel"],
        "topbar" | "menubar" | "bar" => &["panel"],
        "monitor" | "monitors" | "screen" | "screens" | "displays" | "output" => &["display"],
        "timezone" => &["timezone", "city"],
        "google" | "ics" | "ical" | "caldav" | "outlook" | "agenda" | "events" => &["calendar"],
        "bigger" | "smaller" | "larger" | "scale" | "scaling" | "zoom" => &["size"],
        // A theme is a set of colors; a style is the widget cards' shape.
        "theme" | "themes" => &["themes", "colors"],
        "wizard" | "onboarding" | "setup" => &["set", "wizard"],
        "left" | "right" | "top" | "bottom" | "side" => &["position"],
        "image" | "images" | "photo" | "photos" | "picture" | "pictures" => &["picture", "wallpaper"],
        "upgrade" | "upgrades" => &["updates"],
        "tiling" | "tile" => &["tile"],
        "font" | "fonts" => &["fonts", "text"],
        _ => &[],
    }
}

/// (spelling correction, synonym, prefix). Short words and technical names
/// such as CPU and RAM are never fuzzy matched.
fn word_match(word: &str, token: &str) -> Option<(bool, bool, bool)> {
    if token == word {
        return Some((false, false, false));
    }
    if token.starts_with(word) {
        return Some((false, false, true));
    }
    for alias in synonyms(word) {
        if token.starts_with(alias) {
            return Some((false, true, token != *alias));
        }
    }
    one_typo(word, token).then_some((true, false, false))
}

/// One insertion, deletion, replacement or adjacent transposition after the
/// first letter. Corrections need words of at least five letters, so short
/// words, acronyms and partly typed words never match something unrelated.
fn one_typo(left: &str, right: &str) -> bool {
    if !left.is_ascii() || !right.is_ascii() {
        return false;
    }
    let (left, right) = (left.as_bytes(), right.as_bytes());
    if left.len().min(right.len()) < 5
        || left.len().abs_diff(right.len()) > 1
        || left[0] != right[0]
    {
        return false;
    }
    let common = left.iter().zip(right).take_while(|(a, b)| a == b).count();
    match left.len().cmp(&right.len()) {
        std::cmp::Ordering::Equal => {
            common < left.len()
                && (left[common + 1..] == right[common + 1..]
                    || (common + 1 < left.len()
                        && left[common] == right[common + 1]
                        && left[common + 1] == right[common]
                        && left[common + 2..] == right[common + 2..]))
        }
        std::cmp::Ordering::Less => left[common..] == right[common + 1..],
        std::cmp::Ordering::Greater => left[common + 1..] == right[common..],
    }
}

pub fn search_id() -> cosmic::widget::Id {
    cosmic::widget::Id::new("settings-search")
}

impl Page {
    /// Widget finishes share the wallpaper renderer but are edited under Appearance.
    pub(super) fn navigation_owner(self, editing_glass: bool) -> Self {
        if self == Self::WeatherEffects && editing_glass {
            Self::Appearance
        } else {
            self
        }
    }

    /// The parent used for a direct link when Back has no visit to return to.
    pub(super) fn parent(self) -> Option<Self> {
        match self.canonical() {
            Self::Home
            | Self::Overview
            | Self::AppearanceMenu
            | Self::DesktopMenu
            | Self::General
            | Self::Changes => None,
            Self::Themes
            | Self::Appearance
            | Self::DesktopWallpaper
            | Self::WeatherEffects
            | Self::DesktopAppearance => Some(Self::AppearanceMenu),
            Self::DesktopPanel | Self::DesktopDock => Some(Self::Bars),
            Self::Bars
            | Self::ActivityIsland
            | Self::DesktopWindows
            | Self::DesktopMotion
            | Self::DesktopIcons
            | Self::EdgeMenu => Some(Self::DesktopMenu),
            // The style gallery links to these editors.
            Self::DesktopProfiles | Self::DesktopAutomation => {
                Some(Self::Themes)
            }
            Self::AdaptiveLooks => Some(Self::DesktopAutomation),
            Self::PendingChanges => Some(Self::Changes),
            Self::DesktopWindowRules | Self::DesktopShortcuts => Some(Self::DesktopWindows),
            _ => Some(Self::Overview),
        }
    }
    pub(super) fn save_hint(self) -> &'static str {
        match self {
            Self::Overview => "Edit layout to preview changes before applying",
            Self::Themes => "Choose a style to preview it here",
            Self::DesktopWallpaper => "Choose a wallpaper to preview it here",
            Self::DesktopProfiles => "Choose a look to see what it includes",
            Self::Notes => "",
            _ => "",
        }
    }
}

pub fn latest_desktop_change() -> Option<(crate::desktop::Owner, String, String)> {
    latest_desktop_record().map(|change| (change.owner, change.label, change.id))
}
fn latest_desktop_record() -> Option<crate::desktop::store::LatestChange> {
    crate::desktop::actions::history_store()
        .ok()?
        .latest_change()
        .ok()?
}

impl Settings {
    /// Re-reads the change Undo targets, with the summary Changes shows for it.
    pub(super) fn refresh_latest_change(&mut self) {
        let latest = latest_desktop_record();
        self.last_desktop_summary = latest.as_ref().map(|change| change.summary());
        self.last_desktop_change = latest.map(|change| (change.owner, change.label, change.id));
    }
    pub(super) fn advanced_open(&self, page: Page) -> bool {
        self.advanced_pages.contains(&page)
    }
    #[cfg(test)]
    pub(super) fn pending_pages(&self) -> Vec<Page> {
        [
            (Page::WidgetLayout, self.placement.dirty()),
            (
                Page::DesktopProfiles,
                self.profiles.session_draft().is_some() || !self.profiles.parked().is_empty(),
            ),
            (Page::Notes, self.tools.dirty()),
            (Page::DesktopDock, self.desktop.dirty()),
            (Page::DesktopAppearance, self.system_appearance.dirty()),
            (Page::DesktopWallpaper, self.wallpaper.dirty()),
            (Page::DesktopIcons, self.desktop_icons.dirty()),
            (Page::DesktopWindows, self.windows.dirty()),
            (Page::DesktopWorkspaces, self.workspaces.dirty()),
            (
                Page::DesktopWindowRules,
                self.window_rules.session_draft().is_some(),
            ),
            (
                Page::DesktopShortcuts,
                self.shortcuts.session_draft().is_some(),
            ),
            (Page::DesktopAutomation, self.automation.dirty()),
        ]
        .into_iter()
        .filter_map(|(page, dirty)| dirty.then_some(page))
        .collect()
    }
    /// Undo exactly the action the user saw; a newer unseen action requires
    /// refreshing the label before it can be reversed.
    pub(super) fn undo_desktop_change(&mut self) -> Task<Message> {
        if !self.appearance_pending.is_empty() || self.notice_editing {
            let revision = crate::desktop::store::revision();
            let baseline = self.gesture_config.take();
            crate::desktop::actions::guarded(baseline.as_ref(), || self.flush_edits());
            if self.error {
                return Task::none();
            }
            if crate::desktop::store::revision() != revision {
                self.refresh_latest_change();
            }
        }
        let shown = self
            .last_desktop_change
            .as_ref()
            .map(|(_, _, id)| id.clone());
        self.undo_shown_change(shown)
    }
    /// The caller carries the original request through any queue delay.
    pub(super) fn undo_shown_change(&mut self, shown: Option<String>) -> Task<Message> {
        if self.native_worker_needed() {
            return self.background_undo(shown, None);
        }
        let undone = shown.clone();
        let result = crate::desktop::actions::history_store().and_then(|store| {
            let id = shown.ok_or_else(|| {
                crate::desktop::DesktopError::UndoUnavailable("No settings action to undo".into())
            })?;
            let result = store.undo_latest(&id);
            if result.is_ok() {
                crate::desktop::wallpaper::automatic::after_undo(&store);
            }
            self.undo_review = if matches!(
                result,
                Err(crate::desktop::DesktopError::Conflict(_)
                    | crate::desktop::DesktopError::FieldConflict { .. })
            ) {
                store.review_undo(&id).ok()
            } else {
                None
            };
            result
        });
        match result {
            Ok(_) => {
                self.status.clear();
                self.error = false;
                if let Some(id) = &undone {
                    self.profiles.forget_applied(id);
                }
                #[cfg(test)]
                {
                    self.preference_undo = None;
                }
            }
            Err(error) => self.failed(error.to_string()),
        }
        self.refresh_latest_change();
        self.after_desktop_change()
    }
    /// Puts back one older change from Changes. A setting changed since
    /// stops it and opens the review, which keeps those values.
    pub(super) fn put_back_change(&mut self, id: String) -> Task<Message> {
        if self.native_worker_needed() {
            return self.background_put_back(id);
        }
        let result = crate::desktop::actions::history_store().and_then(|store| {
            let result = store.put_back(&id);
            if result.is_ok() {
                crate::desktop::wallpaper::automatic::after_undo(&store);
            }
            self.undo_review = if matches!(
                result,
                Err(crate::desktop::DesktopError::Conflict(_)
                    | crate::desktop::DesktopError::FieldConflict { .. })
            ) {
                store.review_put_back(&id).ok()
            } else {
                None
            };
            result
        });
        match result {
            Ok(_) => {
                self.status.clear();
                self.error = false;
                self.profiles.forget_applied(&id);
                self.wizard_undo_completed(Some(id));
            }
            Err(error) => self.failed(error.to_string()),
        }
        self.refresh_latest_change();
        self.after_desktop_change()
    }
    pub(super) fn resolve_undo_review(
        &mut self,
        review: crate::desktop::store::UndoReview,
        restore: bool,
    ) -> Task<Message> {
        if self.native_worker_needed() {
            return self.background_undo(None, Some((review, restore)));
        }
        let result = crate::desktop::actions::history_store().and_then(|store| {
            if restore {
                store.accept_undo_review(&review)
            } else {
                store.keep_undo_current(&review)
            }
            .inspect(|_| crate::desktop::wallpaper::automatic::after_undo(&store))
        });
        match result {
            Ok(_) => {
                if restore {
                    self.profiles.forget_applied(review.id());
                    self.wizard_undo_completed(Some(review.id().to_string()));
                }
                self.undo_review = None;
                self.error = false;
                self.status.clear();
            }
            Err(error) => self.failed(error.to_string()),
        }
        self.refresh_latest_change();
        self.after_desktop_change()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cosmic::Application;
    #[test]
    fn wallpaper_fade_searches_reach_the_control_for_each_bar() {
        for (query, kind) in [
            ("dock penumbra", PanelKind::Dock),
            ("panel fade", PanelKind::Panel),
        ] {
            assert_eq!(search(query)[0], wallpaper_blend(kind), "{query}");
        }
        let hits = search("penumbra");
        for kind in PanelKind::ALL {
            assert!(hits.contains(&wallpaper_blend(kind)));
        }
    }

    #[test]
    fn weather_effects_are_found_on_their_own_page_by_old_and_new_names() {
        for query in [
            "weather effects",
            "wallpaper effects",
            "moving effect",
            "match the weather",
            "rain",
            "snow",
            "fog",
            "cloud shadows",
        ] {
            let hits = search(query);
            let first = hits
                .iter()
                .position(|hit| hit.page == Page::WeatherEffects)
                .unwrap_or_else(|| panic!("{query}: {hits:?}"));
            assert!(first < 3, "{query}: {hits:?}");
            // Nothing still sends them to Wallpaper.
            assert!(
                !hits
                    .iter()
                    .any(|hit| hit.page == Page::DesktopWallpaper && hit.anchor() == "rain-controls"),
                "{query}"
            );
        }
        // The old name still finds the page, beside its weather switch.
        let hits = search("weather effects");
        assert!(hits.iter().all(|hit| hit.page == Page::WeatherEffects), "{hits:?}");
        assert!(
            hits.iter()
                .take(2)
                .any(|hit| hit.names_page_result() && hit.label == "Weather effects"),
            "{hits:?}"
        );
        assert_eq!(search("moving effect")[0].anchor(), "rain-controls");
        // Wallpaper itself stays where it was.
        assert_eq!(search("wallpaper")[0].page, Page::DesktopWallpaper);
        // A root of its own, counted where effects always were.
        assert_eq!(Page::WeatherEffects.parent(), Some(Page::AppearanceMenu));
        assert_eq!(Page::WeatherEffects.sidebar(), Page::WeatherEffects);
        assert_eq!(Page::WeatherEffects.usage_key(), "desktop-wallpaper");
        assert_eq!(Page::WeatherEffects.nav_title(), "Weather effects");
        // The narrow rail keeps it to one short word.
        assert_eq!(Page::WeatherEffects.rail_title(), "Effects");
    }

    #[test]
    fn architecture_search_routing_survives_label_changes() {
        if crate::displays::test_support::isolated(
            "settings::navigation::tests::architecture_search_routing_survives_label_changes",
        ) {
            return;
        }
        let (mut app, _) = Settings::init(cosmic::app::Core::default(), Page::Overview);
        for original in SEARCH {
            let renamed = SearchHit {
                label: "Renamed control",
                ..*original
            };
            assert_eq!(renamed.anchor(), original.anchor());
            assert_eq!(renamed.app_destination(), original.app_destination());
            let _ = app.handle(Message::SearchResult(renamed));
            assert_eq!(app.page, Page::parse(renamed.page.key()));
            if renamed.page == Page::General {
                assert_eq!(app.app_settings_page, renamed.app_destination());
            }
            match renamed.open {
                SearchOpen::StarterLook(id) => {
                    assert_eq!(app.home_edit.look.as_ref().map(|look| look.id), Some(id));
                }
                SearchOpen::WidgetGlass => assert!(app.rain.glass_editor),
                SearchOpen::WidgetThemes => {
                    assert_eq!(app.visual.tab, super::super::visual::Tab::Style)
                }
                SearchOpen::Library { on_desktop } => {
                    assert_eq!(app.library_on_desktop, on_desktop);
                    assert!(app.library_query.is_empty());
                }
                SearchOpen::City => assert!(app.city_editing),
                SearchOpen::Effects => assert!(app.system_appearance.effects),
                SearchOpen::Styles => assert!(app.open_sections.contains("appearance-all-styles")),
                SearchOpen::Readability | SearchOpen::Transparency => {
                    assert!(app.material_adjust);
                    assert_eq!(app.material_target, crate::materials::Target::Widgets);
                }
                SearchOpen::Metric(metric) => assert!(app.devbox_details.contains(&metric)),
                // The desktop editor opens, or Settings' own when it can't.
                SearchOpen::Arrange => assert!(app.busy || app.canvas_visible()),
                SearchOpen::None => {}
            }
        }
    }

    #[test]
    fn every_route_has_one_main_home_and_old_links_still_work() {
        let entries: Vec<Page> = Page::SIDEBAR
            .iter()
            .flat_map(|(_, pages)| pages.iter().copied())
            .collect();
        for page in Page::ALL {
            // Every page lights exactly one menu entry.
            assert!(
                entries.contains(&page.menu()) || page.menu() == Page::PINNED,
                "{page:?}"
            );
            let destination = match page {
                Page::WidgetLayout | Page::Widgets | Page::Desktop => Page::Overview,
                Page::DesktopWorkspaces => Page::DesktopWindows,
                // Adaptive looks are chosen on the time of day page.
                Page::AdaptiveLooks => Page::DesktopAutomation,
                page => page,
            };
            assert_eq!(Page::parse(page.key()), destination);
            // Back never leaves a page's own sidebar entry for another group.
            if let Some(parent) = page.parent() {
                assert_eq!(parent.menu(), page.menu(), "{page:?}");
            }
        }
        assert_eq!(Page::parse("layout"), Page::Overview);
        assert_eq!(Page::parse("devbox"), Page::Devbox);
        assert_eq!(Page::parse("presets"), Page::DesktopProfiles);
        assert_eq!(Page::parse("home"), Page::Home);
        assert_eq!(Page::parse("desktop"), Page::Overview);
        assert_eq!(Page::parse("widgets"), Page::Overview);
        assert_eq!(Page::parse("dock"), Page::DesktopDock);
        assert_eq!(Page::parse("panel"), Page::DesktopPanel);
        assert_eq!(Page::parse("island"), Page::ActivityIsland);
        assert_eq!(Page::parse("effects"), Page::WeatherEffects);
        // Old command keys still open something sensible.
        assert_eq!(Page::parse("desktop-dock"), Page::DesktopDock);
        assert_eq!(Page::parse("weather-effects"), Page::WeatherEffects);
        assert_eq!(Page::parse("desktop-profiles"), Page::DesktopProfiles);
        assert_eq!(Page::parse("no-such-page"), Page::Home);
        assert_eq!(Page::parse("settings"), Page::General);
        assert_eq!(Page::parse("adaptive"), Page::DesktopAutomation);
        assert_eq!(Page::Calendar.parent(), Some(Page::Overview));
        assert_eq!(Page::DesktopDock.parent(), Some(Page::Bars));
        assert_eq!(Page::Bars.parent(), Some(Page::DesktopMenu));
        assert_eq!(Page::DesktopWorkspaces.sidebar(), Page::DesktopWindows);
        // Looks and Time of day left the sidebar; Appearance leads to them.
        assert_eq!(Page::Moments.sidebar(), Page::Themes);
        assert_eq!(Page::DesktopProfiles.sidebar(), Page::Themes);
        assert_eq!(Page::DesktopAutomation.sidebar(), Page::Themes);
        assert_eq!(Page::DesktopProfiles.parent(), Some(Page::Themes));
        assert_eq!(Page::DesktopAutomation.parent(), Some(Page::Themes));
        assert_eq!(
            entries,
            [
                Page::Home,
                Page::Overview,
                Page::AppearanceMenu,
                Page::DesktopMenu,
                Page::General
            ]
        );
        // Every root is its own destination and has no parent.
        for page in entries {
            assert_eq!(page.sidebar(), page, "{page:?}");
            assert_eq!(page.parent(), None, "{page:?}");
        }
        // Roots have no parent; detailed editors go Back to their root.
        assert_eq!(Page::DesktopAppearance.parent(), Some(Page::AppearanceMenu));
        assert_eq!(Page::Moments.parent(), Some(Page::Themes));
        assert_eq!(Page::DesktopMotion.parent(), Some(Page::DesktopMenu));
        assert_eq!(
            Page::DesktopWindowRules.parent(),
            Some(Page::DesktopWindows)
        );
    }
    #[test]
    fn task_search_finds_fields_and_opens_advanced_only_when_needed() {
        assert_eq!(search("CITY")[0].page, Page::Weather);
        assert_eq!(search("gpu")[0].page, Page::Devbox);
        assert_eq!(search("calendar update")[0].page, Page::Calendar);
        assert!(search("calendar update")[0].advanced);
        assert!(search("  ").is_empty());
        assert!(search("nonexistentthing").is_empty());
    }

    #[test]
    fn search_finds_starter_looks_time_rules_and_surface_controls() {
        for (query, anchor) in [
            ("look studio", "theme-create-look"),
            ("borderless widgets", "theme-visual-editor"),
            ("visual editor", "theme-visual-editor"),
            ("halcyon", "appearance-look-halcyon-wing"),
            ("halcyon wing", "appearance-look-halcyon-wing"),
            ("sunwake", "appearance-look-sunwake"),
            ("folio", "appearance-look-folio"),
            ("b side", "appearance-look-b-side"),
            ("treeline", "appearance-look-treeline"),
            ("eclipse", "appearance-look-eclipse"),
            ("blue orbit", "appearance-look-blue-orbit"),
            ("rose silk", "appearance-look-rose-silk"),
            ("inkstone", "appearance-look-inkstone"),
            ("lemon coast", "appearance-look-lemon-coast"),
            ("violet hour", "appearance-look-violet-hour"),
            ("racing orange", "appearance-look-racing-orange"),
            ("tidal jade", "appearance-look-tidal-jade"),
            ("dune paper", "appearance-look-dune-paper"),
            ("At a set time", "automation-add-time"),
            ("When a display connects", "automation-add-display"),
            ("At sunrise or sunset", "automation-add-solar"),
            ("more widgets", "library-all"),
        ] {
            assert_eq!(search(query)[0].anchor(), anchor, "{query}");
        }
        assert_eq!(search("prism")[0].open, SearchOpen::WidgetGlass);
        for (query, hit) in [
            ("Dock › See-through", DOCK_SEE_THROUGH),
            ("Panel › See-through", PANEL_SEE_THROUGH),
            ("Windows › Frosted surfaces and blur", WINDOW_BLUR),
        ] {
            let first = search(query)[0];
            assert_eq!(first.page, hit.page, "{query}");
            assert_eq!(first.anchor(), hit.anchor(), "{query}");
        }
    }

    #[test]
    fn search_ranks_specific_controls_and_common_page_options_first() {
        assert_eq!(search("memory usage")[0].label, "Memory");
        // A page’s own name opens the page, ahead of the rows on it.
        for (query, page) in [
            ("calendar", Page::Calendar),
            ("weather", Page::Weather),
            ("clock", Page::Clock),
            ("time", Page::DesktopAutomation),
        ] {
            let hit = search(query)[0];
            assert_eq!(hit.page, page, "{query}");
            assert!(hit.names_page, "{query}");
        }
        assert_eq!(search("weather location")[0].label, "Location");
        assert_eq!(search("clock time")[0].label, "Time and date");
        let update = search("calendar update")[0];
        assert_eq!((update.page, update.label), (Page::Calendar, "Update every"));
        let colors = search("colors");
        assert_eq!(colors[0].page, Page::DesktopAppearance);
        assert!(colors.iter().any(|hit| hit.label == "Use these colors in apps"));
        assert!(colors.iter().any(|hit| hit.label == "Accent color"));
        assert!(colors.iter().any(|hit| hit.page == Page::DesktopWallpaper));
        assert_eq!(colors, search("colors"));
    }

    #[test]
    fn renamed_settings_are_found_by_their_new_and_old_names() {
        for (query, page) in [
            ("glass and transparency", Page::Appearance),
            ("styles and looks", Page::Themes),
            ("fonts and icons", Page::DesktopAppearance),
            ("desktop icons", Page::DesktopIcons),
            ("widget colors", Page::Themes),
        ] {
            assert_eq!(search(query)[0].page, page, "{query}");
        }
        // The shortcuts page comes before the keys listed on Accessibility.
        for query in ["shortcuts", "keyboard shortcuts", "Keyboard Shortcuts"] {
            let hit = search(query)[0];
            assert_eq!(
                (hit.page, hit.label),
                (Page::DesktopShortcuts, "Keyboard shortcuts")
            );
        }
        // The Edge menu was Widget controls.
        for query in ["edge menu", "widget controls", "open now"] {
            assert_eq!(search(query)[0].page, Page::EdgeMenu, "{query}");
        }
        // The Activity island was the Activity pill.
        for query in ["activity island", "activity pill"] {
            assert_eq!(search(query)[0].page, Page::ActivityIsland, "{query}");
        }
        for query in ["hide if covered", "hide behind windows"] {
            assert_eq!(search(query)[0].label, "Visibility", "{query}");
        }
        // Accessibility's link opens the dock's hide timing itself.
        let timing = search("hide timing")[0];
        assert_eq!(timing, DOCK_HIDE_TIMING);
        assert_eq!(timing.anchor(), "dock-timing");
        assert!(timing.advanced);
        assert_eq!(search("dock slide speed")[0].anchor(), "dock-timing");
    }

    #[test]
    fn search_accepts_common_typos_without_fuzzy_acronyms_or_unrelated_words() {
        for query in ["calender", "calndar", "calendarr", "clalendar", "claendar"] {
            assert_eq!(search(query)[0].page, Page::Calendar, "{query}");
        }
        assert_eq!(search("netwrok")[0].label, "Network");
        let update = search("calender updat")[0];
        assert_eq!((update.page, update.label), (Page::Calendar, "Update every"));
        for query in [
            "cpx",
            "gpx",
            "zxyw",
            "caaaalendar",
            "---",
            "🪴",
        ] {
            assert!(search(query).is_empty(), "{query}");
        }
        // A word that matches nothing leaves the others to rank alone.
        let partial = find("calendar banana");
        assert!(partial.partial);
        assert_eq!(partial.hits[0].page, Page::Calendar);
    }

    #[test]
    fn search_synonyms_reach_existing_controls_and_keep_their_anchors() {
        for query in ["transparent", "transparency", "widget transparent"] {
            let hit = search(query)[0];
            assert_eq!(hit.page, Page::Appearance, "{query}");
            assert!(!hit.advanced);
            // Straight to the widget material's see-through control.
            assert_eq!(hit, SEE_THROUGH, "{query}");
        }
        for query in [
            "colours",
            "accent",
            "palette",
            "wallpaper colors",
            "widget colors",
        ] {
            let hit = search(query)[0];
            assert!(
                matches!(hit.page, Page::DesktopWallpaper | Page::Themes),
                "{query}"
            );
            assert!(!hit.advanced);
        }
        assert_eq!(search("autostart")[0].label, "Running and startup");
        assert_eq!(search("hotkeys")[0].page, Page::DesktopShortcuts);
        assert_eq!(search("uptime")[0].label, "Uptime");
        assert_eq!(search("time since start")[0].label, "Uptime");
        let hit = search("memory cache")[0];
        assert_eq!(hit.anchor(), "devbox-memory");
        let hit = search("dock spacing")[0];
        assert!(hit.advanced);
        assert_eq!(hit.anchor(), "dock-advanced");
        let hit = search("calendar refresh")[0];
        assert!(hit.advanced);
        assert_eq!(hit.anchor(), "settings-advanced");
    }

    #[test]
    fn search_handles_punctuation_and_multiple_words_without_dropping_terms() {
        assert_eq!(search("GPU-readings")[0].label, "Graphics (GPU)");
        assert_eq!(search("  MEMORY / cache  ")[0].label, "Memory");
        assert_eq!(
            search("calendar update"),
            search("calendar calendar update")
        );
        // Builder now supports both Calendar and GPU parts; use an actually
        // unsupported second term to verify that search retains every word.
        assert!(find("calendar bluetooth").partial);
        assert!(search("calendar agenda").iter().any(|hit| hit.page == Page::Builder));
        assert_eq!(search("gpu recipe")[0].page, Page::Builder);
        assert!(find("calendar mystery option").partial);
        assert!(!find("calendar update").partial);
        assert!(search("desktop").len() <= 10);
    }

    // IA-01: what people type, including the exact names of rows they can
    // see, reaches the page that has it.
    #[test]
    fn search_finds_what_people_type_on_the_right_page() {
        use crate::desktop::panels::PanelKind;
        for (query, page, destination) in [
            ("Text size", Page::DesktopAppearance, None),
            ("font size", Page::DesktopAppearance, None),
            ("bigger text", Page::DesktopAppearance, None),
            ("Show the date", Page::Clock, None),
            ("Picture size", Page::DesktopWallpaper, None),
            ("Start when you sign in", Page::General, Some(AppSettingsPage::Operation)),
            ("Set up again", Page::General, Some(AppSettingsPage::Operation)),
            ("setup wizard", Page::General, Some(AppSettingsPage::Operation)),
            ("onboarding", Page::General, Some(AppSettingsPage::Operation)),
            ("start over", Page::General, Some(AppSettingsPage::Operation)),
            ("first run", Page::General, Some(AppSettingsPage::Operation)),
            (
                "Background service",
                Page::General,
                Some(AppSettingsPage::Operation),
            ),
            (
                "Connected services",
                Page::General,
                Some(AppSettingsPage::Privacy),
            ),
            (
                "widget contents and accounts",
                Page::General,
                Some(AppSettingsPage::Privacy),
            ),
            ("opt out", Page::General, Some(AppSettingsPage::Privacy)),
            (
                "Custom widget designs",
                Page::General,
                Some(AppSettingsPage::Updates),
            ),
            (
                "update source",
                Page::General,
                Some(AppSettingsPage::Updates),
            ),
            ("guided setup", Page::Overview, None),
            ("Add a calendar", Page::Calendar, None),
            ("automatic player", Page::Music, None),
            ("check for updates", Page::General, Some(AppSettingsPage::Updates)),
            ("update", Page::General, Some(AppSettingsPage::Updates)),
            ("add widget", Page::Overview, None),
            ("time zone", Page::DesktopAutomation, None),
            ("schedule", Page::DesktopAutomation, None),
            ("taskbar", Page::DesktopDock, None),
            ("second monitor", Page::Overview, None),
            ("dock on left", Page::DesktopDock, None),
            ("dock transparency", Page::DesktopDock, None),
        ] {
            let found = find(query);
            assert!(!found.partial, "{query}");
            let hit = found.hits[0];
            assert_eq!(hit.page.canonical(), page, "{query}: {hit:?}");
            if let Some(destination) = destination {
                assert_eq!(hit.app_destination(), destination, "{query}: {hit:?}");
            }
        }
        assert_eq!(search("dock on left")[0].bar, Some(PanelKind::Dock));
        assert_eq!(search("dock transparency")[0].label, "See-through");
        // Stop words never decide a result, and a typo needs five letters.
        assert_eq!(search("the dock"), search("dock"));
        assert!(search("clok").is_empty());
        assert!(
            search("icloud").iter().all(|hit| hit.label != "Moving effect"),
            "{:?}",
            search("icloud")
        );
    }

    // NAV-10: common words for saving a copy, taking things away and
    // removing Halcyon reach the page that has them.
    #[test]
    fn search_finds_export_remove_and_uninstall() {
        for (query, label) in [
            ("export", "Looks"),
            ("backup", "Looks"),
            ("remove widget", "Widgets"),
            ("delete widget", "Widgets"),
            ("uninstall", "Stop using Halcyon"),
            ("remove halcyon", "Stop using Halcyon"),
        ] {
            let hits = search(query);
            assert!(
                hits.iter().take(3).any(|hit| hit.label == label),
                "{query}: {hits:?}"
            );
        }
    }

    #[test]
    fn layout_queries_reach_the_home_editor() {
        for query in ["layout", "arrange widgets", "resize widgets", "grid snap"] {
            let hit = search(query)[0];
            assert_eq!(hit.page, Page::Overview, "{query}");
            assert_eq!(hit.anchor(), "arrange-widgets", "{query}");
            assert_eq!(hit.open, SearchOpen::Arrange, "{query}");
            assert!(!hit.advanced);
        }
        let weather = search("weather layout")[0];
        assert_eq!((weather.page, weather.anchor()), (Page::Weather, "weather-layout"));
        // The editor in this window stays reachable, by its old name too.
        for query in ["arrange in this window", "arrange with keyboard"] {
            let here = search(query)[0];
            assert_eq!((here.page, here.anchor()), (Page::Overview, "canvas-start"));
            assert_eq!(here.open, SearchOpen::None);
        }
    }

    #[test]
    fn history_queries_reach_the_metric_details_instead_of_update_interval() {
        for (query, anchor) in [
            ("cpu history", "devbox-cpu"),
            ("memory graph", "devbox-memory"),
            ("disk sparkline", "devbox-disk"),
            ("network history", "devbox-network"),
            ("gpu history", "devbox-gpu"),
            ("swap", "devbox-memory"),
        ] {
            let hit = search(query)[0];
            assert_eq!(hit.page, Page::Devbox, "{query}");
            assert_eq!(hit.anchor(), anchor, "{query}");
            assert!(!hit.advanced, "{query}");
        }
        // Within System Monitor, only CPU, Network and GPU show history graphs.
        let hits = search("history");
        let mut metric_anchors: Vec<_> = hits
            .iter()
            .filter(|hit| hit.page == Page::Devbox)
            .map(|hit| hit.anchor())
            .collect();
        metric_anchors.sort_unstable();
        assert_eq!(
            metric_anchors,
            ["devbox-cpu", "devbox-gpu", "devbox-network"]
        );
        assert!(
            hits.iter()
                .any(|hit| hit.page == Page::Changes && hit.label == "Changes")
        );
        let chart = search("price history")[0];
        assert_eq!(
            (chart.page, chart.anchor()),
            (Page::Markets, "markets-chart")
        );
    }
}

/// The same navigation component used by COSMIC Settings.
pub(super) fn model(page: Page) -> cosmic::widget::nav_bar::Model {
    let mut model = cosmic::widget::nav_bar::Model::default();
    for destination in Page::SIDEBAR
        .iter()
        .flat_map(|(_, pages)| pages.iter())
        .copied()
    {
        model
            .insert()
            .text(destination.root_title())
            .icon(cosmic::widget::icon::from_name(destination.nav_icon()).size(18))
            .data(destination);
    }
    select(&mut model, page);
    model
}
pub(super) fn select(model: &mut cosmic::widget::nav_bar::Model, page: Page) {
    let id = model
        .iter()
        .find(|&id| model.data::<Page>(id) == Some(&page.menu()));
    if let Some(id) = id {
        model.activate(id);
    }
}

fn remembered_app_destination() -> Option<String> {
    crate::desktop::DesktopStore::from_env().ok().and_then(|store| {
        std::fs::read_to_string(store.state_dir().join("settings-app-destination")).ok()
    })
}
/// Settings was last left on the former Restore section, now Changes.
pub(super) fn left_in_restore() -> bool {
    remembered_app_destination().is_some_and(|key| key.trim() == "restore")
}
pub(super) fn app_destination() -> AppSettingsPage {
    remembered_app_destination()
        .and_then(|key| {
            AppSettingsPage::ALL
                .into_iter()
                .find(|page| page.key() == key.trim())
        })
        .unwrap_or_default()
}
pub(super) fn remember_app_destination(page: AppSettingsPage) {
    if super::capture_dir().is_some() && !super::preview() {
        return;
    }
    if let Ok(store) = crate::desktop::DesktopStore::from_env()
        && let Ok(path) = store.state_file("settings-app-destination")
    {
        if std::fs::create_dir_all(store.state_dir()).is_ok() {
            let _ = crate::config::write_config_text(&path, Some(page.key()));
        }
    }
}

/// Traverse focus and then reveal it, in order; no pointer scrolling required.
pub(super) fn keyboard_focus(backwards: bool) -> Task<Message> {
    let focus = if backwards {
        cosmic::iced::widget::operation::focus_previous()
    } else {
        cosmic::iced::widget::operation::focus_next()
    };
    focus.chain(cosmic::iced::runtime::task::effect(
        cosmic::iced::runtime::Action::widget(FocusReveal::default()),
    ))
}
pub(super) type FocusReveal = Reveal;

/// Each object has one editor with these three tabs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ObjectTab {
    #[default]
    Content,
    Design,
    Position,
}
impl ObjectTab {
    pub(super) const ALL: [Self; 3] = [Self::Content, Self::Design, Self::Position];
    pub(super) fn title(self) -> &'static str {
        match self {
            Self::Content => "Content",
            Self::Design => "Design",
            Self::Position => "Position",
        }
    }
}

/// One place Back can return to, with what made it that place.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Route {
    page: Page,
    app: AppSettingsPage,
    tab: ObjectTab,
    query: String,
    search_open: bool,
    scroll: f32,
    display: Option<String>,
    bar: crate::desktop::panels::PanelKind,
    arranging: bool,
    glass_editor: bool,
    saved_collection: bool,
    setup_review: Option<super::profiles::Selection>,
    report: Option<String>,
    /// The page was opened from the sidebar, so it shows no Back link.
    from_sidebar: bool,
}
const MAX_HISTORY: usize = 40;

/// A retained preview; resuming returns to the screen that owns it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeptTarget {
    Wallpaper,
    Colors,
    Setup(super::profiles::Selection),
    Adaptive,
    Placement,
    Canvas,
    Note,
    Page(Page),
    SetupChoices,
}

/// One row of the “Not applied” list.
#[derive(Clone, Debug)]
pub(super) struct Kept {
    pub title: String,
    pub root: Page,
    pub conflict: bool,
    pub target: KeptTarget,
}

/// What Undo and Ctrl+Z act on here. They never disagree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum UndoTarget {
    Note,
    Preview(Option<&'static str>),
    Canvas,
    Desktop(String, String),
    None,
}

pub(super) fn preview_kind(page: Page) -> Option<super::profiles::previews::PreviewKind> {
    use super::profiles::previews::PreviewKind;
    match page {
        Page::AppearanceMenu => Some(PreviewKind::Appearance),
        Page::Home | Page::Themes => Some(PreviewKind::Theme),
        Page::DesktopProfiles => Some(PreviewKind::Setup),
        Page::AdaptiveLooks => Some(PreviewKind::Adaptive),
        _ => None,
    }
}

pub(super) fn widget_of(page: Page) -> Option<crate::drawer::Widget> {
    use crate::drawer::Widget;
    Some(match page {
        Page::Glance => Widget::Glance,
        Page::Clock => Widget::Clock,
        Page::Weather => Widget::Weather,
        Page::Calendar => Widget::Calendar,
        Page::Devbox => Widget::Devbox,
        Page::Projects => Widget::Projects,
        Page::Music => Widget::Music,
        Page::Notes => Widget::Notes,
        Page::Focus => Widget::Focus,
        Page::Devices => Widget::Devices,
        Page::Messages => Widget::Messages,
        Page::Markets => Widget::Markets,
        Page::Folder => Widget::Folder,
        Page::Tiles => Widget::Tiles,
        Page::Mixer => Widget::Mixer,
        Page::Storage => Widget::Storage,
        Page::Github => Widget::Github,
        Page::Network => Widget::Network,
        Page::Clipboard => Widget::Clipboard,
        Page::Countdown => Widget::Countdown,
        Page::Habits => Widget::Habits,
        Page::Briefing => Widget::Briefing,
        Page::QuickLaunch => Widget::QuickLaunch,
        Page::Scratchpad => Widget::Scratchpad,
        _ => return None,
    })
}
pub(super) fn widget_page(widget: crate::drawer::Widget) -> Page {
    use crate::drawer::Widget;
    match widget {
        Widget::Glance => Page::Glance,
        Widget::Clock => Page::Clock,
        Widget::Weather => Page::Weather,
        Widget::Calendar => Page::Calendar,
        Widget::Devbox => Page::Devbox,
        Widget::Projects => Page::Projects,
        Widget::Music => Page::Music,
        Widget::Notes => Page::Notes,
        Widget::Focus => Page::Focus,
        Widget::Devices => Page::Devices,
        Widget::Messages => Page::Messages,
        Widget::Markets => Page::Markets,
        Widget::Folder => Page::Folder,
        Widget::Tiles => Page::Tiles,
        Widget::Mixer => Page::Mixer,
        Widget::Storage => Page::Storage,
        Widget::Github => Page::Github,
        Widget::Network => Page::Network,
        Widget::Clipboard => Page::Clipboard,
        Widget::Countdown => Page::Countdown,
        Widget::Habits => Page::Habits,
        Widget::Briefing => Page::Briefing,
        Widget::QuickLaunch => Page::QuickLaunch,
        Widget::Scratchpad => Page::Scratchpad,
    }
}

impl Settings {
    pub(super) fn canvas_visible(&self) -> bool {
        self.canvas.is_some()
            && ((self.page == Page::Overview && self.arranging)
                || (widget_of(self.page).is_some() && self.object_tab == ObjectTab::Position))
    }
    fn route(&self) -> Route {
        Route {
            page: self.page,
            app: self.app_settings_page,
            tab: self.object_tab,
            query: self.search_query.clone(),
            search_open: self.search_open,
            scroll: self.page_scroll.get(self.page.key()).copied().unwrap_or(0.),
            display: self.placement.display.clone(),
            bar: self.desktop.selected,
            arranging: self.arranging,
            glass_editor: self.rain.glass_editor,
            saved_collection: self.profiles.saved_collection,
            setup_review: (self.page == Page::DesktopProfiles && self.profiles.review_open())
                .then(|| self.profiles.selection().clone()),
            report: self.support.report.clone(),
            from_sidebar: self.from_sidebar,
        }
    }
    pub(super) fn remember_route(&mut self) {
        let route = self.route();
        if self.history.last() != Some(&route) {
            self.history.push(route);
            if self.history.len() > MAX_HISTORY {
                self.history.remove(0);
            }
        }
    }
    /// The header's Back link. It does what Alt+← does, and names where
    /// that goes: the screen you came from, or, with nothing before, the
    /// page this one sits under. A sidebar page opened from the sidebar has
    /// none; reached from a link on another page, it leads back there.
    pub(super) fn up_link(&self) -> Option<(String, Message)> {
        if !self.search_query.trim().is_empty() {
            return None;
        }
        let last = self.history.last();
        if last.is_some_and(|route| route.search_open || !route.query.trim().is_empty()) {
            return Some(("Search results".into(), Message::Back));
        }
        if self.page == Page::Overview && self.canvas_visible() {
            // The link stays while a drag or save is running (doing nothing
            // then), so the canvas never shifts under the pointer.
            return Some((
                Page::Overview.nav_title().into(),
                self.canvas_done().unwrap_or(Message::Preview),
            ));
        }
        // Back first closes the Look studio's part picker or its review.
        if self.page == Page::DesktopProfiles
            && let Some(draft) = &self.profiles.studio
            && (draft.picking.is_some() || draft.reviewing)
        {
            let name = draft.profile.name.trim();
            return Some((
                if name.is_empty() { "Look studio" } else { name }.into(),
                Message::Back,
            ));
        }
        // With nothing before it, Back goes up to where this screen sits.
        let up: Option<String> = match self.page {
            // Release notes belong to Updates, where they are opened.
            Page::General if self.app_settings_page == AppSettingsPage::WhatsNew => {
                Some(AppSettingsPage::Updates.tab_title().into())
            }
            Page::General if self.support.report.is_some() => {
                Some(AppSettingsPage::Help.tab_title().into())
            }
            Page::General if self.app_settings_page != AppSettingsPage::Home => {
                Some(Page::General.nav_title().into())
            }
            Page::DesktopProfiles
                if self.profiles.package.is_some()
                    || self.profiles.mix.is_some()
                    || self.profiles.review_open() =>
            {
                Some(Page::DesktopProfiles.nav_title().into())
            }
            page => page.parent().map(|parent| parent.nav_title().into()),
        };
        match last {
            // A sidebar page reached from the sidebar starts afresh.
            Some(_) if up.is_none() && self.from_sidebar => None,
            Some(route) => Some((self.route_title(route), Message::Back)),
            None => up.map(|title| (title, Message::Back)),
        }
    }
    /// The destination Back names, or the parent when nothing came before.
    pub(super) fn back_title(&self) -> Option<String> {
        if !self.search_query.trim().is_empty() {
            return None;
        }
        match self.history.last() {
            Some(route) if route.search_open || !route.query.trim().is_empty() => {
                Some("Search results".into())
            }
            Some(route) => Some(self.route_title(route)),
            None if self.page == Page::DesktopProfiles && self.profiles.review_open() => {
                Some("Looks".into())
            }
            None => self.page.parent().map(|parent| parent.nav_title().into()),
        }
    }
    fn route_title(&self, route: &Route) -> String {
        match route.page {
            Page::WeatherEffects if route.glass_editor => "Widget glass".into(),
            Page::General if route.report.is_some() => "Support report".into(),
            Page::General => route.app.tab_title().into(),
            Page::DesktopDock => match route.bar {
                crate::desktop::panels::PanelKind::Dock => "Dock".into(),
                crate::desktop::panels::PanelKind::Panel => "Panel".into(),
            },
            page => page.nav_title().into(),
        }
    }
    pub(super) fn go_back(&mut self) -> Task<Message> {
        // Back completes a gesture just like leaving does.
        self.flush_edits();
        let Some(route) = self.history.pop() else {
            return match self.page.parent() {
                Some(parent) => {
                    self.quiet_navigation = true;
                    let task = self.handle(Message::Page(parent));
                    self.quiet_navigation = false;
                    task
                }
                // Release notes go back to Updates, where they are opened.
                None if self.page == Page::General
                    && self.app_settings_page == AppSettingsPage::WhatsNew =>
                {
                    self.app_settings_page = AppSettingsPage::Updates;
                    Task::none()
                }
                None if self.page == Page::General
                    && self.app_settings_page != AppSettingsPage::Home =>
                {
                    self.app_settings_page = AppSettingsPage::Home;
                    self.support.report = None;
                    Task::none()
                }
                None => Task::none(),
            };
        };
        // Page also schedules a scroll restoration. Give both operations the
        // same saved offset so unordered task completion cannot restore a newer one.
        self.page_scroll
            .insert(route.page.key().into(), route.scroll);
        self.quiet_navigation = true;
        let task = self.handle(Message::Page(route.page));
        self.quiet_navigation = false;
        self.rain.glass_editor = route.glass_editor;
        self.app_settings_page = route.app;
        self.object_tab = route.tab;
        self.from_sidebar = route.from_sidebar;
        self.arranging = route.arranging && self.canvas.is_some();
        self.support.report = route.report;
        if route.page == Page::DesktopProfiles {
            if let Some(selection) = route.setup_review {
                if self.profiles.selection() != &selection || !self.profiles.review_open() {
                    self.profiles
                        .update(super::profiles::Message::Select(selection));
                }
            } else {
                let _ = self.leave_review_to_browse();
            }
        }
        if route.display != self.placement.display
            && let Some(display) = route.display
        {
            self.select_monitor_preview(display);
        }
        if matches!(route.page, Page::DesktopDock | Page::DesktopPanel | Page::ActivityIsland)
            && route.bar != self.desktop.selected
        {
            let _ = self
                .desktop
                .update(super::desktop::Message::Select(route.bar));
        }
        self.search_query = route.query;
        self.search_open =
            self.collapsed_rail() && (route.search_open || !self.search_query.trim().is_empty());
        self.profiles.saved_collection = route.saved_collection;
        self.page_scroll
            .insert(route.page.key().into(), route.scroll);
        Task::batch([
            task,
            cosmic::iced::widget::scrollable::scroll_to(
                cosmic::widget::Id::new("settings-content"),
                cosmic::iced::widget::scrollable::AbsoluteOffset {
                    x: None,
                    y: Some(route.scroll),
                },
            ),
        ])
    }
    pub(super) fn focus_button(id: impl Into<cosmic::widget::Id>) -> Task<Message> {
        cosmic::widget::button::focus(id.into()).chain(cosmic::iced::runtime::task::effect(
            cosmic::iced::runtime::Action::widget(FocusReveal::default()),
        ))
    }

    pub(super) fn open_sidebar_item(&mut self, message: Message, key: &str) -> Task<Message> {
        let parent = self.sidebar_menu;
        let task = self.handle(message);
        let id = match parent {
            Some(root) if self.rail() => format!("nav-{}", root.key()),
            _ => format!("submenu-{key}"),
        };
        task.chain(Self::focus_button(id))
    }

    /// A root click always opens that root's stable landing, from the top.
    pub(super) fn open_root(&mut self, root: Page) -> Task<Message> {
        let same = self.page == root && !self.arranging;
        if root == Page::DesktopProfiles && self.page == root {
            let _ = self.leave_review_to_browse();
        }
        if root == Page::General
            && self.page == root
            && self.app_settings_page != AppSettingsPage::Home
        {
            self.remember_route();
        }
        if !same {
            self.page_scroll.remove(root.key());
        }
        let task = self.handle(Message::Page(root));
        self.from_sidebar = true;
        self.arranging = false;
        self.search_selected = None;
        if root == Page::General {
            self.app_settings_page = AppSettingsPage::Home;
            self.support.report = None;
        }
        if root == Page::DesktopProfiles {
            let _ = self.leave_review_to_browse();
            self.profiles.saved_collection = false;
        }
        self.page_scroll.remove(root.key());
        Task::batch([
            task,
            cosmic::iced::widget::scrollable::snap_to(
                cosmic::widget::Id::new("settings-content"),
                cosmic::iced::widget::scrollable::RelativeOffset {
                    x: None,
                    y: Some(0.),
                },
            ),
        ])
    }
    /// Says what leaving keeps, and parks the shared review engine.
    pub(super) fn note_leaving(&mut self, next: Page) {
        self.kept_note = None;
        if let Some(kind) = preview_kind(self.page)
            && preview_kind(next) != Some(kind)
        {
            let selection = self.profiles.selection().clone();
            if let Some(title) = self.profiles.park(kind) {
                use super::profiles::previews::PreviewKind;
                let target = match kind {
                    PreviewKind::Appearance => KeptTarget::Page(Page::AppearanceMenu),
                    PreviewKind::Theme => KeptTarget::Colors,
                    PreviewKind::Setup => KeptTarget::Setup(selection),
                    PreviewKind::Adaptive => KeptTarget::Adaptive,
                };
                self.kept_note = Some((format!("{title} kept. Not applied."), target));
            }
        }
        if self.page.edits_wallpaper() && self.wallpaper.dirty() {
            self.kept_note = Some((
                "Wallpaper preview kept. Not applied.".into(),
                KeptTarget::Wallpaper,
            ));
        }
        if self.canvas_visible() && self.canvas_dirty() {
            self.kept_note = Some((
                "Widget placement preview kept. Not applied.".into(),
                KeptTarget::Canvas,
            ));
        }
        if self.page == Page::Notes && self.tools.unsaved() {
            self.kept_note = Some(("Note kept. Not saved yet.".into(), KeptTarget::Note));
        }
        if self.page == Page::Builder && self.recipe_editor.dirty() {
            self.kept_note = Some((
                "Widget design preview kept. Not applied.".into(),
                KeptTarget::Page(Page::Builder),
            ));
        }
    }
    /// Leaves a setup review for the list. Back stays on the Setups screen.
    pub(super) fn leave_review_to_browse(&mut self) -> Task<Message> {
        use super::profiles::previews::PreviewKind;
        let selection = self.profiles.selection().clone();
        self.kept_note = self.profiles.park(PreviewKind::Setup).map(|title| {
            (
                format!("{title} kept. Not applied."),
                KeptTarget::Setup(selection),
            )
        });
        Task::none()
    }
    pub(super) fn resume_kept(&mut self, target: KeptTarget) -> Task<Message> {
        self.kept_note = None;
        match target {
            KeptTarget::Wallpaper => self.handle(Message::Page(Page::DesktopWallpaper)),
            KeptTarget::Colors => self.handle(Message::Page(Page::Themes)),
            KeptTarget::Adaptive => self.handle(Message::Page(Page::DesktopAutomation)),
            KeptTarget::Setup(selection) => {
                if self.page == Page::DesktopProfiles && self.profiles.selection() != &selection {
                    let _ = self.leave_review_to_browse();
                }
                let task = self.handle(Message::Page(Page::DesktopProfiles));
                if self.profiles.selection() != &selection {
                    self.profiles.resume_kept_selection(&selection);
                }
                task
            }
            KeptTarget::Canvas | KeptTarget::Placement => {
                let task = self.handle(Message::Page(Page::Overview));
                self.arranging = self.canvas.is_some();
                task
            }
            KeptTarget::Note => self.handle(Message::Page(Page::Notes)),
            KeptTarget::Page(page) => self.handle(Message::Page(page)),
            KeptTarget::SetupChoices => self.handle(Message::OpenWizard),
        }
    }
    /// Everything that is waiting. Leaving never applies or discards these.
    pub(super) fn kept_previews(&self) -> Vec<Kept> {
        use super::profiles::previews::PreviewKind;
        let mut items = Vec::new();
        let mut push = |title: &str, root, conflict, target| {
            items.push(Kept {
                title: title.into(),
                root,
                conflict,
                target,
            });
        };
        if self.wallpaper.dirty() {
            push(
                "Wallpaper",
                Page::Overview,
                self.wallpaper.effect_conflict(),
                KeptTarget::Wallpaper,
            );
        }
        if self.canvas_dirty() {
            push(
                "Widget placement",
                Page::Overview,
                false,
                KeptTarget::Canvas,
            );
        } else if self.placement.dirty() {
            push(
                "Widget placement",
                Page::Overview,
                false,
                KeptTarget::Placement,
            );
        }
        if self.tools.unsaved() {
            push("Unsaved note", Page::Overview, false, KeptTarget::Note);
        }
        if self.recipe_editor.dirty() {
            push(
                "Widget design",
                Page::Overview,
                false,
                KeptTarget::Page(Page::Builder),
            );
        }
        // The review on screen counts too, so the list does not jump on leaving.
        if preview_kind(self.page).is_some() && self.profiles.keeps_intent(self.profiles.owner()) {
            let (title, root, target) = match self.profiles.owner() {
                PreviewKind::Appearance => (
                    "Appearance",
                    Page::AppearanceMenu,
                    KeptTarget::Page(Page::AppearanceMenu),
                ),
                PreviewKind::Theme => ("Theme", Page::Themes, KeptTarget::Colors),
                PreviewKind::Setup => (
                    self.profiles.profile().map_or("Look", |p| p.name.as_str()),
                    Page::DesktopProfiles,
                    KeptTarget::Setup(self.profiles.selection().clone()),
                ),
                PreviewKind::Adaptive => {
                    ("Adaptive look", Page::DesktopProfiles, KeptTarget::Adaptive)
                }
            };
            push(title, root, !self.profiles.conflicts().is_empty(), target);
        }
        for parked in self.profiles.parked() {
            let (title, root, target) = match parked.kind {
                PreviewKind::Appearance => (
                    "Appearance",
                    Page::AppearanceMenu,
                    KeptTarget::Page(Page::AppearanceMenu),
                ),
                PreviewKind::Theme => ("Theme", Page::Themes, KeptTarget::Colors),
                PreviewKind::Setup => (
                    parked.title.as_str(),
                    Page::DesktopProfiles,
                    KeptTarget::Setup(parked.selection().clone()),
                ),
                PreviewKind::Adaptive => {
                    ("Adaptive look", Page::DesktopProfiles, KeptTarget::Adaptive)
                }
            };
            push(title, root, parked.conflicted(), target);
        }
        if self.setup_kept {
            push(
                "Setup choices",
                Page::General,
                false,
                KeptTarget::SetupChoices,
            );
        }
        if self.system_appearance.dirty() {
            push(
                "Colors & typography",
                Page::Themes,
                false,
                KeptTarget::Page(Page::DesktopAppearance),
            );
        }
        if self.automation.dirty() {
            push(
                Page::DesktopAutomation.title(),
                Page::DesktopProfiles,
                false,
                KeptTarget::Page(Page::DesktopAutomation),
            );
        }
        if self.window_rules.dirty() {
            push(
                Page::DesktopWindowRules.title(),
                Page::Overview,
                false,
                KeptTarget::Page(Page::DesktopWindowRules),
            );
        }
        if self.shortcuts.dirty() {
            push(
                "Shortcuts",
                Page::Overview,
                false,
                KeptTarget::Page(Page::DesktopShortcuts),
            );
        }
        if self.desktop.dirty() {
            push(
                "Dock and panel",
                Page::Overview,
                false,
                KeptTarget::Page(Page::DesktopDock),
            );
        }
        if self.desktop_icons.dirty() {
            push(
                Page::DesktopIcons.title(),
                Page::Overview,
                false,
                KeptTarget::Page(Page::DesktopIcons),
            );
        }
        if self.windows.dirty() || self.workspaces.dirty() {
            push(
                "Windows and workspaces",
                Page::Overview,
                false,
                KeptTarget::Page(Page::DesktopWindows),
            );
        }
        items
    }
    /// The one Undo this screen offers. Ctrl+Z and the button both use it.
    pub(super) fn undo_target(&self) -> UndoTarget {
        if self.page == Page::Notes && self.object_tab == ObjectTab::Content {
            return UndoTarget::Note;
        }
        if self.page == Page::Builder {
            return UndoTarget::Preview(
                self.recipe_editor
                    .can_undo_step()
                    .then_some("widget design edit"),
            );
        }
        if self.page.edits_wallpaper() && self.wallpaper.preview_open() {
            return UndoTarget::Preview(self.wallpaper.can_undo_step().then_some("wallpaper edit"));
        }
        if self.page.look_editor()
            && let Some(draft) = &self.profiles.studio
        {
            return UndoTarget::Preview(draft.can_undo().then_some("look edit"));
        }
        if preview_kind(self.page).is_some() && self.profiles.review_open() {
            return UndoTarget::Preview(self.profiles.step_label());
        }
        if self.canvas_visible() {
            return UndoTarget::Canvas;
        }
        // Item edits waiting to apply are the latest change: Undo puts the
        // items back without writing anything.
        if self.page.edits_bars() && self.desktop.items_held() {
            return UndoTarget::Preview(Some("item change"));
        }
        match &self.last_desktop_change {
            Some((_, label, id)) => UndoTarget::Desktop(id.clone(), label.clone()),
            None => UndoTarget::None,
        }
    }
    pub(super) fn undo_preview_step(&mut self) -> Task<Message> {
        if self.page.look_editor() && self.profiles.studio.is_some() {
            return self.update_profiles(super::profiles::Message::Studio(
                super::profiles::studio::Edit::Undo,
            ));
        }
        if self.page.edits_bars() && self.desktop.items_held() {
            self.desktop.update(super::desktop::Message::Discard);
            self.status = "Undid the item change".into();
            self.error = false;
            return Task::none();
        }
        if self.page == Page::Builder {
            self.assisted.status = None;
            self.status = if self.recipe_editor.undo_step() {
                "Widget design edit undone"
            } else {
                "Nothing to undo in this widget design"
            }
            .into();
            self.error = false;
            self.checkpoint_session_drafts();
            return Task::none();
        }
        if self.page.edits_wallpaper() {
            match self.wallpaper.undo_step() {
                Ok(true) => {
                    self.rain.clear();
                    self.status = "Undid a preview change".into();
                    self.error = false;
                }
                Ok(false) => {
                    self.status = "Nothing to undo in this preview".into();
                    self.error = false;
                }
                Err(error) => self.failed(error),
            }
            self.checkpoint_session_drafts();
            return self.media_tasks();
        }
        if preview_kind(self.page).is_some() {
            self.status = if self.profiles.undo_step() {
                "Undid a preview change"
            } else {
                "Nothing to undo in this preview"
            }
            .into();
            self.error = false;
            self.checkpoint_session_drafts();
            return self.media_tasks();
        }
        Task::none()
    }
    /// Position shares the landing's placement editor, right here in this tab.
    pub(super) fn open_position(&mut self, widget: crate::drawer::Widget) -> Task<Message> {
        self.object_tab = ObjectTab::Position;
        let start = self.update_canvas(super::canvas::Message::Start);
        // Selecting comes after the editor opens; the listener is admitted then.
        let selection =
            self.update_placement(super::placement::Message::Select(widget.key().into()));
        Task::batch([start, selection])
    }
    pub(super) fn select_object_tab(&mut self, tab: ObjectTab) -> Task<Message> {
        let Some(widget) = widget_of(self.page) else {
            self.object_tab = tab;
            return Task::none();
        };
        if self.object_tab == tab {
            return Task::none();
        }
        if tab == ObjectTab::Position {
            let combined = self.config.glance.enabled
                && matches!(
                    widget,
                    crate::drawer::Widget::Clock
                        | crate::drawer::Widget::Weather
                        | crate::drawer::Widget::Calendar
                );
            let selected = if combined {
                crate::drawer::Widget::Glance
            } else {
                widget
            };
            return self.open_position(selected);
        }
        // Leaving the tab keeps the placement draft; only a gesture stops.
        self.placement.leave();
        self.object_tab = tab;
        cosmic::iced::widget::scrollable::snap_to(
            cosmic::widget::Id::new("settings-content"),
            cosmic::iced::widget::scrollable::RelativeOffset {
                x: None,
                y: Some(0.),
            },
        )
    }
}
