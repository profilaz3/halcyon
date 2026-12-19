//! Curated desktop setups, each with a distinct purpose and widget composition.
//! Stable IDs keep existing schedules working. Selecting is read-only; Apply
//! uses the same scoped plan and Undo as saved setups. Widget layout is an
//! explicit replacement, while notes, accounts, folders, display assignments,
//! applets and timer state remain the user's. Missing resources degrade locally.
use super::format::{Profile, import};
use super::themes;
use crate::desktop_theme::Family;
use dock_islands_core::{Arrangement, Placement, Section, Separate, Settings, Together};
use serde_json::{Value, json};

/// A built-in profile: stable ID, short description and the record.
#[derive(Clone, Debug, PartialEq)]
pub struct Preset {
    pub id: &'static str,
    pub description: &'static str,
    pub profile: Profile,
}

/// The quick switch, listed apart from the starter looks.
pub const CLEAN: &str = "presentation";

/// Earlier releases' presets, kept for schedules that still name them.
const RENAMED: [(&str, &str); 4] = [
    ("minimal", "focus"),
    ("glass", "evening"),
    ("workbench", "halcyon"),
    // Moss became Tidal once both showed the time and weather together.
    ("moss", "tidal"),
];

/// A coordinated appearance paired with a useful desktop composition.
struct Look {
    id: &'static str,
    name: &'static str,
    description: &'static str,
    family: Family,
    /// The bundled wallpaper (`wallpaper::BUNDLED`).
    wallpaper: &'static str,
    /// The widget palette nearest the wallpaper.
    palette: &'static str,
    /// The wallpaper's own accent, as the automatic colors pick it. It
    /// seeds the COSMIC, widget, dock and panel colors until the running
    /// cards keep them following the wallpaper.
    seed: [u8; 3],
    light: bool,
}

/// Corner radius COSMIC rounds into a pill at any bar size.
const PILL: u32 = crate::desktop::panels::MAX_RADIUS;

const LOOKS: [Look; 12] = [
    Look {
        id: "halcyon",
        name: "Everyday",
        description: "The time and weather together, your system and music on the right.",
        family: Family::Frosted,
        wallpaper: "halcyon-night",
        palette: "ocean",
        seed: [0x9b, 0xae, 0xee],
        light: false,
    },
    Look {
        id: "calm",
        name: "Slow morning",
        description: "The time, the weather, and a little space to collect your thoughts.",
        family: Family::Soft,
        wallpaper: "halcyon-calm",
        palette: "teal",
        seed: [0x6a, 0xc2, 0xc6],
        light: false,
    },
    Look {
        id: "evening",
        name: "After hours",
        description: "A quiet clock and your music, for leaving the workday behind.",
        family: Family::Soft,
        wallpaper: "halcyon-evening",
        palette: "lavender",
        seed: [0xb2, 0xa4, 0xf3],
        light: false,
    },
    Look {
        id: "focus",
        name: "Deep work",
        description: "One timer, a quiet clock, and room for the task in front of you.",
        family: Family::Bare,
        wallpaper: "halcyon-focus",
        palette: "graphite",
        seed: [0x8d, 0xb4, 0xe7],
        light: false,
    },
    Look {
        id: "paper",
        name: "Writing desk",
        description: "A warm, light desktop with a notebook always within reach.",
        family: Family::Paper,
        wallpaper: "halcyon-paper",
        palette: "amber",
        seed: [0xd5, 0xa7, 0x76],
        light: true,
    },
    Look {
        id: "rose",
        name: "Studio",
        description: "Ideas on the left. Projects and system activity on the right.",
        family: Family::Glass,
        wallpaper: "halcyon-rose",
        palette: "rose",
        seed: [0xf1, 0x92, 0x95],
        light: false,
    },
    Look {
        id: "tidal",
        name: "Tidal",
        description: "The time and weather together, music along the edge, and open space.",
        family: Family::Soft,
        // Its own picture and palette, so it no longer repeats Slow morning.
        wallpaper: "teal",
        palette: "ocean",
        seed: [0x6c, 0xc0, 0xd0],
        light: false,
    },
    Look {
        // Named Paper before: the style and a shifting look have that name.
        // Its own picture and palette, so it no longer repeats Writing desk.
        id: "paper-studio",
        name: "Sketchbook",
        description: "An analog clock, a notebook and a focus timer on dusky rose.",
        family: Family::Paper,
        wallpaper: "rose",
        palette: "rose",
        seed: [0xd8, 0x9c, 0xc0],
        light: true,
    },
    Look {
        id: "carbon",
        name: "Carbon",
        description: "A compact clock, system readings and projects with fine outlines.",
        family: Family::Outline,
        wallpaper: "graphite",
        palette: "graphite",
        seed: [0xa4, 0xc1, 0xdf],
        light: false,
    },
    Look {
        id: "rain",
        name: "Rainy evening",
        description: "Rain on the glass, the time and weather, and music for staying in.",
        family: Family::Glass,
        wallpaper: "halcyon-rain",
        palette: "ocean",
        seed: [0xf0, 0xc0, 0x6a],
        light: false,
    },
    Look {
        id: "snow",
        name: "First snow",
        description: "Snow falling past the time, the weather and your day ahead.",
        family: Family::Frosted,
        wallpaper: "halcyon-snow",
        palette: "lavender",
        seed: [0x9f, 0xa8, 0xf0],
        light: false,
    },
    Look {
        id: "fog",
        name: "Morning fog",
        description: "Mist over the hills, the time and weather, and a notebook.",
        family: Family::Soft,
        wallpaper: "halcyon-fog",
        palette: "amber",
        seed: [0xe8, 0xc8, 0x8c],
        light: false,
    },
];

/// The wallpaper effect a weather setup turns on. Every other built-in
/// setup turns the effect off (see `fitted`), so switching away from rain
/// does not leave it falling on another picture.
pub fn atmosphere(id: &str) -> Option<Value> {
    Some(match id {
        "rain" => json!({"enabled": true, "effect": "rain", "intensity": 50, "trails": 45,
            "size": 32, "speed": 45, "wind": -6, "mist": 22, "refraction": 60}),
        "snow" => json!({"enabled": true, "effect": "snow",
            "snow": {"density": 50, "size": 30, "speed": 25, "wind": 8, "opacity": 80}}),
        "fog" => json!({"enabled": true, "effect": "fog",
            "fog": {"opacity": 35, "height": 45, "speed": 15, "wind": 12, "color": "warm"}}),
        _ => return None,
    })
}

/// Setups that bring the Activity island onto a top panel when it is
/// installed and missing. Nothing else on the panel moves.
fn with_activity(id: &str) -> bool {
    matches!(id, "halcyon" | "rain" | "snow" | "fog")
}

/// The rest of a look beyond colors and widgets: type, icons, corners,
/// window spacing and frames, and desktop icons. Only fonts and icon themes
/// that ship with a default COSMIC install (Open Sans, Fira Sans, Noto Sans
/// Mono; the Cosmic and Pop icons), so a look never needs a download. When
/// one is missing anyway, the plan keeps the current one and says so.
struct Finish {
    font: &'static str,
    icons: &'static str,
    /// The app icon shape and accent folders, for looks drawn around them;
    /// `None` leaves the desktop's as they are.
    icon_shape: Option<super::IconShape>,
    folder_tint: Option<bool>,
    corners: cosmic::cosmic_theme::Roundness,
    /// Window gaps `(outer, inner)` in pixels.
    gaps: (u32, u32),
    /// The active window's outline in pixels; 0 hides it.
    outline: u32,
    /// Minimize and maximize buttons on window title bars.
    buttons: bool,
    /// Desktop icon size and spacing in percent.
    icon_size: u16,
    icon_spacing: u16,
    drives: bool,
    trash: bool,
}

fn finish(id: &str) -> Finish {
    use cosmic::cosmic_theme::Roundness::{Round, SlightlyRound, Square};
    let (font, icons, corners, gaps, outline, buttons) = match id {
        "halcyon" => ("Open Sans", "Cosmic", Round, (0, 8), 3, true),
        "calm" => ("Fira Sans", "Pop", Round, (4, 12), 2, true),
        "evening" => ("Open Sans", "Cosmic", Round, (8, 14), 0, true),
        "focus" => ("Fira Sans", "Cosmic", SlightlyRound, (0, 4), 2, false),
        "paper" => ("Open Sans", "Pop", SlightlyRound, (8, 12), 1, true),
        "rose" => ("Fira Sans", "Pop", Round, (4, 10), 3, true),
        "tidal" => ("Open Sans", "Cosmic", Round, (12, 16), 2, true),
        "paper-studio" => ("Fira Sans", "Pop", SlightlyRound, (6, 10), 1, true),
        "carbon" => ("Fira Sans", "Cosmic", Square, (0, 2), 1, true),
        "rain" => ("Open Sans", "Cosmic", Round, (8, 12), 2, false),
        "snow" => ("Open Sans", "Pop", Round, (6, 12), 2, true),
        _ => ("Fira Sans", "Pop", SlightlyRound, (8, 14), 1, true),
    };
    // App icon shapes and accent folders suit the soft, colorful looks; the
    // rest leave the desktop's icons as they are. Built on Cosmic or Pop,
    // they need nothing downloaded.
    let (icon_shape, folder_tint) = {
        use super::IconShape::{Circle, Rounded, Squircle};
        match id {
            "halcyon" => (Some(Squircle), Some(true)),
            "calm" | "tidal" => (Some(Circle), Some(true)),
            "rose" => (Some(Squircle), Some(true)),
            "carbon" => (Some(Rounded), Some(false)),
            _ => (None, None),
        }
    };
    // Desktop icons: the Desktop folder stays as people set it (those are
    // their files); a look only sizes the grid and shows or hides the
    // drives and the trash.
    let (icon_size, icon_spacing, drives, trash) = match id {
        "carbon" => (75, 75, true, true),
        "rose" => (100, 100, true, true),
        "paper" | "paper-studio" => (125, 125, false, true),
        "focus" | "evening" | "rain" | "fog" => (100, 125, false, false),
        "tidal" => (100, 150, false, true),
        _ => (100, 100, false, true),
    };
    Finish {
        font,
        icons,
        icon_shape,
        folder_tint,
        corners,
        gaps,
        outline,
        buttons,
        icon_size,
        icon_spacing,
        drives,
        trash,
    }
}

/// Applies `finish` to an imported curated look.
fn finish_profile(id: &str, profile: &mut Profile) {
    use super::format::{Corners, DesktopIconsLook, WindowsBehaviorLook};
    let finish = finish(id);
    if let Some(appearance) = profile.appearance.as_mut() {
        let mut font = cosmic::config::CosmicTk::default().interface_font;
        font.family = finish.font.into();
        appearance.interface_font = Some(font);
        appearance.icon_theme = Some(finish.icons.into());
        appearance.icon_shape = finish.icon_shape;
        appearance.folder_tint = finish.folder_tint;
        if appearance.has_icon_style() {
            profile.version = profile.version.max(super::format::VERSION_22);
        }
        for variant in [appearance.light.as_mut(), appearance.dark.as_mut()]
            .into_iter()
            .flatten()
        {
            variant.corners = Some(Corners::Preset(finish.corners));
            variant.gaps = Some(finish.gaps);
            variant.outline_width = Some(finish.outline);
        }
    }
    profile.windows = Some(WindowsBehaviorLook {
        active_hint: Some(finish.outline > 0),
        show_minimize: Some(finish.buttons),
        show_maximize: Some(finish.buttons),
        ..Default::default()
    });
    profile.desktop_icons = Some(DesktopIconsLook {
        icon_size: Some(finish.icon_size),
        spacing: Some(finish.icon_spacing),
        show_drives: Some(finish.drives),
        show_trash: Some(finish.trash),
        ..Default::default()
    });
}

/// Deep-merges `patch` into `base`; objects merge, everything else replaces.
fn merge(base: &mut Value, patch: Value) {
    match (base, patch) {
        (Value::Object(base), Value::Object(patch)) => {
            for (key, value) in patch {
                merge(base.entry(key).or_insert(Value::Null), value);
            }
        }
        (base, patch) => *base = patch,
    }
}

fn record(look: &Look) -> Value {
    // The family's own record is what Colors & theme applies: widget style,
    // dock and panel bars, and COSMIC colors from the seed.
    let mut base = themes::record(look.family);
    base.appearance_only = false;
    base.appearance = Some(themes::appearance(look.family, Some(look.seed)));
    let mut value = serde_json::to_value(base).expect("profiles serialize");
    // Keep applets and physical outputs; vary the bar treatment and whether
    // the dock steps aside. The panel remains available in every setup.
    let bar = json!({"background": crate::desktop::panels::Background::ThemeDefault,
        "floating": !look.light, "margin": if look.light { 0 } else { 6 },
        "border_radius": if look.light { 12 } else { PILL }});
    let islands = islands_composition(look.id).expect("curated setup");
    merge(
        &mut value,
        json!({
            "name": look.name,
            "appearance": {"mode": if look.light { "light" } else { "dark" }},
            "widget_style": {"theme": look.palette,
                // Ink for text on the picture: only Paper's picture is
                // light (a light look may sit on a dark one).
                "appearance": {"accent": look.seed, "wallpaper_colors": true,
                    "wallpaper_light": crate::desktop::wallpaper::bundled_light(look.wallpaper)},
                // A see-through At a glance (on a panel over a light
                // wallpaper, where light text wouldn't read), and a system
                // monitor that shows only what every computer has.
                "glance": {"style": if look.light { "panel" } else { "transparent" },
                    "own_background": true, "density": "comfortable"},
                "devbox": {"cpu": true, "gpu": true, "memory": true, "disk": true,
                    "network": true, "uptime": true, "swap": false, "services": false}},
            "wallpaper": {"background": {"source": {"bundled": look.wallpaper}, "fit": "fill"}},
            "widget_layout": composition(look.id),
            "dock": bar.clone(),
            "panel": bar,
        }),
    );
    merge(
        &mut value["panel"],
        json!({"spacing": 6, "padding": 2, "floating": true, "margin": if look.light { 8 } else { 6 },
            "islands": serde_json::to_value(islands).expect("islands serialize")}),
    );
    merge(
        &mut value["dock"],
        json!({"autohide":
        if matches!(look.id, "focus" | "evening" | "rain" | "snow" | "fog") { "Always" } else { "Never" }}),
    );
    // New looks state their Clock choices explicitly. Legacy IDs retain their
    // original records so saved schedules do not acquire a different face.
    let clock = match look.id {
        "tidal" => Some(json!({"face":"digital","surface":"none","scale":150,
            "alignment":"left","center_vertically":true,"weight":"light","italic":false})),
        "paper-studio" => Some(json!({"face":"analog","surface":"panel","scale":100,
            "alignment":"center","center_vertically":true,"weight":"normal","italic":false})),
        "carbon" => Some(json!({"face":"digital","surface":"none","scale":90,
            "alignment":"left","center_vertically":true,"weight":"normal","italic":false})),
        _ => None,
    };
    if let Some(clock) = clock {
        value["version"] = super::format::VERSION_9.into();
        merge(
            &mut value["widget_style"],
            json!({"clock":clock,"clock_font":null,"appearance":{"color_policy":"wallpaper"}}),
        );
    }
    if let Some(rain) = atmosphere(look.id) {
        value["version"] = super::format::VERSION_19.into();
        value["widget_style"]["rain"] = rain;
        if look.id == "rain" {
            // Drops run behind every card and bar, so cards are nearly bare
            // glass with a hint of the accent. Bars stop at the most
            // see-through the panel accepts.
            let glass = |opacity: u8| json!({"kind": "clear", "opacity": opacity, "tint": 20});
            let bars = glass(dock_islands_core::material::BAR_MIN_OPACITY);
            value["widget_style"]["materials"] =
                json!({"widgets": glass(25), "dock": bars, "panel": bars});
        }
        merge(
            &mut value["widget_style"],
            json!({"appearance":{"color_policy":"wallpaper"}}),
        );
    }
    value
}

/// Portable group placement: moves no applet between groups and contains no
/// connector names. Every recipe has an explicit, non-default arrangement;
/// the planner can distinguish it from a style that preserves placement.
pub fn islands_composition(id: &str) -> Option<Settings> {
    use Section::{Center, End, Start};
    let (placement, gap, together, separate) = match id {
        "halcyon" | "snow" => (
            Placement::Separate,
            18,
            Together::default(),
            Separate {
                positions: [500, 5000, 9500],
                ..Default::default()
            },
        ),
        "focus" | "tidal" | "rain" => (
            Placement::Together,
            10,
            Together {
                order: [Center, Start, End],
                position: 5000,
            },
            Separate::default(),
        ),
        "paper" | "paper-studio" => (
            Placement::Separate,
            24,
            Together::default(),
            Separate {
                positions: [1800, 5000, 8200],
                ..Default::default()
            },
        ),
        "rose" | "carbon" => (
            Placement::Separate,
            16,
            Together::default(),
            Separate {
                positions: [500, 2000, 9500],
                ..Default::default()
            },
        ),
        "calm" | "fog" => (
            Placement::Together,
            28,
            Together {
                position: 5500,
                ..Default::default()
            },
            Separate::default(),
        ),
        "evening" => (
            Placement::Together,
            12,
            Together {
                position: 9500,
                ..Default::default()
            },
            Separate::default(),
        ),
        _ => return None,
    };
    Some(Settings {
        enabled: true,
        placement,
        gap,
        default_layout: Arrangement { together, separate },
        ..Default::default()
    })
}

pub fn islands_description(id: &str) -> Option<&'static str> {
    Some(match id {
        "halcyon" | "snow" => "Three islands, balanced across the panel",
        "focus" | "tidal" | "rain" => "A compact group in the center",
        "paper" | "paper-studio" => "Three inset islands with soft square corners",
        "rose" | "carbon" => "Two islands to the left, one to the right",
        "calm" | "fog" => "A relaxed center group with room between islands",
        "evening" => "A small group tucked to the right",
        _ => return None,
    })
}

/// No content or account fields: switching the visible tools never erases data.
fn composition(id: &str) -> Value {
    // The time and weather are always one At a glance card, never two.
    let (widgets, glance, weather, notes, music, focus, positions) = match id {
        "tidal" => (
            json!([]),
            true,
            true,
            false,
            true,
            false,
            json!({"glance":[0.04,0.09],"music":[0.96,0.87]}),
        ),
        "rain" => (
            json!([]),
            true,
            true,
            false,
            true,
            false,
            json!({"glance":[0.035,0.09],"music":[0.97,0.88]}),
        ),
        "snow" => (
            json!([]),
            true,
            true,
            false,
            true,
            false,
            json!({"glance":[0.035,0.09],"music":[0.97,0.88]}),
        ),
        "fog" => (
            json!([]),
            true,
            true,
            true,
            false,
            false,
            json!({"glance":[0.035,0.09],"notes":[0.95,0.3]}),
        ),
        "paper-studio" => (
            json!(["clock"]),
            false,
            false,
            true,
            false,
            true,
            json!({"clock":[0.05,0.1],"notes":[0.93,0.18],"focus":[0.93,0.87]}),
        ),
        "carbon" => (
            json!(["clock", "devbox", "projects"]),
            false,
            false,
            false,
            false,
            false,
            json!({"clock":[0.04,0.08],"devbox":[0.96,0.1],"projects":[0.96,0.9]}),
        ),
        "halcyon" => (
            json!(["devbox"]),
            true,
            true,
            false,
            true,
            false,
            json!({"glance":[0.035,0.09],"devbox":[0.97,0.1],"music":[0.97,0.88]}),
        ),
        "calm" => (
            json!([]),
            true,
            true,
            true,
            false,
            false,
            json!({"glance":[0.06,0.12],"notes":[0.92,0.58]}),
        ),
        "evening" => (
            json!(["clock"]),
            false,
            false,
            false,
            true,
            false,
            json!({"clock":[0.07,0.1],"music":[0.92,0.82]}),
        ),
        "focus" => (
            json!(["clock"]),
            false,
            false,
            false,
            false,
            true,
            json!({"clock":[0.06,0.12],"focus":[0.93,0.75]}),
        ),
        "paper" => (
            json!(["clock"]),
            false,
            false,
            true,
            false,
            false,
            json!({"clock":[0.05,0.1],"notes":[0.92,0.35]}),
        ),
        "rose" => (
            json!(["devbox", "projects"]),
            false,
            false,
            true,
            false,
            false,
            json!({"notes":[0.04,0.55],"devbox":[0.97,0.1],"projects":[0.97,0.92]}),
        ),
        _ => unreachable!("known curated setup"),
    };
    // At a glance hides the separate clock, weather and calendar while it is
    // on. They stay selected underneath, so turning it off brings them back
    // instead of leaving no time on the desktop.
    let mut widgets = widgets;
    if glance {
        let list = widgets.as_array_mut().expect("widget list");
        for (key, shown) in [
            ("clock", true),
            ("weather", weather),
            ("calendar", id == "snow"),
        ] {
            if shown && !list.iter().any(|v| v == key) {
                list.push(key.into());
            }
        }
    }
    let mut value = json!({"enabled_widgets": widgets, "widget_positions": positions,
        "glance": {"enabled":glance,"initialized":true,"show_clock":true,
            "show_weather":weather,"show_calendar":id == "snow"},
        "notes":{"enabled":notes},"music":{"enabled":music},"focus":{"enabled":focus}});
    if id == "paper-studio" {
        value["widget_sizes"] = json!({"clock":[320,340]});
    }
    value
}

/// What a starter look changes beyond the wallpaper, in one line:
/// “Mode: Dark · Accent: Teal (all COSMIC apps)”. None for anything else.
pub fn colors_line(id: &str) -> Option<String> {
    let look = LOOKS.iter().find(|look| look.id == id)?;
    Some(format!(
        "Mode: {} · Accent: {} (all COSMIC apps)",
        if look.light { "Light" } else { "Dark" },
        accent_name(look.seed)
    ))
}

/// A plain color name for an accent, from its hue.
fn accent_name([r, g, b]: [u8; 3]) -> &'static str {
    let [r, g, b] = [r, g, b].map(|c| f32::from(c) / 255.);
    let max = r.max(g).max(b);
    let range = max - r.min(g).min(b);
    if max == 0. || range / max < 0.15 {
        return "Gray";
    }
    let hue = if max == r {
        60. * ((g - b) / range)
    } else if max == g {
        60. * ((b - r) / range + 2.)
    } else {
        60. * ((r - g) / range + 4.)
    }
    .rem_euclid(360.);
    match hue {
        h if h < 15. => "Rose",
        h if h < 45. => "Amber",
        h if h < 70. => "Yellow",
        h if h < 160. => "Green",
        h if h < 195. => "Teal",
        h if h < 240. => "Blue",
        h if h < 290. => "Purple",
        h if h < 345. => "Pink",
        _ => "Rose",
    }
}

/// Short, purpose-led labels for the setup browser; stable IDs are internal.
pub fn occasion(id: &str) -> &'static str {
    match id {
        "halcyon-wing" => "Crystal & lilac",
        "sunwake" => "Apricot & coral",
        "folio" => "Paper & olive",
        "b-side" => "Smoke & ruby",
        "treeline" => "Pine & mint",
        "eclipse" => "Ice & midnight",
        "blue-orbit" => "Crystal & cobalt",
        "rose-silk" => "Frost & rose",
        "inkstone" => "Smoke & silver",
        "lemon-coast" => "Porcelain & sea",
        "racing-orange" => "Graphite & orange",
        "tidal-jade" => "Frosted sea glass",
        "dune-paper" => "Paper & copper",
        "violet-hour" => "Prism & lilac",
        "tidal" => "Open space",
        "paper-studio" => "A light workspace",
        "rain" => "Stay in while it rains",
        "snow" => "A quiet winter evening",
        "fog" => "A slow, misty start",
        "carbon" => "System at a glance",
        "ridge" => "A big clock and a quiet view",
        "spine" => "A panel down the side",
        "halcyon" => "A little of everything",
        "calm" => "Start gently",
        "focus" => "Make room to concentrate",
        "paper" => "Think on paper",
        "rose" => "Build something",
        "evening" => "Switch off from work",
        CLEAN => "Just your wallpaper",
        _ => built_in_looks()
            .iter()
            .find(|look| look.id == id)
            .map_or("Your desktop, your way", |look| look.description),
    }
}

fn clean_desktop() -> Profile {
    let mut layout = json!({
        "enabled_widgets": [],
        "glance": {"enabled":false, "show_weather":false, "show_calendar":false}
    });
    for tool in crate::drawer::Widget::TOOLS {
        layout[tool.key()] = json!({"enabled": false});
    }
    let record = json!({
        "format": "desktop-cards-profile", "version": super::format::VERSION,
        "name": "Clean desktop", "dock": {"autohide": "Always"},
        "widget_layout": layout
    });
    import(record.to_string().as_bytes()).expect("built-in presets are valid")
}

/// The earlier "halcyon" ID belongs to Everyday and stays stable for saved setups.
pub const SIGNATURE: &str = "halcyon-wing";

/// Coordinated looks on Home, in display order. All keep the existing layout.
pub const STARTER_THEMES: [&str; 14] = [
    SIGNATURE,
    "sunwake",
    "folio",
    "b-side",
    "treeline",
    "eclipse",
    "blue-orbit",
    "rose-silk",
    "inkstone",
    "lemon-coast",
    "racing-orange",
    "tidal-jade",
    "dune-paper",
    "violet-hour",
];

/// The built-in presets in display order: the starter looks, then the
/// quick switch. Pure data: no files are read.
pub fn presets() -> Vec<Preset> {
    starter_presets().to_vec()
}

fn starter_presets() -> &'static [Preset] {
    static PRESETS: std::sync::OnceLock<Vec<Preset>> = std::sync::OnceLock::new();
    PRESETS.get_or_init(|| {
        LOOKS
            .iter()
            .map(|look| {
                let mut profile = import(record(look).to_string().as_bytes())
                    .expect("built-in presets are valid");
                if with_activity(look.id)
                    && let Some(panel) = profile.panel.as_mut()
                {
                    panel.include_applets = vec![crate::activity_island::APPLET_ID];
                }
                finish_profile(look.id, &mut profile);
                Preset {
                    id: look.id,
                    description: look.description,
                    profile,
                }
            })
            .chain(std::iter::once(Preset {
                id: CLEAN,
                description: "Hide all widgets and let the dock hide. Handy for screen sharing.",
                profile: clean_desktop(),
            }))
            .collect()
    })
}

/// Additional studio layouts do not change the first-run wizard's choices.
pub fn studio_presets() -> Vec<Preset> {
    presets()
        .into_iter()
        .chain([spine(), ridge()])
        .chain(built_in_looks().iter().cloned())
        .collect()
}

pub(super) mod resources {
    // `FILES`: every `resources/looks/<id>.json`, embedded by build.rs.
    include!(concat!(env!("OUT_DIR"), "/built_in_looks.rs"));
}

/// A handcrafted look shipped as `resources/looks/<id>.json`: its ID (the
/// file name) and the parsed record, or why it can't be used.
pub fn parse_built_in(id: &str, text: &str) -> Result<Profile, String> {
    let profile = import(text.as_bytes()).map_err(|error| format!("{id}: {error}"))?;
    if CODE_IDS.contains(&id) || RENAMED.iter().any(|(old, _)| *old == id) {
        return Err(format!("{id}: this ID belongs to a code look"));
    }
    if id.starts_with("adaptive-") {
        return Err(format!("{id}: adaptive- IDs are reserved"));
    }
    if super::built_in::personal_member(&profile).is_some() {
        return Err(format!("{id}: a built-in look can't carry personal data"));
    }
    Ok(profile)
}

/// IDs the code presets own, which a data file may never take.
const CODE_IDS: [&str; 16] = [
    "halcyon",
    "calm",
    "evening",
    "focus",
    "paper",
    "rose",
    "tidal",
    "paper-studio",
    "carbon",
    "rain",
    "snow",
    "fog",
    CLEAN,
    "ridge",
    "spine",
    "adaptive",
];

/// The looks shipped as data files, parsed once. A file that doesn't parse
/// is left out (the tests refuse it before release).
pub fn built_in_looks() -> &'static [Preset] {
    static LOOKS: std::sync::OnceLock<Vec<Preset>> = std::sync::OnceLock::new();
    LOOKS.get_or_init(|| {
        resources::FILES
            .iter()
            .filter_map(|(id, text)| {
                let profile = parse_built_in(id, text).ok()?;
                // Parsed once for the life of the app: the description
                // lives as long as the ID does.
                let description: &'static str = Box::leak(
                    profile
                        .description
                        .clone()
                        .unwrap_or_default()
                        .into_boxed_str(),
                );
                Some(Preset {
                    id,
                    description,
                    profile,
                })
            })
            .collect()
    })
}

/// The embedded data file of built-in look `id`, as shipped.
pub fn built_in_file(id: &str) -> Option<&'static str> {
    resources::FILES
        .iter()
        .find(|(known, _)| *known == id)
        .map(|(_, text)| *text)
}
fn ridge() -> Preset {
    let mut profile = presets()
        .into_iter()
        .find(|p| p.id == "tidal")
        .unwrap()
        .profile;
    profile.version = super::format::VERSION_11;
    profile.name = "Ridge".into();
    // Ridge leaves the desktop's icon shape and folders as they are.
    if let Some(appearance) = profile.appearance.as_mut() {
        appearance.icon_shape = None;
        appearance.folder_tint = None;
    }
    profile
        .wallpaper
        .as_mut()
        .unwrap()
        .background
        .as_mut()
        .unwrap()
        .source = Some(super::SourceLook::Bundled("halcyon-ridge".into()));
    for bar in [&mut profile.panel, &mut profile.dock]
        .into_iter()
        .flatten()
    {
        bar.autohide = Some(crate::desktop::panels::AutoHide::Always);
    }
    profile.widget_style.as_mut().unwrap()["clock"] = json!({"face":"digital","surface":"none","depth":true,"scale":200,"weight":"bold","italic":false,"alignment":"center","center_vertically":false});
    profile.widget_layout = Some(
        json!({"enabled_widgets":["clock"],"widget_positions":{"clock":[0.5,0.25]},"widget_sizes":{"clock":[800,330]},"glance":{"enabled":false,"initialized":true},"notes":{"enabled":false},"music":{"enabled":false},"focus":{"enabled":false}}),
    );
    profile.validate().expect("Ridge is a valid prepared setup");
    Preset {
        id: "ridge",
        description: "A big clock behind the mountain, and bars that hide until needed.",
        profile,
    }
}
fn spine() -> Preset {
    let mut profile = presets()
        .into_iter()
        .find(|p| p.id == "carbon")
        .unwrap()
        .profile;
    profile.name = "Spine".into();
    let panel = profile.panel.as_mut().unwrap();
    panel.anchor = Some(crate::desktop::panels::Anchor::Left);
    panel.size = Some(crate::desktop::panels::PanelSize::M);
    panel.extend = Some(true);
    panel.floating = Some(true);
    panel.margin = Some(8);
    panel.padding = Some(4);
    panel.border_radius = Some(14);
    panel.islands = Some(Settings::default());
    panel.island_gap = None;
    profile.dock.as_mut().unwrap().autohide = Some(crate::desktop::panels::AutoHide::Always);
    profile
        .wallpaper
        .as_mut()
        .unwrap()
        .background
        .as_mut()
        .unwrap()
        .source = Some(super::SourceLook::Bundled("halcyon-workbench".into()));
    // The clock and weather stay selected under At a glance for when it is off.
    profile.widget_layout = Some(json!({
        "enabled_widgets":["devbox","clock","weather"],
        "widget_positions":{"glance":[0.32,0.10],"devbox":[0.96,0.10]},
        "widget_sizes":{}, "glance":{"enabled":true,"initialized":true,"show_clock":true,
            "show_weather":true,"show_calendar":false},
        "notes":{"enabled":false},"music":{"enabled":false},"focus":{"enabled":false}
    }));
    profile.widget_style.as_mut().unwrap()["clock"]["scale"] = 125.into();
    profile.validate().expect("Spine is a valid portable setup");
    Preset {
        id: "spine",
        description: "A panel down the side, the time and weather, and system readings.",
        profile,
    }
}

/// The built-in preset with `id`, including the earlier releases' names.
pub fn preset(id: &str) -> Option<Preset> {
    if id.starts_with("adaptive-") {
        return super::adaptive::preset(id);
    }
    if id == "ridge" {
        return Some(ridge());
    }
    if id == "spine" {
        return Some(spine());
    }
    if let Some(look) = built_in_looks().iter().find(|look| look.id == id) {
        return Some(look.clone());
    }
    let id = RENAMED
        .iter()
        .find(|(old, _)| *old == id)
        .map_or(id, |(_, new)| new);
    starter_presets()
        .iter()
        .find(|preset| preset.id == id)
        .cloned()
}

/// The bundled wallpaper a look shows, by palette name.
fn bundled(preset: &Preset) -> Option<&str> {
    match preset
        .profile
        .wallpaper
        .as_ref()?
        .background
        .as_ref()?
        .source
        .as_ref()?
    {
        super::desktop_look::SourceLook::Bundled(name) => Some(name),
        _ => None,
    }
}

fn installed(preset: &Preset, bundled_dir: &std::path::Path) -> bool {
    bundled(preset).is_none_or(|name| crate::desktop::wallpaper::bundled_present(bundled_dir, name))
}

/// Whether Islands is installed, independently of enablement or runtime health.
pub fn islands_available(store: &crate::desktop::DesktopStore) -> bool {
    crate::desktop::islands::Installation::discover(store).installed()
}

/// Keep a person's selected system readings. The recipe controls visibility
/// and position, not the information they've configured inside a widget.
fn keep_widget_content(preset: &mut Preset, config: &crate::config::Config) {
    if config.saved.devbox
        && let Some(Value::Object(style)) = preset.profile.widget_style.as_mut()
    {
        style.remove("devbox");
    }
}

/// A complete look states the clock's whole arrangement: its size, place
/// and depth, so an earlier look's (Ridge's depth, Tidal's size) never
/// carries over. The face and its font stay as each look's record has
/// them: legacy looks leave the person's own.
fn complete_clock(preset: &mut Preset) {
    if preset.profile.appearance_only {
        return;
    }
    let Some(Value::Object(style)) = preset.profile.widget_style.as_mut() else {
        return;
    };
    let Value::Object(clock) = style.entry("clock").or_insert_with(|| json!({})) else {
        return;
    };
    let defaults = crate::config::ClockPreferences::default();
    for (key, value) in [
        ("scale", json!(defaults.scale)),
        ("alignment", json!(defaults.alignment)),
        ("center_vertically", json!(defaults.center_vertically)),
        ("depth", json!(defaults.depth)),
    ] {
        clock.entry(key).or_insert(value);
    }
    preset.profile.version = preset.profile.version.max(super::format::VERSION_11);
}

/// A weather setup keeps the person's quality, battery, Match the weather and
/// Weather strength choices; every other setup turns a running effect off, keeping its tuning
/// (and Match the weather) for later.
fn follow_atmosphere(preset: &mut Preset, config: &crate::config::Config) {
    let Some(style) = preset.profile.widget_style.as_mut() else {
        return;
    };
    let rain = match style.get("rain") {
        Some(wanted) => {
            let Ok(mut rain) = serde_json::from_value::<crate::rain::Preferences>(wanted.clone())
            else {
                return;
            };
            rain.quality = config.rain.quality;
            rain.pause_on_battery = config.rain.pause_on_battery;
            // Match the weather and its strength are the person's choice,
            // not the look's.
            rain.weather = config.rain.weather;
            rain.weather_strength = config.rain.weather_strength;
            rain
        }
        None if config.rain.enabled => crate::rain::Preferences {
            enabled: false,
            ..config.rain.clone()
        },
        None => return,
    };
    style["rain"] = serde_json::to_value(rain).expect("rain serializes");
    preset.profile.version = preset.profile.version.max(preset.profile.written_version());
}

/// A starter shares the optical layer with wallpaper weather. Apply its finish
/// only when that layer is free or already showing widget glass. Keep local
/// finishes, quality and power preferences across both Apply and Undo.
pub(crate) fn fit_starter_glass(preset: &mut Preset, config: &crate::config::Config) {
    let Some(style) = preset.profile.widget_style.as_mut() else {
        return;
    };
    let lens = style.as_object_mut().and_then(|style| style.remove("rain"));
    if config.rain.weather
        || (config.rain.enabled && config.rain.effect != crate::rain::Effect::Lens)
    {
        return;
    }
    let mut prefs = config.rain.clone();
    if let Some(lens) = lens {
        let lens: crate::rain::Preferences =
            serde_json::from_value(lens).expect("validated starter glass preferences");
        prefs.enabled = lens.enabled;
        prefs.effect = lens.effect;
        prefs.glass = lens.glass;
    } else {
        // Release the previous starter's shared pane when switching to paper
        // or another material. Leave a personally adjusted finish in place.
        let Some(glass) = prefs.active_glass() else {
            return;
        };
        let from_starter = built_in_looks()
            .iter()
            .filter(|look| STARTER_THEMES.contains(&look.id))
            .any(|look| {
                let profile = &look.profile;
                let optics = profile
                    .widget_style
                    .as_ref()
                    .and_then(|style| style.pointer("/rain/glass"));
                themes::family(profile) == config.appearance.family
                    && themes::LookColor::of(profile)
                        == Some(themes::LookColor::applied(&config.appearance))
                    && optics.and_then(|v| serde_json::from_value(v.clone()).ok()) == Some(glass)
            });
        if !from_starter {
            return;
        }
        prefs.enabled = false;
    }
    style["rain"] = json!(prefs);
    preset.profile.version = preset.profile.version.max(preset.profile.written_version());
}

/// `preset` adapted to this person: Projects joins only when there are
/// project folders to show, instead of an empty card; a look whose
/// bundled wallpaper isn't installed (in `bundled_dir`) keeps the current
/// wallpaper; and without the Islands component (`islands` false) the
/// panel stays one bar in the look's shape. None of these refuse the look.
pub fn fitted(
    mut preset: Preset,
    config: &crate::config::Config,
    bundled_dir: &std::path::Path,
    islands: bool,
) -> Preset {
    if config.project_roots.is_empty()
        && let Some(Value::Array(widgets)) = preset
            .profile
            .widget_layout
            .as_mut()
            .and_then(|layout| layout.get_mut("enabled_widgets"))
    {
        widgets.retain(|widget| widget != "projects");
    }
    if STARTER_THEMES.contains(&preset.id) {
        fit_starter_glass(&mut preset, config);
    } else {
        if preset.id != CLEAN {
            keep_widget_content(&mut preset, config);
            complete_clock(&mut preset);
        }
        follow_atmosphere(&mut preset, config);
    }
    if !installed(&preset, bundled_dir) {
        preset.profile.wallpaper = None;
        if let Some(style) = preset.profile.widget_style.as_mut() {
            // With no bundled picture, retain the current wallpaper's ink.
            style["appearance"]["wallpaper_light"] = config.appearance.wallpaper_light.into();
        }
    }
    if !islands {
        for look in [&mut preset.profile.dock, &mut preset.profile.panel]
            .into_iter()
            .flatten()
        {
            look.islands = None;
            look.island_gap = None;
        }
    }
    preset
}

/// A fitted preset can still apply the other parts without its picture.
pub const PICTURE_NOT_INSTALLED: &str =
    "Your wallpaper will stay. Reinstall Halcyon to restore this picture.";

/// What a starter look still needs from the user to look complete.
pub fn missing(
    preset: &Preset,
    bundled_dir: &std::path::Path,
    _islands: bool,
) -> Option<&'static str> {
    if !installed(preset, bundled_dir) {
        Some(PICTURE_NOT_INSTALLED)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn fb13_spine_stays_out_of_wizard_and_blocks_vertical_islands_without_mutation() {
        use crate::desktop::panels::{Anchor, PanelDraft, PanelKind};
        use crate::desktop::profiles::{Domain, Installed, apply, plan};
        let spine = super::preset("spine").unwrap();
        assert!(super::presets().iter().all(|p| p.id != "spine"));
        assert_eq!(
            super::studio_presets().len(),
            super::presets().len() + 2 + super::built_in_looks().len()
        );
        assert_eq!(
            spine.profile.panel.as_ref().unwrap().anchor,
            Some(Anchor::Left)
        );
        let (fixture, store) = desk("spine");
        crate::desktop::islands::fixture_installed(&fixture.0);
        let key = crate::desktop::islands::key(PanelKind::Panel);
        let mut current = dock_islands_core::Settings {
            enabled: true,
            placement: dock_islands_core::Placement::Separate,
            gap: 19,
            ..Default::default()
        };
        current.default_layout.together.position = 3710;
        current.outputs.insert("DP-2".into(), Default::default());
        fixture.user(
            key.namespace(),
            key.key(),
            &ron::to_string(&current).unwrap(),
        );
        let selected = [Domain::Panel].into_iter().collect();
        let before = fixture.tree();
        let blocked = plan(
            &store,
            &Installed::discover(&store),
            &spine.profile,
            &selected,
        );
        assert!(!blocked.can_apply());
        assert!(
            blocked
                .blocking_reasons()
                .iter()
                .any(|s| s.contains("Islands groups need a horizontal bar"))
        );
        assert_eq!(fixture.tree(), before);
        // The review offers to turn Islands off; only that choice does.
        assert!(blocked.domains.iter().any(|part| part.islands_conflict));
        let chosen = crate::desktop::profiles::plan_with(
            &store,
            &Installed::discover(&store),
            &spine.profile,
            &selected,
            crate::desktop::profiles::PlanOptions {
                islands_off: true,
                ..Default::default()
            },
        );
        assert!(chosen.can_apply(), "{:?}", chosen.blocking_reasons());
        assert!(
            chosen.domains[0]
                .changes
                .iter()
                .any(|change| change == "Panel Islands off"),
            "{:?}",
            chosen.domains[0].changes
        );
        let change = apply(&store, &chosen).unwrap();
        let after = PanelDraft::load(&store, PanelKind::Panel).unwrap();
        assert_eq!(after.anchor().known(), Some(&Anchor::Left));
        let mut off = current.clone();
        off.enabled = false;
        assert_eq!(after.islands().known(), Some(&off));
        store.undo_latest(&change.id).unwrap();
        let undone = PanelDraft::load(&store, PanelKind::Panel).unwrap();
        assert_eq!(undone.islands().known(), Some(&current));
        assert_ne!(undone.anchor().known(), Some(&Anchor::Left));
        current.enabled = false;
        fixture.user(
            key.namespace(),
            key.key(),
            &ron::to_string(&current).unwrap(),
        );
        let ready = plan(
            &store,
            &Installed::discover(&store),
            &spine.profile,
            &selected,
        );
        assert!(ready.can_apply(), "{:?}", ready.blocking_reasons());
        assert!(
            ready.patch().guards().any(|(guard, _)| guard == &key),
            "enablement must be guarded"
        );
        current.enabled = true;
        fixture.user(
            key.namespace(),
            key.key(),
            &ron::to_string(&current).unwrap(),
        );
        assert!(
            apply(&store, &ready).is_err(),
            "concurrent enable must conflict"
        );
        current.enabled = false;
        fixture.user(
            key.namespace(),
            key.key(),
            &ron::to_string(&current).unwrap(),
        );
        let ready = plan(
            &store,
            &Installed::discover(&store),
            &spine.profile,
            &selected,
        );
        let before = PanelDraft::load(&store, PanelKind::Panel).unwrap();
        apply(&store, &ready).unwrap();
        assert_eq!(
            PanelDraft::load(&store, PanelKind::Panel)
                .unwrap()
                .anchor()
                .known(),
            Some(&Anchor::Left)
        );
        assert_eq!(
            PanelDraft::load(&store, PanelKind::Panel)
                .unwrap()
                .applets(),
            before.applets()
        );
        let side = PanelDraft::load(&store, PanelKind::Panel).unwrap();
        assert_eq!(side.islands().known(), Some(&off));
        // Applying a pack that only supplies a shape and no edge must
        // not turn on a horizontal group over an existing side panel.
        let mut sparse = spine.profile.clone();
        let look = sparse.panel.as_mut().unwrap();
        look.anchor = None;
        look.island_gap = Some(40);
        look.islands.as_mut().unwrap().enabled = true;
        let preview = super::super::preview_panel_style(side, look, true);
        assert_eq!(preview.islands().known(), Some(&off));
        sparse.version = sparse.written_version();
        let style = plan(&store, &Installed::discover(&store), &sparse, &selected);
        assert!(!style.has_blockers(), "{:?}", style.blocking_reasons());
        assert!(!style.domains[0].needs_islands);
        assert!(!style.patch().keys().any(|changed| *changed == key));
        store
            .undo_latest(&store.latest_change().unwrap().unwrap().id)
            .unwrap();
        assert_eq!(
            PanelDraft::load(&store, PanelKind::Panel).unwrap().anchor(),
            before.anchor()
        );
        let horizontal = plan(&store, &Installed::discover(&store), &sparse, &selected);
        assert!(
            horizontal.can_apply(),
            "{:?}",
            horizontal.blocking_reasons()
        );
        assert!(horizontal.domains[0].needs_islands);
        fixture.user(PANEL, "anchor", "Right");
        assert!(
            apply(&store, &horizontal).is_err(),
            "moving a bar to the side after review must prevent enabling its Islands"
        );
        assert_eq!(
            PanelDraft::load(&store, PanelKind::Panel)
                .unwrap()
                .islands()
                .known(),
            Some(&off)
        );
    }

    use super::*;
    use crate::desktop::profiles::{Domain, Installed, ProfileLibrary, apply, plan};
    use crate::desktop::store::tests::Fixture;
    use std::collections::BTreeSet;

    const DOCK: &str = "com.system76.CosmicPanel.Dock";
    const PANEL: &str = "com.system76.CosmicPanel.Panel";

    // No two starter looks share a picture and a palette, no look takes
    // another's name, and the gallery's descriptions are about the same
    // length. IDs stay as they were.
    #[test]
    fn built_in_looks_each_have_their_own_picture_name_and_similar_text() {
        for (i, a) in LOOKS.iter().enumerate() {
            for b in &LOOKS[i + 1..] {
                assert!(
                    (a.wallpaper, a.palette) != (b.wallpaper, b.palette),
                    "{} and {} repeat each other",
                    a.id,
                    b.id
                );
            }
        }
        let gallery = studio_presets();
        let mut names: Vec<String> = gallery.iter().map(|p| p.profile.name.clone()).collect();
        names.extend(super::super::adaptive::Look::ALL.map(|l| l.title().to_string()));
        names.extend(themes::named().iter().map(|p| p.profile.name.clone()));
        let styles: Vec<&str> = Family::ALL.map(Family::title).to_vec();
        for (i, name) in names.iter().enumerate() {
            assert!(
                !names[i + 1..].contains(name),
                "{name} names two things: {names:?}"
            );
            assert!(!styles.contains(&name.as_str()), "{name} is also a style");
        }
        for preset in &gallery {
            let length = preset.description.chars().count();
            assert!((50..=75).contains(&length), "{}: {length}", preset.id);
        }
        for id in ["tidal", "paper-studio", "calm", "paper"] {
            assert!(gallery.iter().any(|p| p.id == id), "{id} keeps its ID");
        }
    }

    #[test]
    fn every_starter_look_names_its_style_and_accent() {
        assert_eq!(
            colors_line("calm").as_deref(),
            Some("Mode: Dark · Accent: Teal (all COSMIC apps)")
        );
        assert_eq!(
            colors_line("paper").as_deref(),
            Some("Mode: Light · Accent: Amber (all COSMIC apps)")
        );
        for (id, accent) in [
            ("halcyon", "Blue"),
            ("evening", "Purple"),
            ("rose", "Rose"),
            ("rain", "Amber"),
        ] {
            assert!(
                colors_line(id)
                    .unwrap()
                    .contains(&format!("Accent: {accent} ")),
                "{id}"
            );
        }
        for look in LOOKS {
            assert_ne!(accent_name(look.seed), "Gray", "{}", look.id);
        }
        assert_eq!(accent_name([0x80, 0x80, 0x84]), "Gray");
        assert_eq!(colors_line(CLEAN), None);
    }

    fn desk(name: &str) -> (Fixture, crate::desktop::DesktopStore) {
        let fixture = Fixture::new(name);
        fixture.system(
            "com.system76.CosmicPanel",
            "entries",
            "[\"Panel\",\"Dock\"]",
        );
        fixture.system(DOCK, "anchor", "Bottom");
        fixture.system(DOCK, "size", "L");
        fixture.system(DOCK, "size_wings", "Some((Some(XL), None))");
        fixture.system(DOCK, "output", "Name(\"DP-1\")");
        fixture.system(
            DOCK,
            "plugins_center",
            "Some([\"com.system76.CosmicAppList\"])",
        );
        fixture.system(PANEL, "anchor", "Top");
        fixture.user("com.system76.CosmicTheme.Mode", "is_dark", "true");
        let bundled = crate::desktop::wallpaper::bundled_dir(&fixture.store());
        std::fs::create_dir_all(&bundled).unwrap();
        for (name, _) in crate::desktop::wallpaper::BUNDLED {
            std::fs::copy(
                crate::desktop::wallpaper::bundled_path(
                    &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/wallpapers"),
                    name,
                ),
                crate::desktop::wallpaper::bundled_path(&bundled, name),
            )
            .unwrap();
        }
        let config = fixture.0.join("app/config.json");
        std::fs::create_dir_all(config.parent().unwrap()).unwrap();
        std::fs::write(
            &config,
            r#"{"theme":"teal","location":{"name":"SENTINEL","latitude":1.0,"longitude":2.0},
                "project_roots":["/home/someone/work"],"enabled_widgets":["calendar","projects","devbox","weather","clock"],
                "glance":{"enabled":true,"show_calendar":true,"show_weather":true},
                "appearance":{"match_wallpaper":true,"match_cosmic_colors":true},"future_field":7}"#,
        )
        .unwrap();
        let store = fixture.store().with_app_config(config);
        (fixture, store)
    }

    // Written by the published 0.8.5 binary in an isolated home, with synthetic
    // data, using --edit-widget-config, --migrate-design and --style "Dark glass".
    // Do not regenerate these with the current writer.
    #[test]
    fn every_look_keeps_a_085_desktop_recoverable() {
        use crate::desktop::profiles::{ProfileId, adaptive, discovery, themes};
        use crate::desktop::wallpaper::{self, BgEntry, BgSource, automatic};
        use dock_islands_core::{NAMESPACE, Settings};
        use std::fs;

        for islands in [false, true] {
            let (fixture, store) = desk("looks-085");
            let path = store.app_config().unwrap();
            let design = crate::design::storage::path(path);
            let library = store.state_dir().join("profiles/before-themes.json");
            let original = include_bytes!("testdata/v085/config.json");
            let document = include_bytes!("testdata/v085/design-v1.json");
            let saved = include_bytes!("testdata/v085/before-themes.json");
            fs::create_dir_all(library.parent().unwrap()).unwrap();
            fs::write(path, original).unwrap();
            fs::write(&design, document).unwrap();
            fs::write(&library, saved).unwrap();
            if islands {
                crate::desktop::islands::fixture_installed(&fixture.0);
            }
            let mut groups = Settings {
                enabled: true,
                gap: 23,
                ..Settings::default()
            };
            groups.outputs.insert("DP-2".into(), Default::default());
            let panel = ron::to_string(&groups).unwrap();
            fixture.user(NAMESPACE, "Panel", &panel);
            let read = || crate::config::read_config_text(path).unwrap().unwrap();
            let cold = crate::config::Config::from_bytes(read().as_bytes()).unwrap();
            assert!(cold.appearance.wallpaper_colors);
            assert_eq!(cold.project_open_command, "code");
            assert!(!cold.widgets_visible);
            assert!(fs::read(path).unwrap() == original);
            assert!(fs::read(&design).unwrap() == document);
            // 0.8.5 requested automatic colors. Sample the fixture's own
            // picture before applying any look, since Undo follows the
            // current picture and the host may have no COSMIC wallpaper.
            let dir = wallpaper::bundled_dir(&store);
            let picture = wallpaper::bundled_path(&dir, "halcyon-wing");
            let background = BgEntry::new(wallpaper::SHARED, BgSource::Path(picture));
            let shared = ron::to_string(&background).unwrap();
            fixture.user(wallpaper::NAMESPACE, wallpaper::SHARED, &shared);
            automatic::commit(&store, automatic::prepare(&store).unwrap().unwrap()).unwrap();
            let document = fs::read(&design).unwrap();
            let config = crate::config::Config::from_bytes(read().as_bytes()).unwrap();
            let before: Value = serde_json::from_str(&read()).unwrap();
            let installed = Installed::discover(&store);
            let old = ProfileLibrary::new(&store)
                .load(&ProfileId::parse("before-themes").unwrap())
                .unwrap();
            let looks = studio_presets()
                .into_iter()
                .map(discovery::credited)
                .map(|p| fitted(p, &config, &dir, islands).profile)
                .chain(
                    themes::presets()
                        .into_iter()
                        .map(|p| themes::style_profile(&store, &installed, p.id, false).unwrap()),
                )
                .chain(adaptive::presets().into_iter().map(|p| p.profile))
                .chain([old]);
            for p in looks {
                for layout in [false, true] {
                    if layout && !p.has(Domain::WidgetLayout) {
                        continue;
                    }
                    exercise_upgrade(&store, &installed, &p, layout, &before);
                    assert!(
                        fs::read(path).unwrap() == original,
                        "{}: config after Undo",
                        p.name
                    );
                    assert!(
                        fs::read(&design).unwrap() == document,
                        "{}: design after Undo",
                        p.name
                    );
                    assert!(
                        fs::read(&library).unwrap() == saved,
                        "{}: saved look",
                        p.name
                    );
                    assert_eq!(
                        fixture
                            .read(wallpaper::NAMESPACE, wallpaper::SHARED)
                            .as_deref(),
                        Some(shared.as_str()),
                        "{}: wallpaper after Undo",
                        p.name
                    );
                    assert_eq!(
                        fixture.read(NAMESPACE, "Panel").as_deref(),
                        Some(panel.as_str()),
                        "{}",
                        p.name
                    );
                }
            }
        }
    }

    fn exercise_upgrade(
        store: &crate::desktop::DesktopStore,
        installed: &Installed,
        p: &Profile,
        layout: bool,
        before: &Value,
    ) {
        let name = &p.name;
        let selected: BTreeSet<_> = p
            .domains()
            .into_iter()
            .filter(|d| layout || *d != Domain::WidgetLayout)
            .collect();
        if selected.is_empty() {
            return;
        }
        let mut changes = plan(store, installed, p, &selected);
        if changes.has_blockers() && name == "Spine" {
            // The previous horizontal group cannot move to a vertical edge.
            // Exercise the actual review choices, including a removed module.
            if changes.domains.iter().any(|part| part.islands_conflict) {
                changes = super::super::plan_with(
                    store,
                    installed,
                    p,
                    &selected,
                    super::super::PlanOptions {
                        islands_off: true,
                        ..Default::default()
                    },
                );
            } else {
                assert!(
                    changes
                        .blocking_reasons()
                        .iter()
                        .any(|r| r.contains("Leave out Panel"))
                );
                let mut rest = selected;
                rest.remove(&Domain::Panel);
                changes = plan(store, installed, p, &rest);
            }
        }
        assert!(
            !changes.has_blockers(),
            "{name}: {:?}",
            changes.blocking_reasons()
        );
        if !changes.can_apply() {
            return;
        }
        let applied = apply(store, &changes).unwrap();
        let read = crate::config::read_config_text(store.app_config().unwrap())
            .unwrap()
            .unwrap();
        let after: Value = serde_json::from_str(&read).unwrap();
        for key in [
            "future_preference",
            "project_roots",
            "project_open_command",
            "project_resume_enabled",
            "project_resume_editor",
            "calendar_private",
            "islands_offer_dismissed",
            "onboarded",
            "setup_dismissed",
            "location",
            "refresh_intervals",
            "widget_monitors",
            "widget_display",
            "widgets_visible",
        ] {
            assert_eq!(after[key], before[key], "{name}/{key}");
        }
        // Layout is an explicit opt-in on starter themes. A full layout may
        // move widgets on every display but never reassigns a monitor.
        if !layout {
            for key in [
                "enabled_widgets",
                "widget_positions",
                "widget_sizes",
                "widget_order",
                "monitor_layouts",
            ] {
                assert_eq!(after[key], before[key], "{name}/{key}");
            }
        }
        store.undo_latest(&applied.id).unwrap();
    }

    #[test]
    fn fb10_new_looks_are_versioned_portable_choices_and_keep_legacy_ids() {
        for (id, face, surface) in [
            ("tidal", "digital", "none"),
            ("paper-studio", "analog", "panel"),
            ("carbon", "digital", "none"),
        ] {
            let p = preset(id).unwrap();
            // An app icon shape needs the newest record; the rest stay at 9.
            let shaped = p.profile.appearance.as_ref().unwrap().has_icon_style();
            assert_eq!(
                p.profile.version,
                if shaped {
                    super::super::format::VERSION_22
                } else {
                    super::super::format::VERSION_9
                }
            );
            let style = p.profile.widget_style.as_ref().unwrap();
            assert_eq!(style["clock"]["face"], face);
            assert_eq!(style["clock"]["surface"], surface);
            assert!(style.get("location").is_none());
            assert!(style.get("notes").is_none());
            let exported = super::super::export(&p.profile).unwrap();
            assert!(exported.omitted.is_empty());
            let loaded = import(&exported.bytes).unwrap();
            assert_eq!(loaded.widget_style, p.profile.widget_style);
            assert_eq!(loaded.widget_layout, p.profile.widget_layout);
            assert!(
                serde_json::to_value(loaded.panel.unwrap())
                    .unwrap()
                    .get("output")
                    .is_none()
            );
        }
        for id in ["halcyon", "calm", "evening", "focus", "paper", "rose"] {
            let p = preset(id).unwrap();
            assert!(
                p.profile.widget_style.unwrap().get("clock").is_none(),
                "{id}"
            );
        }
        assert_eq!(preset("paper").unwrap().profile.name, "Writing desk");
        assert_eq!(preset("minimal").unwrap(), preset("focus").unwrap());
        assert_eq!(preset("moss").unwrap(), preset("tidal").unwrap());
    }

    #[test]
    fn fb10_looks_replace_explicit_color_policy_and_clock_style_without_content_loss() {
        let (_fixture, store) = desk("fb10-colors");
        let path = store.app_config().unwrap();
        let mut value: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        value["appearance"]["color_policy"] = json!("custom");
        value["clock_font"] = json!("Uninstalled personal font");
        value["clock"] =
            json!({"face":"analog","surface":"panel","format_24h":false,"show_date":false});
        let before = serde_json::to_vec_pretty(&value).unwrap();
        std::fs::write(&path, &before).unwrap();
        let installed = Installed::discover(&store);
        let dir = crate::desktop::wallpaper::bundled_dir(&store);
        for (id, face) in [
            ("tidal", "digital"),
            ("paper-studio", "analog"),
            ("carbon", "digital"),
        ] {
            let config = crate::config::Config::from_bytes(&before).unwrap();
            let p = fitted(preset(id).unwrap(), &config, &dir, false).profile;
            let change = apply(
                &store,
                &plan(&store, &installed, &p, &p.domains().into_iter().collect()),
            )
            .unwrap();
            let current: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
            assert_eq!(current["appearance"]["color_policy"], "wallpaper", "{id}");
            assert_eq!(current["clock"]["face"], face, "{id}");
            assert_eq!(current["clock"]["format_24h"], false);
            assert_eq!(current["clock"]["show_date"], false);
            assert!(current["clock_font"].is_null());
            for key in ["location", "project_roots", "future_field"] {
                assert_eq!(current[key], value[key]);
            }
            store.undo_latest(&change.id).unwrap();
            assert_eq!(std::fs::read(&path).unwrap(), before, "{id}: Undo");
        }
    }

    #[test]
    fn every_bundled_look_sets_its_whole_clock_arrangement_after_ridge() {
        let (_fixture, store) = desk("clock-after-ridge");
        let path = store.app_config().unwrap();
        let installed = Installed::discover(&store);
        let dir = crate::desktop::wallpaper::bundled_dir(&store);
        let defaults = crate::config::ClockPreferences::default();
        let apply_look = |id: &str| {
            let config = crate::config::Config::from_bytes(&std::fs::read(&path).unwrap()).unwrap();
            let p = fitted(preset(id).unwrap(), &config, &dir, false).profile;
            let plan = plan(&store, &installed, &p, &p.domains().into_iter().collect());
            assert!(plan.can_apply(), "{id}: {:?}", plan.blocking_reasons());
            apply(&store, &plan).unwrap();
            crate::config::Config::from_bytes(&std::fs::read(&path).unwrap())
                .unwrap()
                .clock
        };
        let mut checked = 0;
        for look in studio_presets() {
            if look.id == CLEAN || look.id == "ridge" || look.profile.appearance_only {
                continue;
            }
            let ridge = apply_look("ridge");
            assert!(ridge.depth && ridge.scale == 200, "Ridge applied");
            let stated = look
                .profile
                .widget_style
                .as_ref()
                .and_then(|style| style.get("clock"))
                .cloned()
                .unwrap_or_default();
            let clock = apply_look(look.id);
            if STARTER_THEMES.contains(&look.id) {
                assert_eq!(clock, ridge, "{} should keep the existing clock", look.id);
                continue;
            }
            let want = |key: &str, default: Value| stated.get(key).cloned().unwrap_or(default);
            let id = look.id;
            assert_eq!(
                json!(clock.depth),
                want("depth", json!(false)),
                "{id}: depth"
            );
            assert_eq!(
                json!(clock.scale),
                want("scale", json!(defaults.scale)),
                "{id}"
            );
            assert_eq!(
                json!(clock.alignment),
                want("alignment", json!(defaults.alignment)),
                "{id}: alignment"
            );
            assert_eq!(
                json!(clock.center_vertically),
                want("center_vertically", json!(defaults.center_vertically)),
                "{id}: vertical centering"
            );
            checked += 1;
        }
        assert!(checked >= 10, "{checked} looks");
    }

    #[test]
    fn writing_desk_and_dark_setup_apply_readable_wallpaper_ink() {
        let (_fixture, store) = desk("preset-wallpaper-ink");
        let installed = Installed::discover(&store);
        let dir = crate::desktop::wallpaper::bundled_dir(&store);
        for (id, light) in [
            ("paper", true),
            ("halcyon", false),
            ("tidal", false),
            // Sketchbook is a light look on a dark picture: light ink.
            ("paper-studio", false),
            ("carbon", false),
            ("rain", false),
            ("snow", false),
            ("fog", false),
        ] {
            let config = crate::config::Config::from_bytes(
                &std::fs::read(store.app_config().unwrap()).unwrap(),
            )
            .unwrap();
            let p = fitted(preset(id).unwrap(), &config, &dir, false).profile;
            apply(
                &store,
                &plan(&store, &installed, &p, &p.domains().into_iter().collect()),
            )
            .unwrap();
            // Settings acknowledges a setup's colors; they must already be
            // correct without waiting for a later wallpaper change.
            crate::desktop::wallpaper::automatic::keep_manual_colors(&store).unwrap();
            let applied = crate::config::Config::from_bytes(
                &std::fs::read(store.app_config().unwrap()).unwrap(),
            )
            .unwrap();
            assert_eq!(applied.appearance.wallpaper_light, light);
            let ink = crate::desktop_theme::luminance(applied.wallpaper_palette().foreground);
            assert!(if light { ink < 0.15 } else { ink > 0.8 }, "{id}: {ink}");
        }
    }

    #[test]
    fn presets_are_distinct_valid_complete_looks_and_loading_writes_nothing() {
        let (fixture, store) = desk("presets-valid");
        // What a default COSMIC install ships: its fonts and icon themes.
        std::fs::write(
            fixture.0.join("fonts"),
            "interface\tOpen Sans\t400,700\ninterface\tFira Sans\t400\nmonospace\tNoto Sans Mono\t400\n",
        )
        .unwrap();
        for theme in ["Cosmic", "Pop"] {
            let dir = fixture.0.join("icons").join(theme);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(
                dir.join("index.theme"),
                format!("[Icon Theme]\nName={theme}\nDirectories=scalable\n"),
            )
            .unwrap();
        }
        let before = fixture.tree();
        let all = presets();
        let ids: Vec<_> = all.iter().map(|preset| preset.id).collect();
        assert_eq!(
            ids,
            [
                "halcyon",
                "calm",
                "evening",
                "focus",
                "paper",
                "rose",
                "tidal",
                "paper-studio",
                "carbon",
                "rain",
                "snow",
                "fog",
                CLEAN
            ]
        );
        let installed = Installed::discover(&store);
        let dir = crate::desktop::wallpaper::bundled_dir(&store);
        let config = crate::config::Config::default();
        let mut seen = Vec::new();
        for preset in &all {
            let profile = &preset.profile;
            profile.validate().unwrap();
            // Fonts and icons come only from a default COSMIC install, so a
            // look never needs a download; monitors and applets stay the user's.
            if let Some(look) = &profile.appearance {
                if preset.id == CLEAN {
                    assert!(look.interface_font.is_none() && look.icon_theme.is_none());
                } else {
                    let font = look.interface_font.as_ref().unwrap();
                    assert!(
                        ["Open Sans", "Fira Sans"].contains(&font.family.as_str()),
                        "{}",
                        preset.id
                    );
                    assert!(look.monospace_font.is_none());
                    let icons = look.icon_theme.as_deref().unwrap();
                    assert!(["Cosmic", "Pop"].contains(&icons), "{}", preset.id);
                    // Shapes and tints come with the look and need no download.
                    if look.has_icon_style() {
                        assert!(profile.version >= super::super::format::VERSION_22, "{}", preset.id);
                    }
                    for variant in [&look.light, &look.dark] {
                        let variant = variant.as_ref().unwrap();
                        assert!(variant.corners.is_some() && variant.gaps.is_some());
                        assert!(variant.outline_width.is_some());
                    }
                }
            }
            for look in [&profile.dock, &profile.panel].into_iter().flatten() {
                assert!(look.applets.is_none(), "{}", preset.id);
            }
            if preset.id != CLEAN {
                // A starter look is a whole desktop: wallpaper, style, colors, widgets.
                let domains = profile.domains();
                for domain in [
                    Domain::Wallpaper,
                    Domain::WidgetStyle,
                    Domain::Appearance,
                    Domain::WidgetLayout,
                    Domain::Dock,
                    Domain::Panel,
                    Domain::Windows,
                    Domain::DesktopIcons,
                ] {
                    assert!(domains.contains(&domain), "{} lacks {domain:?}", preset.id);
                }
                assert!(super::themes::family(profile).is_some(), "{}", preset.id);
                let wallpaper = serde_json::to_value(&profile.wallpaper).unwrap();
                let name = wallpaper["background"]["source"]["bundled"]
                    .as_str()
                    .unwrap();
                assert!(
                    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                        .join(format!("assets/wallpapers/{name}.jpg"))
                        .exists(),
                    "{name}"
                );
                assert!(
                    crate::desktop::wallpaper::bundled_name(name).is_some(),
                    "{name}"
                );
                let style = profile.widget_style.as_ref().unwrap();
                assert!(
                    crate::config::Palette::CHOICES
                        .iter()
                        .any(|(key, _)| style["theme"] == *key),
                    "{}",
                    preset.id
                );
                // Colors keep following the wallpaper after the look is applied.
                assert_eq!(
                    style["appearance"]["wallpaper_colors"], true,
                    "{}",
                    preset.id
                );
                // Every recipe uses installed native bars, never applet rewrites.
                let panel = profile.panel.as_ref().unwrap();
                assert_eq!(
                    panel.islands.as_ref(),
                    islands_composition(preset.id).as_ref()
                );
                assert!(panel.anchor.is_none());
                assert!(profile.dock.as_ref().unwrap().islands.is_none());
                for bar in [panel, profile.dock.as_ref().unwrap()] {
                    assert!(matches!(
                        bar.background,
                        Some(crate::desktop::panels::Background::ThemeDefault)
                    ));
                }
                let layout = profile.widget_layout.as_ref().unwrap();
                assert_eq!(layout["glance"]["show_calendar"], preset.id == "snow");
                for widget in ["music", "notes", "focus"] {
                    assert!(layout[widget]["enabled"].is_boolean());
                    assert_eq!(
                        layout[widget].as_object().unwrap().len(),
                        1,
                        "visibility only"
                    );
                }
                // The Desktop folder holds people's files; a look leaves it shown.
                let icons = profile.desktop_icons.as_ref().unwrap();
                assert!(icons.show_folder.is_none(), "{}", preset.id);
                // No look turns on automatic tiling or changes focus behavior.
                let windows = profile.windows.as_ref().unwrap();
                assert!(windows.autotile.is_none() && windows.focus_follows_cursor.is_none());
                // The installed COSMIC panel crashes with a frosted background.
                let raw = serde_json::to_string(profile).unwrap();
                assert!(!raw.contains("\"panel\":true"), "{}", preset.id);
            }
            // This fixture has no Islands component, so the looks keep a bar.
            let profile = &fitted(preset.clone(), &config, &dir, false).profile;
            if preset.id != CLEAN {
                assert!(profile.panel.as_ref().unwrap().islands.is_none());
                assert!(
                    missing(preset, &dir, false).is_none(),
                    "absent add-ons have one link in App settings"
                );
            }
            let selected: BTreeSet<Domain> = profile.domains().into_iter().collect();
            let plan = plan(&store, &installed, profile, &selected);
            assert!(
                plan.can_apply(),
                "{}: {:?}",
                preset.id,
                plan.blocking_reasons()
            );
            // Nothing to download: every font and icon theme is already here.
            for domain in &plan.domains {
                assert!(domain.blocked.is_empty(), "{}: {:?}", preset.id, domain);
                assert!(
                    !domain.warnings.iter().any(
                        |w| w.contains("isn’t installed") || w.contains("could not be checked")
                    ),
                    "{}: {:?}",
                    preset.id,
                    domain.warnings
                );
            }
            let changes: Vec<_> = plan
                .domains
                .iter()
                .flat_map(|domain| domain.changes.clone())
                .collect();
            assert!(!seen.contains(&changes), "{} repeats a preset", preset.id);
            seen.push(changes);
        }
        assert!(
            ProfileLibrary::new(&store).list().unwrap().is_empty(),
            "presets are not library entries"
        );
        assert_eq!(
            fixture.tree(),
            before,
            "loading and planning presets writes nothing"
        );
    }

    #[test]
    fn setup_islands_are_distinct_and_fit_short_long_and_empty_groups() {
        use dock_islands_core::{Span, resolve};
        let mut signatures = std::collections::BTreeSet::new();
        for id in ["halcyon", "focus", "paper", "rose", "calm", "evening"] {
            let settings = islands_composition(id).unwrap();
            settings.validate().unwrap();
            // Private native acceptance consumes the exact compiled recipes.
            if let Some(path) = std::env::var_os("HALCYON_SETUP_RECIPE_EVIDENCE") {
                let path = std::path::PathBuf::from(path);
                std::fs::create_dir_all(&path).unwrap();
                std::fs::write(
                    path.join(format!("{id}.json")),
                    serde_json::to_vec_pretty(&settings).unwrap(),
                )
                .unwrap();
                std::fs::write(
                    path.join(format!("{id}.ron")),
                    ron::to_string(&settings).unwrap(),
                )
                .unwrap();
            }
            assert_ne!(
                settings.default_layout,
                Arrangement::default(),
                "{id} must request its composition"
            );
            assert!(settings.outputs.is_empty());
            let layout = resolve(
                &settings,
                "",
                Span {
                    start: 0.,
                    length: 1920.,
                },
                [96., 80., 224.],
                32.,
            );
            assert!(
                signatures.insert(format!("{:?}", layout.spans)),
                "{id} repeats another arrangement"
            );
            for width in [240., 480., 900., 1920.] {
                for natural in [
                    [96., 80., 224.],
                    [0., 80., 224.],
                    [4000., 40., 800.],
                    [0., 0., 80.],
                ] {
                    let layout = resolve(
                        &settings,
                        "",
                        Span {
                            start: 0.,
                            length: width,
                        },
                        natural,
                        32.,
                    );
                    let mut spans: Vec<_> = layout.spans.into_iter().flatten().collect();
                    spans.sort_by(|a, b| a.start.total_cmp(&b.start));
                    assert!(
                        spans
                            .iter()
                            .all(|s| s.start >= -0.001 && s.end() <= width + 0.001),
                        "{id}: {spans:?}"
                    );
                    assert!(
                        spans
                            .windows(2)
                            .all(|pair| pair[0].end() <= pair[1].start + 0.001),
                        "{id}: {spans:?}"
                    );
                    for (i, n) in natural.into_iter().enumerate() {
                        assert_eq!(layout.spans[i].is_some(), n > 0.);
                    }
                }
            }
        }
    }

    #[test]
    fn centered_islands_are_a_scoped_reversible_review_choice() {
        use crate::desktop::panels::{PanelDraft, PanelKind};
        use crate::desktop::profiles::{PlanOptions, plan_with};
        let (fixture, store) = desk("side-layout-islands");
        let panel = crate::desktop::islands::key(PanelKind::Panel);
        let dock = crate::desktop::islands::key(PanelKind::Dock);
        let mut original = Settings {
            enabled: true,
            placement: Placement::Separate,
            gap: 19,
            ..Default::default()
        };
        original.default_layout.together.position = 7300;
        original.default_layout.together.order.swap(0, 1);
        original.default_layout.separate.positions = [230, 4100, 9130];
        original
            .outputs
            .insert("DP-1".into(), original.default_layout.clone());
        let seed = |settings: &Settings| {
            fixture.user(
                panel.namespace(),
                panel.key(),
                &ron::to_string(settings).unwrap(),
            );
        };
        seed(&original);
        fixture.user(
            dock.namespace(),
            dock.key(),
            &ron::to_string(&original).unwrap(),
        );
        let plan_for = |id, domains: &[Domain], center_panel| {
            let profile = preset(id).unwrap().profile;
            plan_with(
                &store,
                &Installed::discover(&store),
                &profile,
                &domains.iter().copied().collect(),
                PlanOptions {
                    center_panel,
                    ..Default::default()
                },
            )
        };
        let bars = &[Domain::Panel, Domain::Dock];
        assert!(
            plan_for("sunwake", bars, true)
                .patch()
                .get(&panel)
                .is_none()
        );
        crate::desktop::islands::fixture_installed(&fixture.0);
        let read = || PanelDraft::load(&store, PanelKind::Panel).unwrap();
        for id in [
            SIGNATURE, "sunwake", "folio", "b-side", "treeline", "eclipse",
        ] {
            assert!(plan_for(id, bars, false).patch().get(&panel).is_none());
            assert!(
                plan_for(id, &[Domain::Dock], true)
                    .patch()
                    .get(&panel)
                    .is_none()
            );
            let proposal = plan_for(id, bars, true);
            assert!(
                proposal.can_apply(),
                "{id} {:?}",
                proposal.blocking_reasons()
            );
            assert!(proposal.patch().get(&dock).is_none());
            assert!(
                proposal
                    .domains
                    .iter()
                    .any(|p| p.domain == Domain::Panel && p.center_panel)
            );
            let mut expected = original.clone();
            expected.placement = Placement::Together;
            expected.default_layout.together.position = dock_islands_core::BASIS / 2;
            let preview = proposal
                .patch()
                .get(&panel)
                .unwrap()
                .desired
                .as_ref()
                .unwrap();
            assert_eq!(preview.decode::<Settings>().unwrap(), expected);
            assert_eq!(read().islands().known(), Some(&original));
            let applied = apply(&store, &proposal).unwrap();
            assert_eq!(read().islands().known(), Some(&expected));
            let repeated = plan_for(id, bars, true);
            assert!(repeated.patch().get(&panel).is_none());
            assert!(repeated.patch().guards().any(|(key, _)| key == &panel));
            store.undo_latest(&applied.id).unwrap();
            assert_eq!(read().islands().known(), Some(&original));
        }
        fixture.system(PANEL, "anchor", "Left");
        assert!(
            plan_for("treeline", bars, true)
                .patch()
                .get(&panel)
                .is_none()
        );
        fixture.system(PANEL, "anchor", "Top");
        seed(&Settings {
            enabled: false,
            ..original
        });
        let disabled = plan_for("treeline", bars, true);
        assert!(disabled.patch().get(&panel).is_none());
        assert!(!disabled.domains.iter().any(|p| p.center_panel));
        fixture.user(panel.namespace(), panel.key(), "(version:42)");
        assert!(
            plan_for("treeline", bars, true)
                .patch()
                .get(&panel)
                .is_none()
        );
    }

    #[test]
    fn setup_islands_plan_preview_and_undo_preserve_applets_and_local_layouts() {
        use crate::desktop::panels::{PanelDraft, PanelKind};
        let (fixture, store) = desk("setup-islands-plan");
        crate::desktop::islands::fixture_installed(&fixture.0);
        fixture.system(
            PANEL,
            "plugins_wings",
            "Some(([\"custom.Start\"],[\"custom.End\",\"custom.End\"]))",
        );
        fixture.system(PANEL, "plugins_center", "Some([\"custom.Center\"])");
        let key = crate::desktop::islands::key(PanelKind::Panel);
        for enabled in [false, true] {
            let mut current = Settings {
                enabled,
                ..Default::default()
            };
            current.default_layout.together.position = 1234;
            current
                .outputs
                .insert("DP-1".into(), current.default_layout.clone());
            fixture.user(
                key.namespace(),
                key.key(),
                &ron::to_string(&current).unwrap(),
            );
            let baseline = PanelDraft::load(&store, PanelKind::Panel).unwrap();
            for id in ["halcyon", "focus", "paper", "rose", "calm", "evening"] {
                let preset = preset(id).unwrap();
                let look = preset.profile.panel.as_ref().unwrap();
                let selected = [Domain::Panel].into_iter().collect();
                let proposal = plan(
                    &store,
                    &Installed::discover(&store),
                    &preset.profile,
                    &selected,
                );
                assert!(
                    proposal.can_apply(),
                    "{id}: {:?}",
                    proposal.blocking_reasons()
                );
                let desired = proposal
                    .patch()
                    .get(&key)
                    .unwrap()
                    .desired
                    .as_ref()
                    .unwrap()
                    .decode::<Settings>()
                    .unwrap();
                // Including the panel part brings the look's Islands with it,
                // whether they were on or off before; Undo turns them back.
                assert!(look.islands.as_ref().unwrap().enabled, "{id}");
                assert!(desired.enabled, "{id}");
                assert_eq!(
                    desired.default_layout,
                    look.islands.as_ref().unwrap().default_layout
                );
                assert_eq!(desired.placement, look.islands.as_ref().unwrap().placement);
                assert_eq!(desired.outputs, current.outputs);
                assert!(
                    proposal
                        .patch()
                        .keys()
                        .all(|k| !k.key().starts_with("plugins_") && k.key() != "output")
                );
                let preview = super::super::preview_panel_style(baseline.clone(), look, true);
                assert_eq!(preview.islands().known(), Some(&desired));
                assert_eq!(preview.applets(), baseline.applets());
                let applied = apply(&store, &proposal).unwrap();
                assert_eq!(
                    PanelDraft::load(&store, PanelKind::Panel)
                        .unwrap()
                        .islands()
                        .known(),
                    Some(&desired)
                );
                store.undo_latest(&applied.id).unwrap();
                let restored = PanelDraft::load(&store, PanelKind::Panel).unwrap();
                assert_eq!(restored.islands().known(), Some(&current));
                assert_eq!(restored.applets(), baseline.applets());
                let excluded = plan(
                    &store,
                    &Installed::discover(&store),
                    &preset.profile,
                    &[Domain::WidgetStyle].into_iter().collect(),
                );
                assert!(excluded.patch().get(&key).is_none());
            }
        }
    }

    #[test]
    fn earlier_names_resolve_and_looks_fit_what_this_desktop_can_show() {
        assert_eq!(preset("minimal").unwrap().id, "focus");
        assert_eq!(preset("glass").unwrap().id, "evening");
        assert_eq!(preset("workbench").unwrap().id, "halcyon");
        assert!(preset("nonexistent").is_none());
        let (fixture, store) = desk("presets-fitted");
        let dir = crate::desktop::wallpaper::bundled_dir(&store);
        let config = crate::config::Config::default();
        let workbench = preset("calm").unwrap();
        assert!(missing(&workbench, &dir, true).is_none());
        assert!(missing(&workbench, &dir, false).is_none());
        let with = fitted(workbench.clone(), &config, &dir, true);
        assert!(with.profile.wallpaper.is_some());
        assert!(with.profile.panel.as_ref().unwrap().islands.is_some());
        // Without Islands the panel keeps its pill shape as one bar.
        let bar = fitted(workbench.clone(), &config, &dir, false);
        let panel = bar.profile.panel.as_ref().unwrap();
        assert!(panel.islands.is_none());
        assert_eq!(panel.border_radius, Some(PILL));
        // Without the bundled wallpapers the rest of the look still applies.
        std::fs::remove_dir_all(fixture.0.join("pictures")).unwrap();
        assert_eq!(missing(&workbench, &dir, true), Some(PICTURE_NOT_INSTALLED));
        let without = fitted(workbench, &config, &dir, true);
        assert!(without.profile.wallpaper.is_none());
        assert!(without.profile.widget_style.is_some());
    }

    #[test]
    fn presentation_hides_private_cards_and_a_look_sets_the_whole_desktop() {
        let (fixture, store) = desk("presets-apply");
        let installed = Installed::discover(&store);
        let presentation = preset(CLEAN).unwrap();
        let selected: BTreeSet<Domain> = presentation.profile.domains().into_iter().collect();
        apply(
            &store,
            &plan(&store, &installed, &presentation.profile, &selected),
        )
        .unwrap();
        let config: crate::config::Config =
            serde_json::from_slice(&std::fs::read(store.app_config().unwrap()).unwrap()).unwrap();
        use crate::drawer::Widget;
        for widget in [
            Widget::Projects,
            Widget::Calendar,
            Widget::Weather,
            Widget::Devbox,
            Widget::Glance,
        ] {
            assert!(!config.widget_visible(widget), "{widget:?} still shows");
        }
        assert!(!config.glance.show_calendar && !config.glance.show_weather);
        // Private and unrelated members and palette links are untouched.
        let raw = std::fs::read_to_string(store.app_config().unwrap()).unwrap();
        for kept in ["SENTINEL", "/home/someone/work", "future_field", "teal"] {
            assert!(raw.contains(kept), "{kept} lost");
        }
        assert!(config.appearance.match_wallpaper && config.appearance.match_cosmic_colors);

        let dir = crate::desktop::wallpaper::bundled_dir(&store);
        let calm = fitted(preset("calm").unwrap(), &Default::default(), &dir, false);
        let selected: BTreeSet<Domain> = calm.profile.domains().into_iter().collect();
        apply(&store, &plan(&store, &installed, &calm.profile, &selected)).unwrap();
        let config: crate::config::Config =
            serde_json::from_slice(&std::fs::read(store.app_config().unwrap()).unwrap()).unwrap();
        assert_eq!(config.appearance.family, Some(Family::Soft));
        assert_eq!(config.appearance.accent, Some([0x6a, 0xc2, 0xc6]));
        assert!(config.appearance.wallpaper_colors);
        assert!(config.glance.enabled && config.glance.own_background);
        assert!(config.widget_visible(Widget::Notes));
        assert!(!config.widget_visible(Widget::Devbox));
        assert!(!config.glance.show_calendar);
        assert!(config.devbox.gpu && config.devbox.uptime && !config.devbox.services);
        // After Clean desktop nothing of theirs shows, so only the look's.
        assert!(!config.widget_visible(Widget::Projects));
        // The monitor binding and the applets stay the target's.
        assert_eq!(fixture.read(DOCK, "output"), None);
        assert_eq!(fixture.read(DOCK, "plugins_center"), None);
        let background = std::fs::read_to_string(
            fixture
                .0
                .join("config/cosmic/com.system76.CosmicBackground/v1/all"),
        )
        .unwrap_or_default();
        assert!(background.contains("halcyon-calm"), "{background}");
    }

    #[test]
    fn setups_replace_composition_but_preserve_content_and_custom_readings() {
        let dir = std::path::Path::new("/nonexistent");
        let own = crate::config::Config::from_bytes(
            br#"{"enabled_widgets":["calendar","weather"],"glance":{"enabled":false},"devbox":{"swap":false}}"#,
        ).unwrap();
        let slow = fitted(preset("calm").unwrap(), &own, dir, false);
        let layout = slow.profile.widget_layout.as_ref().unwrap();
        assert_eq!(layout["enabled_widgets"], json!(["clock", "weather"]));
        assert_eq!(layout["glance"]["enabled"], true);
        assert_eq!(layout["notes"]["enabled"], true);
        assert!(
            slow.profile
                .widget_style
                .as_ref()
                .unwrap()
                .get("devbox")
                .is_none()
        );
        let mut seen = std::collections::BTreeSet::new();
        for id in ["halcyon", "calm", "evening", "focus", "paper", "rose"] {
            let p = fitted(preset(id).unwrap(), &own, dir, false);
            let v = p.profile.widget_layout.as_ref().unwrap();
            let signature = json!([
                v["enabled_widgets"],
                v["glance"]["enabled"],
                v["notes"]["enabled"],
                v["music"]["enabled"],
                v["focus"]["enabled"]
            ])
            .to_string();
            assert!(seen.insert(signature), "{id} repeats another composition");
            assert!(!v.to_string().contains("text"));
            assert!(!v.to_string().contains("duration"));
        }
        let studio = fitted(preset("rose").unwrap(), &own, dir, false);
        assert!(
            !studio.profile.widget_layout.as_ref().unwrap()["enabled_widgets"]
                .as_array()
                .unwrap()
                .contains(&json!("projects"))
        );
        let mut projects = own.clone();
        projects.project_roots.push("/my/project".into());
        let studio = fitted(preset("rose").unwrap(), &projects, dir, false);
        assert!(
            studio.profile.widget_layout.as_ref().unwrap()["enabled_widgets"]
                .as_array()
                .unwrap()
                .contains(&json!("projects"))
        );
    }

    #[test]
    fn curated_layout_can_be_excluded_and_every_setup_can_be_undone() {
        let (fixture, store) = desk("curated-undo");
        let installed = Installed::discover(&store);
        let dir = crate::desktop::wallpaper::bundled_dir(&store);
        let config =
            crate::config::Config::from_bytes(&std::fs::read(store.app_config().unwrap()).unwrap())
                .unwrap();
        let original = std::fs::read(store.app_config().unwrap()).unwrap();
        for id in [
            "tidal",
            "paper-studio",
            "carbon",
            "rain",
            "snow",
            "fog",
            "halcyon",
            "calm",
            "evening",
            "focus",
            "paper",
            "rose",
        ] {
            let p = fitted(preset(id).unwrap(), &config, &dir, false).profile;
            let selected = p.domains().into_iter().collect();
            let plan = plan(&store, &installed, &p, &selected);
            assert!(plan.can_apply(), "{id}: {:?}", plan.blocking_reasons());
            let applied = apply(&store, &plan).unwrap();
            let bytes = std::fs::read(store.app_config().unwrap()).unwrap();
            let current: Value = serde_json::from_slice(&bytes).unwrap();
            for key in ["location", "project_roots", "future_field"] {
                assert_eq!(
                    current[key],
                    serde_json::from_slice::<Value>(&original).unwrap()[key],
                    "{id}/{key}"
                );
            }
            store.undo_latest(&applied.id).unwrap();
            assert_eq!(
                std::fs::read(store.app_config().unwrap()).unwrap(),
                original,
                "{id} undo"
            );
            assert_eq!(fixture.read(DOCK, "plugins_center"), None);
            let selected = p
                .domains()
                .into_iter()
                .filter(|d| *d != Domain::WidgetLayout)
                .collect();
            let filtered = super::super::plan(&store, &installed, &p, &selected);
            assert!(!filtered.widget_patch().changes().any(|(pointer, _)| {
                pointer.starts_with("/enabled_widgets")
                    || pointer.ends_with("/enabled")
                    || pointer.starts_with("/widget_positions/")
            }));
        }
    }
    #[test]
    fn task2_imported_islands_fields_adapt_without_sidecars_and_follow_the_panel() {
        let (fixture, store) = desk("imported-islands-adaptation");
        let mut profile = preset("halcyon").unwrap().profile;
        profile.panel.as_mut().unwrap().island_gap = Some(42);
        let installed = Installed::discover(&store);
        let selected = [Domain::Panel].into_iter().collect();
        let proposal = plan(&store, &installed, &profile, &selected);
        assert!(
            !proposal
                .patch()
                .keys()
                .any(|k| k.namespace() == dock_islands_core::NAMESPACE)
        );
        assert!(proposal.can_apply(), "{:?}", proposal.blocking_reasons());
        crate::desktop::profiles::apply(&store, &proposal).unwrap();
        assert!(
            !store
                .user_path(&crate::desktop::islands::key(
                    crate::desktop::panels::PanelKind::Panel
                ))
                .exists()
        );
        // Once installed, the Panel part brings the look's islands with it,
        // as the preview draws them.
        crate::desktop::islands::fixture_installed(&fixture.0);
        let proposal = plan(&store, &installed, &profile, &selected);
        let wanted = profile
            .panel
            .as_ref()
            .unwrap()
            .islands
            .as_ref()
            .unwrap()
            .enabled;
        for (_, entry) in proposal
            .patch()
            .iter()
            .filter(|(k, _)| k.namespace() == dock_islands_core::NAMESPACE)
        {
            assert_eq!(
                entry
                    .desired
                    .as_ref()
                    .unwrap()
                    .decode::<dock_islands_core::Settings>()
                    .unwrap()
                    .enabled,
                wanted
            );
        }
    }
    #[test]
    fn task2_installed_disabled_gap_can_be_managed_without_runtime() {
        let (fixture, store) = desk("offline-gap");
        crate::desktop::islands::fixture_installed(&fixture.0);
        let mut profile = super::super::Profile::new("Spacing").unwrap();
        profile.panel = Some(super::super::PanelLook {
            island_gap: Some(42),
            ..Default::default()
        });
        let proposal = plan(
            &store,
            &Installed::discover(&store),
            &profile,
            &[Domain::Panel].into_iter().collect(),
        );
        let key = crate::desktop::islands::key(crate::desktop::panels::PanelKind::Panel);
        let setting = proposal
            .patch()
            .get(&key)
            .expect("installed spacing is manageable")
            .desired
            .as_ref()
            .unwrap()
            .decode::<dock_islands_core::Settings>()
            .unwrap();
        assert_eq!(setting.gap, 42);
        assert!(!setting.enabled);
    }

    #[test]
    fn task2_explicit_islands_choice_retains_the_plans_original_guard() {
        let (fixture, store) = desk("wizard-islands-guard");
        crate::desktop::islands::fixture_installed(&fixture.0);
        let profile = preset("halcyon").unwrap().profile;
        let mut proposal = plan(
            &store,
            &Installed::discover(&store),
            &profile,
            &[Domain::Panel].into_iter().collect(),
        );
        let key = crate::desktop::islands::key(crate::desktop::panels::PanelKind::Panel);
        let mut changed = dock_islands_core::Settings::default();
        changed.gap = 17;
        fixture.user(
            key.namespace(),
            key.key(),
            &ron::to_string(&changed).unwrap(),
        );
        proposal
            .choose_islands(&store, crate::desktop::panels::PanelKind::Panel, true)
            .unwrap();
        assert!(
            crate::desktop::profiles::apply(&store, &proposal).is_err(),
            "explicit enable must not erase a concurrent settings edit"
        );
    }

    #[test]
    fn setups_keep_time_and_weather_together_and_weather_setups_bring_their_effect() {
        let mut all = presets();
        all.extend([spine(), ridge()]);
        for p in &all {
            let Some(layout) = &p.profile.widget_layout else {
                continue;
            };
            let widgets = layout["enabled_widgets"].as_array().unwrap();
            let has = |w: &str| widgets.iter().any(|v| v == w);
            let glance = &layout["glance"];
            if glance["enabled"] == true {
                // One card on the desktop, with the separate widgets kept
                // selected underneath for when At a glance is turned off.
                for (key, shown) in [
                    ("clock", glance["show_clock"] != false),
                    ("weather", glance["show_weather"] == true),
                    ("calendar", glance["show_calendar"] == true),
                ] {
                    assert!(!shown || has(key), "{}: {key} kept under At a glance", p.id);
                }
            } else {
                assert!(
                    !(has("clock") && has("weather")),
                    "{}: clock and weather apart",
                    p.id
                );
            }
            let rain = p.profile.widget_style.as_ref().and_then(|s| s.get("rain"));
            match p.id {
                "rain" | "snow" | "fog" => {
                    let rain: crate::rain::Preferences =
                        serde_json::from_value(rain.unwrap().clone()).unwrap();
                    rain.validate().unwrap();
                    assert!(rain.enabled);
                    assert_eq!(rain.effect.title().to_lowercase(), p.id);
                    let style = p.profile.widget_style.as_ref().unwrap();
                    let materials: crate::materials::Materials =
                        serde_json::from_value(style.get("materials").cloned().unwrap_or_default())
                            .unwrap_or_default();
                    materials.validate().unwrap();
                    // Rain is seen through everything; other effects keep the look's cards.
                    let clear = materials.widgets().is_some_and(|f| f.opacity() == 25);
                    assert_eq!(clear, p.id == "rain", "{}", p.id);
                    if clear {
                        for bar in [materials.dock, materials.panel] {
                            let bar = dock_islands_core::material::BarMaterial::new(bar.unwrap());
                            bar.validate().unwrap();
                            assert_eq!(bar.finish.opacity, Some(45));
                        }
                    }
                }
                _ => assert!(rain.is_none(), "{}", p.id),
            }
            let activity = p
                .profile
                .panel
                .as_ref()
                .is_some_and(|panel| !panel.include_applets.is_empty());
            assert_eq!(activity, with_activity(p.id), "{}", p.id);
        }
        // Everyday: the time and weather top left, system and music on the right.
        let layout = preset("halcyon").unwrap().profile.widget_layout.unwrap();
        assert_eq!(
            layout["enabled_widgets"],
            json!(["devbox", "clock", "weather"])
        );
        assert_eq!(layout["glance"]["show_weather"], true);
        assert_eq!(layout["music"]["enabled"], true);
        for (widget, right) in [("glance", false), ("devbox", true), ("music", true)] {
            assert_eq!(
                layout["widget_positions"][widget][0].as_f64().unwrap() > 0.5,
                right,
                "{widget}"
            );
        }
    }

    #[test]
    fn switching_setups_starts_or_stops_the_wallpaper_effect_and_keeps_its_tuning() {
        let (_fixture, store) = desk("setup-effects");
        let dir = crate::desktop::wallpaper::bundled_dir(&store);
        let mut config = crate::config::Config::default();
        // Nothing running: a plain setup leaves the effect alone.
        let p = fitted(preset("halcyon").unwrap(), &config, &dir, false);
        assert!(
            p.profile
                .widget_style
                .as_ref()
                .unwrap()
                .get("rain")
                .is_none()
        );
        // Running: a plain setup stops it, keeping the person's tuning.
        config.rain.enabled = true;
        config.rain.intensity = 90;
        config.rain.quality = crate::rain::Quality::Eco;
        config.rain.weather = true;
        config.rain.weather_strength = crate::rain::weather::Strength::Strong;
        let p = fitted(preset("halcyon").unwrap(), &config, &dir, false).profile;
        p.validate().unwrap();
        let rain: crate::rain::Preferences =
            serde_json::from_value(p.widget_style.as_ref().unwrap()["rain"].clone()).unwrap();
        assert!(!rain.enabled);
        assert_eq!(rain.intensity, 90);
        assert!(rain.weather, "Match the weather is the person's choice");
        assert_eq!(
            rain.weather_strength,
            crate::rain::weather::Strength::Strong
        );
        // A weather setup starts its own, at the person's quality.
        let p = fitted(preset("snow").unwrap(), &config, &dir, false).profile;
        let rain: crate::rain::Preferences =
            serde_json::from_value(p.widget_style.as_ref().unwrap()["rain"].clone()).unwrap();
        assert!(rain.enabled && rain.effect == crate::rain::Effect::Snow);
        assert_eq!(rain.quality, crate::rain::Quality::Eco);
        assert!(rain.weather);
        assert_eq!(
            rain.weather_strength,
            crate::rain::weather::Strength::Strong
        );
        let installed = Installed::discover(&store);
        let plan = plan(&store, &installed, &p, &p.domains().into_iter().collect());
        assert!(plan.can_apply(), "{:?}", plan.blocking_reasons());
        let change = apply(&store, &plan).unwrap();
        let applied =
            crate::config::Config::from_bytes(&std::fs::read(store.app_config().unwrap()).unwrap())
                .unwrap();
        assert!(applied.rain.enabled && applied.rain.effect == crate::rain::Effect::Snow);
        store.undo_latest(&change.id).unwrap();
    }

    #[test]
    fn setups_add_the_activity_island_to_a_top_panel_and_move_nothing_else() {
        use crate::desktop::panels::{PanelDraft, PanelKind};
        let (fixture, store) = desk("setup-activity");
        fixture.system(
            PANEL,
            "plugins_wings",
            "Some(([\"custom.Start\"],[\"custom.End\"]))",
        );
        fixture.system(PANEL, "plugins_center", "Some([\"custom.Center\"])");
        let mut installed = Installed::discover(&store);
        let applications = fixture.0.join("applications");
        std::fs::create_dir_all(&applications).unwrap();
        std::fs::write(
            applications.join(format!("{}.desktop", crate::activity_island::APPLET_ID)),
            "[Desktop Entry]\nName=Activity\nX-CosmicApplet=true\n",
        )
        .unwrap();
        // Not installed: nothing is added and nothing is said.
        let p = preset("halcyon").unwrap().profile;
        let selected: BTreeSet<_> = [Domain::Panel].into_iter().collect();
        let proposal = plan(&store, &installed, &p, &selected);
        assert!(
            proposal
                .patch()
                .keys()
                .all(|k| !k.key().starts_with("plugins_"))
        );
        installed.applets = crate::desktop::applets::AppletCatalog::discover(&[applications]);
        // A setup without it leaves the applets alone.
        let focus = preset("focus").unwrap().profile;
        let proposal = plan(&store, &installed, &focus, &selected);
        assert!(
            proposal
                .patch()
                .keys()
                .all(|k| !k.key().starts_with("plugins_"))
        );
        let before = PanelDraft::load(&store, PanelKind::Panel)
            .unwrap()
            .applets();
        let proposal = plan(&store, &installed, &p, &selected);
        assert!(proposal.can_apply(), "{:?}", proposal.blocking_reasons());
        let change = apply(&store, &proposal).unwrap();
        let after = PanelDraft::load(&store, PanelKind::Panel)
            .unwrap()
            .applets();
        let crate::desktop::panels::Setting::Known(regions) = &after else {
            panic!()
        };
        assert_eq!(regions.start, ["custom.Start"]);
        assert_eq!(regions.end, ["custom.End"]);
        assert_eq!(
            regions.center,
            ["custom.Center", crate::activity_island::APPLET_ID]
        );
        // Already there: applying again changes no applets.
        let again = plan(&store, &installed, &p, &selected);
        assert!(
            again
                .patch()
                .keys()
                .all(|k| !k.key().starts_with("plugins_"))
        );
        store.undo_latest(&change.id).unwrap();
        assert_eq!(
            PanelDraft::load(&store, PanelKind::Panel)
                .unwrap()
                .applets(),
            before
        );
        // A panel on the side does not get it.
        fixture.system(PANEL, "anchor", "Left");
        let side = plan(&store, &installed, &p, &selected);
        assert!(
            side.patch()
                .keys()
                .all(|k| !k.key().starts_with("plugins_"))
        );
    }

    #[test]
    fn starter_themes_apply_and_undo_their_appearance_without_replacing_layout_or_weather() {
        let (_fixture, store) = desk("starter-theme-roundtrip");
        let installed = Installed::discover(&store);
        let dir = crate::desktop::wallpaper::bundled_dir(&store);
        let path = store.app_config().unwrap();
        let mut original: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        original["rain"] = json!({"enabled": true});
        original["clock"] = json!({"scale": 125});
        std::fs::write(path, original.to_string()).unwrap();
        let config = crate::config::Config::from_bytes(&std::fs::read(path).unwrap()).unwrap();
        for id in STARTER_THEMES {
            let profile = fitted(preset(id).unwrap(), &config, &dir, true).profile;
            let selected: BTreeSet<_> = profile.domains().into_iter().collect();
            let expected = BTreeSet::from([
                Domain::Wallpaper,
                Domain::WidgetStyle,
                Domain::Appearance,
                Domain::Dock,
                Domain::Panel,
            ]);
            assert_eq!(selected, expected, "{id}");
            for bar in [profile.dock.as_ref(), profile.panel.as_ref()] {
                let bar = bar.unwrap();
                assert!(bar.colors_only(), "{id}");
                // A custom RGB background keeps the system foreground, which
                // may disappear after switching COSMIC between day and night.
                let expected = if matches!(
                    id,
                    "dune-paper" | "rose-silk" | "lemon-coast" | "sunwake" | "folio"
                ) {
                    crate::desktop::panels::Background::Light
                } else {
                    crate::desktop::panels::Background::Dark
                };
                assert_eq!(bar.background.as_ref(), Some(&expected), "{id}");
            }
            let plan = plan(&store, &installed, &profile, &selected);
            assert!(plan.can_apply(), "{id}: {:?}", plan.blocking_reasons());
            let change = apply(&store, &plan).unwrap();
            let applied: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
            let style = profile.widget_style.as_ref().unwrap();
            assert_eq!(applied["appearance"]["accent"], style["appearance"]["accent"]);
            assert_eq!(applied["appearance"]["family"], style["appearance"]["family"]);
            for key in ["rain", "clock", "glance", "enabled_widgets", "location", "project_roots"] {
                assert_eq!(applied[key], original[key], "{id} changed {key}");
            }
            store.undo_latest(&change.id).unwrap();
            let restored: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
            assert_eq!(restored, original, "{id}");
        }
    }

    #[test]
    fn starter_looks_switch_finishes_cleanly_in_either_direction() {
        use crate::rain::GlassMode;
        for from in STARTER_THEMES {
            let (_fixture, store) = desk(from);
            let installed = Installed::discover(&store);
            let dir = crate::desktop::wallpaper::bundled_dir(&store);
            let path = store.app_config().unwrap();
            let read = || crate::config::Config::from_bytes(&std::fs::read(path).unwrap()).unwrap();
            let choose = |id| {
                let profile = fitted(preset(id).unwrap(), &read(), &dir, true).profile;
                let selected = profile.domains().into_iter().collect();
                apply(&store, &plan(&store, &installed, &profile, &selected)).unwrap()
            };
            choose(from);
            let prior = read();
            for to in STARTER_THEMES.into_iter().filter(|id| *id != from) {
                let change = choose(to);
                let applied = read();
                let a = applied.appearance;
                let (mode, geometry) = match to {
                    "tidal-jade" => (Some(GlassMode::Frosted), (40, 22, 10)),
                    "violet-hour" => (Some(GlassMode::Prism), (32, 20, 9)),
                    "racing-orange" => (Some(GlassMode::Smoked), (56, 14, 16)),
                    "halcyon-wing" => (Some(GlassMode::Crystal), (58, 24, 13)),
                    "sunwake" => (Some(GlassMode::Frosted), (74, 24, 14)),
                    "folio" => (None, (100, 16, 19)),
                    "b-side" => (Some(GlassMode::Smoked), (56, 22, 13)),
                    "treeline" => (Some(GlassMode::Frosted), (53, 18, 14)),
                    "eclipse" => (Some(GlassMode::Crystal), (37, 28, 10)),
                    "blue-orbit" => (Some(GlassMode::Crystal), (40, 22, 11)),
                    "rose-silk" => (Some(GlassMode::Frosted), (68, 26, 12)),
                    "inkstone" => (Some(GlassMode::Smoked), (44, 14, 13)),
                    "lemon-coast" => (None, (100, 28, 23)),
                    "dune-paper" => (None, crate::desktop_theme::Family::Paper.geometry()),
                    _ => unreachable!(),
                };
                assert_eq!(
                    applied.rain.active_glass().map(|g| g.mode),
                    mode,
                    "{from} to {to}"
                );
                assert_eq!(
                    (a.opacity, a.corner_radius, a.border_opacity),
                    geometry,
                    "{from} to {to}"
                );
                assert!(!applied.transparent_widgets(), "{from} to {to}");
                store.undo_latest(&change.id).unwrap();
                let restored = read();
                assert_eq!(restored.appearance, prior.appearance);
                assert_eq!(restored.rain, prior.rain);
            }
        }
    }

    #[test]
    fn violet_hour_applies_prism_with_the_current_bar_layout_and_personal_finishes() {
        use crate::rain::{Glass, GlassMode};
        let (fixture, store) = desk("violet-hour");
        let installed = Installed::discover(&store);
        let dir = crate::desktop::wallpaper::bundled_dir(&store);
        let path = store.app_config().unwrap();
        let mut raw: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        raw["rain"] = json!({
            "quality":"eco", "refraction":57, "finishes":{"local":{"music":"crystal"}}
        });
        raw["activity_island"] = json!({"style":"dark"});
        raw["widget_positions"] = json!({"clock":[0.2,0.65]});
        std::fs::write(&path, raw.to_string()).unwrap();
        let read = || crate::config::Config::from_bytes(&std::fs::read(&path).unwrap()).unwrap();
        let config = read();
        let profile = fitted(preset("violet-hour").unwrap(), &config, &dir, true).profile;
        let colors = profile.appearance.as_ref().unwrap();
        assert!(colors.mode.is_none() && colors.interface_font.is_none());
        for variant in [
            colors.dark.as_ref().unwrap(),
            colors.light.as_ref().unwrap(),
        ] {
            assert!(
                variant.background.is_some()
                    && variant.primary.is_some()
                    && variant.secondary.is_some()
            );
        }
        // Deselecting Appearance leaves both existing COSMIC variants alone.
        let windows = plan(&store, &installed, &profile, &[Domain::Appearance].into());
        let mut selected: BTreeSet<_> = profile.domains().into_iter().collect();
        selected.remove(&Domain::Appearance);
        let keep = plan(&store, &installed, &profile, &selected);
        assert!(windows.can_apply() && keep.can_apply());
        assert!(!windows.patch().is_empty());
        assert!(windows.patch().keys().all(|key| keep.patch().keys().all(|other| other != key)));
        for bar in [profile.panel.as_ref().unwrap(), profile.dock.as_ref().unwrap()] {
            assert!(bar.colors_only() && bar.islands.is_none());
            assert!(bar.applets.is_none() && bar.include_applets.is_empty());
        }
        // Undo retains its history. Compare the underlying COSMIC settings
        // separately from the application data and history directory.
        let cosmic = || fixture.tree().into_iter()
            .filter(|(path, data)| data.is_some() && path.starts_with(fixture.0.join("config/cosmic")))
            .collect::<Vec<_>>();
        let before = cosmic();
        let plan = plan(&store, &installed, &profile, &profile.domains().into_iter().collect());
        assert!(plan.can_apply(), "{:?}", plan.blocking_reasons());
        let change = apply(&store, &plan).unwrap();
        let applied = read();
        assert_ne!(cosmic(), before);
        assert_eq!(applied.rain.active_glass(), Some(Glass::default().preset(GlassMode::Prism)));
        assert_eq!(applied.rain.quality, config.rain.quality);
        assert_eq!(applied.rain.refraction, 57);
        assert_eq!(applied.rain.finishes, config.rain.finishes);
        assert_eq!(applied.widget_positions, config.widget_positions);
        assert_eq!(applied.activity_island.style, crate::activity_island::preferences::IslandStyle::Dark);
        let paper = fitted(preset("dune-paper").unwrap(), &applied, &dir, true);
        assert_eq!(paper.profile.widget_style.unwrap()["rain"]["enabled"], false);
        store.undo_latest(&change.id).unwrap();
        assert_eq!(serde_json::from_slice::<Value>(&std::fs::read(path).unwrap()).unwrap(), raw);
        assert_eq!(cosmic(), before);
    }

    #[test]
    fn racing_orange_can_style_the_dock_alone_and_skip_an_absent_panel() {
        let (fixture, store) = desk("starter-bar-colors");
        let profile = preset("racing-orange").unwrap().profile;
        std::fs::remove_dir_all(fixture.0.join("system/cosmic").join(PANEL)).unwrap();
        fixture.system("com.system76.CosmicPanel", "entries", r#"["Dock"]"#);
        fixture.user(DOCK, "opacity", "0.91");
        let installed = Installed::discover(&store);
        let plan = plan(&store, &installed, &profile, &[Domain::Dock, Domain::Panel].into());
        assert!(plan.can_apply(), "{:?}", plan.blocking_reasons());
        let change = apply(&store, &plan).unwrap();
        let root = fixture.0.join("config/cosmic");
        let dock = root.join(DOCK).join("v1");
        assert_eq!(std::fs::read_to_string(dock.join("opacity")).unwrap(), "0.7");
        assert_eq!(std::fs::read_to_string(dock.join("background")).unwrap(), "Dark");
        assert_eq!(std::fs::read_dir(&dock).unwrap().count(), 2);
        assert!(!root.join(PANEL).exists());
        store.undo_latest(&change.id).unwrap();
        assert_eq!(std::fs::read_to_string(dock.join("opacity")).unwrap(), "0.91");
        assert!(!dock.join("background").exists());
    }

    #[test]
    fn racing_orange_frosts_widget_panes_and_preserves_personal_effect_settings() {
        use crate::rain::{Effect, GlassMode, Quality};

        let (_fixture, store) = desk("racing-glass");
        let installed = Installed::discover(&store);
        let dir = crate::desktop::wallpaper::bundled_dir(&store);
        let path = store.app_config().unwrap();
        let mut raw: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        raw["rain"] = json!({
            "quality": "eco", "wind": 21, "pause_on_battery": false,
            "finishes": {"local": {"music": "crystal"}}
        });
        std::fs::write(path, raw.to_string()).unwrap();
        let mut config = crate::config::Config::from_bytes(&std::fs::read(path).unwrap()).unwrap();
        let fit = |cfg: &crate::config::Config| {
            fitted(preset("racing-orange").unwrap(), cfg, &dir, true).profile
        };
        let look = fit(&config);
        // Apply the widget finish with COSMIC colors deselected.
        let plan = plan(&store, &installed, &look, &[Domain::WidgetStyle].into());
        assert!(plan.can_apply(), "{:?}", plan.blocking_reasons());
        let change = apply(&store, &plan).unwrap();
        let applied = crate::config::Config::from_bytes(&std::fs::read(path).unwrap()).unwrap();
        let glass = applied.rain.active_glass().unwrap();
        assert_eq!(glass.mode, GlassMode::Smoked);
        assert_eq!(glass.blur, 9);
        assert_eq!(glass.opacity, applied.appearance.opacity);
        assert!(applied.rain.confined_to_widgets());
        assert!(!applied.rain.animates());
        assert!(!applied.rain.reflects_pointer());
        assert_eq!(applied.rain.quality, Quality::Eco);
        assert_eq!(applied.rain.wind, 21);
        assert!(!applied.rain.pause_on_battery);
        assert_eq!(applied.rain.finishes, config.rain.finishes);
        let paper = |cfg: &crate::config::Config| {
            fitted(preset("dune-paper").unwrap(), cfg, &dir, true).profile
        };
        assert_eq!(
            paper(&applied).widget_style.unwrap()["rain"]["enabled"],
            false
        );
        let mut personal = applied.clone();
        personal.rain.glass.as_mut().unwrap().blur = 15;
        assert!(paper(&personal).widget_style.unwrap().get("rain").is_none());
        store.undo_latest(&change.id).unwrap();
        let restored: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        assert_eq!(restored, raw);

        for (enabled, weather, effect) in [(false, true, Effect::Rain), (true, false, Effect::Snow)] {
            config.rain.enabled = enabled;
            config.rain.weather = weather;
            config.rain.effect = effect;
            assert!(fit(&config).widget_style.unwrap().get("rain").is_none());
        }
    }

    #[test]
    fn built_in_looks_plan_cleanly_on_a_default_install() {
        let (fixture, store) = desk("built-in-plan");
        let installed = Installed::discover(&store);
        let dir = crate::desktop::wallpaper::bundled_dir(&store);
        let config =
            crate::config::Config::from_bytes(&std::fs::read(store.app_config().unwrap()).unwrap())
                .unwrap();
        assert!(!super::built_in_looks().is_empty());
        for look in super::built_in_looks() {
            let p = fitted(look.clone(), &config, &dir, false).profile;
            let selected = p.domains().into_iter().collect();
            let before = fixture.tree();
            let plan = plan(&store, &installed, &p, &selected);
            assert!(
                plan.can_apply(),
                "{}: {:?}",
                look.id,
                plan.blocking_reasons()
            );
            assert_eq!(fixture.tree(), before, "{}: planning wrote", look.id);
            assert!(
                studio_presets().iter().any(|known| known.id == look.id),
                "{}",
                look.id
            );
            assert_eq!(preset(look.id).as_ref(), Some(look));
        }
    }
}
