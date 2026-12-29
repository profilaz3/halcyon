//! What changed for people using Halcyon, newest release first. Only what
//! someone would notice or want to try; fixes and internals stay in the
//! changelog. A note that has a place to set it up links straight there.
use super::navigation::{self, SearchHit};

pub(super) struct Note {
    pub title: &'static str,
    pub body: &'static str,
    /// Where to turn it on or adjust it, opened like a search result.
    pub place: Option<SearchHit>,
    /// A web page the note names, opened in the browser.
    pub link: Option<&'static str>,
}

pub(super) struct Release {
    pub version: &'static str,
    pub notes: &'static [Note],
}

pub(super) const RELEASES: &[Release] = &[
    Release {
        version: "0.9.9",
        notes: &[
            Note {
                title: "Less on every page",
                body: "Each setting has one place. Point at a title to read what it does, or show it all.",
                place: Some(navigation::EXPLANATIONS),
                link: None,
            },
            Note {
                title: "Settings opens sooner",
                body: "The window and its pages are ready faster.",
                place: None,
                link: None,
            },
            Note {
                title: "Updates after coming back",
                body: "If you removed Halcyon and installed it again, new versions are offered again.",
                place: None,
                link: None,
            },
        ],
    },
    Release {
        version: "0.9.8",
        notes: &[
            Note {
                title: "Appearance changes right away",
                body: "Colors, corners and see-through are on one page. Undo takes a choice back.",
                place: Some(navigation::APPEARANCE),
                link: None,
            },
            Note {
                title: "Choosing Islands starts it",
                body: "Pick it in setup, a look or Dock and panel. Your windows stay open.",
                place: Some(navigation::ISLANDS_PANEL),
                link: None,
            },
            Note {
                title: "Islands after a COSMIC update",
                body: "It starts again. If you need to sign out first, Settings says so.",
                place: None,
                link: None,
            },
            Note {
                title: "Plainer words",
                body: "Settings and setup use everyday words. Search still finds the old names.",
                place: None,
                link: None,
            },
        ],
    },
    Release {
        version: "0.9.7",
        notes: &[
            Note {
                title: "Settings, redrawn",
                body: "Point at a look to see it on your desktop picture. Choose it to apply it.",
                place: Some(navigation::HOME),
                link: None,
            },
            Note {
                title: "Every widget on one page",
                body: "Turn widgets on or off and change them beside their picture.",
                place: Some(navigation::WIDGETS),
                link: None,
            },
            Note {
                title: "Dock and panel together",
                body: "Set both on one page and see how they look side by side.",
                place: Some(navigation::DOCK),
                link: None,
            },
            Note {
                title: "Islands without signing out",
                body: "The panel restarts for a moment and your windows stay open.",
                place: Some(navigation::ISLANDS_PANEL),
                link: None,
            },
            Note {
                title: "What’s next in the Activity Island",
                body: "Open it to see your next event today, with quick actions beside it.",
                place: Some(navigation::ACTIVITY_ISLAND),
                link: None,
            },
            Note {
                title: "Report a crash",
                body: "If Halcyon stops, read a short report first. It’s only sent if you choose to.",
                place: None,
                link: None,
            },
        ],
    },
    Release {
        version: "0.9.5",
        notes: &[
            Note {
                title: "Screen sharing mode",
                body: "Press Ctrl+Shift+S in Settings to hide or restore private Halcyon details.",
                place: Some(navigation::SCREEN_SHARING),
                link: None,
            },
            Note {
                title: "Move files through the Activity Island",
                body: "Drop files onto the Island. Use Float Shelf to drag them to another app.",
                place: Some(navigation::ACTIVITY_ISLAND),
                link: None,
            },
            Note {
                title: "Your day at a glance",
                body: "Check the weather, your next appointment and your countdown.",
                place: Some(navigation::DAILY_BRIEFING),
                link: None,
            },
            Note {
                title: "Shortcuts on your desktop",
                body: "Add apps, files, folders and links. Drag shortcuts to rearrange them.",
                place: Some(navigation::QUICK_LAUNCH),
                link: None,
            },
            Note {
                title: "A temporary Scratchpad",
                body: "Drop in text, links or pictures. Select an item to copy it.",
                place: Some(navigation::SCRATCHPAD),
                link: None,
            },
            Note {
                title: "Style widgets on your wallpaper",
                body: "Select a card in the visual editor to preview changes on your wallpaper.",
                place: Some(navigation::VISUAL_EDITOR),
                link: None,
            },
        ],
    },
    Release {
        version: "0.9.0",
        notes: &[
            Note {
                title: "Choose a desktop from 14 themes",
                body: "Open Home to preview a theme. Keep your layout or match the widgets and bars on the cover.",
                place: Some(navigation::HOME),
                link: None,
            },
            Note {
                title: "Build a look of your own",
                body: "Combine wallpaper, glass, colors and bar shapes in Look studio. You can resume a draft later.",
                place: Some(navigation::LOOKS),
                link: None,
            },
            Note {
                title: "Try Prism glass",
                body: "Choose Prism in Widget glass to pick up wallpaper colors along the edges of a card.",
                place: Some(navigation::WIDGET_GLASS),
                link: None,
            },
            Note {
                title: "Try the Activity island",
                body: "Preview sample activities before you add the applet to your panel.",
                place: Some(navigation::ACTIVITY_ISLAND),
                link: None,
            },
            Note {
                title: "Switch Islands on or off",
                body: "Change the panel at your next sign-in. Undo switch cancels the change before then.",
                place: Some(navigation::ISLANDS_PANEL),
                link: None,
            },
            Note {
                title: "Choose an editor per repository",
                body: "Set an app for one project without changing how the other projects open.",
                place: Some(navigation::RESUME_WORK),
                link: None,
            },
        ],
    },
    Release {
        version: "0.8.5",
        notes: &[
            Note {
                title: "More room in the Activity island",
                body: "Open a detail view and the island resizes in place while keeping its panel position.",
                place: Some(navigation::ACTIVITY_ISLAND),
                link: None,
            },
            Note {
                title: "Resume a project",
                body: "Choose an app for opening checkouts, or open an editor and a terminal together.",
                place: Some(navigation::RESUME_WORK),
                link: None,
            },
            Note {
                title: "Starter desktop themes",
                body: "Try a wallpaper and matching widget finish from Home. Undo takes you back.",
                place: Some(navigation::HOME),
                link: None,
            },
            Note {
                title: "Style your widgets",
                body: "Pick a shared widget style or adjust a finish directly from the Music widget.",
                place: Some(navigation::WIDGET_STYLE),
                link: None,
            },
        ],
    },
    Release {
        version: "0.8.0",
        notes: &[
            Note {
                title: "Data tiles",
                body: "Show values from JSON files or web addresses as text, a bar, a dial or a graph.",
                place: Some(navigation::DATA_TILES),
                link: None,
            },
            Note {
                title: "Watch your services",
                body: "System monitor follows the services, containers and ports you choose.",
                place: Some(navigation::BACKGROUND_SERVICES),
                link: None,
            },
            Note {
                title: "Price alerts and chart ranges",
                body: "Get one notice when a price crosses your level. Charts show a week, a month or three.",
                place: Some(navigation::PRICE_ALERTS),
                link: None,
            },
            Note {
                title: "Notes in pages",
                body: "Split a note into pages at its headings. Bold, italic and code show on the card.",
                place: Some(navigation::NOTE_PAGES),
                link: None,
            },
            Note {
                title: "More in each reading",
                body: "Weather shows the next 24 hours. Folder and Devices list everything, with actions.",
                place: None,
                link: None,
            },
            Note {
                title: "Design Notes and Devices",
                body: "The Widget builder now makes designs for the Notes and Devices cards.",
                place: Some(navigation::WIDGET_BUILDER),
                link: None,
            },
            Note {
                title: "Focus from the island",
                body: "Turn a quick timer into a Focus session, and pin Focus, Calendar or Devices.",
                place: Some(navigation::ACTIVITY_ISLAND),
                link: None,
            },
            Note {
                title: "Music in the edge menu",
                body: "Add Play or pause and Next track. Peek buttons take an icon and keep your order.",
                place: Some(navigation::EDGE_MENU),
                link: None,
            },
        ],
    },
    Release {
        version: "0.7.8",
        notes: &[
            Note {
                title: "Markets watchlist",
                body: "Follow stocks and ECB currency pairs. Choose just prices or add daily changes and a chart.",
                place: Some(navigation::MARKETS_WATCHLIST),
                link: None,
            },
            Note {
                title: "Glass finishes",
                body: "Adjust frost, tint, refraction and corners. Save a finish and use it across several widgets.",
                place: Some(navigation::WIDGET_GLASS),
                link: None,
            },
            Note {
                title: "A folder on your desktop",
                body: "Open recent files from a local folder. Widen the widget for tiles and image previews.",
                place: Some(navigation::LOCAL_FOLDER),
                link: None,
            },
            Note {
                title: "Widget Peek",
                body: "Bring chosen widgets over your current window with an edge menu button or shortcut.",
                place: Some(navigation::EDGE_MENU),
                link: None,
            },
            Note {
                title: "Music and Messages from the island",
                body: "Pin either activity to the desktop. Music can pick up a soft glow from the album cover.",
                place: Some(navigation::ACTIVITY_ISLAND),
                link: None,
            },
            Note {
                title: "Choose a weather layout",
                body: "Compare Classic and Outlook in Settings and choose how the forecast fits your widget.",
                place: Some(navigation::WEATHER_LAYOUT),
                link: None,
            },
            Note {
                title: "Dock magnification",
                body: "Let dock icons grow as the pointer passes. Reduced motion keeps them still.",
                place: Some(navigation::DOCK_MAGNIFICATION),
                link: None,
            },
            Note {
                title: "Start a workspace",
                body: "Choose apps for a saved Look. Start workspace applies the Look and opens those apps.",
                place: Some(navigation::LOOKS),
                link: None,
            },
        ],
    },
    Release {
        version: "0.7.6",
        notes: &[
            Note {
                title: "Appearance opens reliably",
                body: "Fix a crash when opening Appearance with Music or Focus widgets enabled.",
                place: None,
                link: None,
            },
            Note {
                title: "Enable Islands from the launcher",
                body: "Find your COSMIC session when Halcyon starts from the app launcher, without repeated sign-outs.",
                place: None,
                link: None,
            },
        ],
    },
    Release {
        version: "0.7.5",
        notes: &[
            Note {
                title: "Phone messages",
                body: "Show your phone's KDE Connect conversations as a widget, an Activity island entry, or both.",
                place: Some(navigation::MESSAGES),
                link: None,
            },
            Note {
                title: "Dark glass widgets",
                body: "Try transparent dark cards with a fine edge, subtle grain and a brief hover glint.",
                place: None,
                link: None,
            },
            Note {
                title: "More clock faces",
                body: "Try five new clock faces, four bundled typefaces and clearer clock placement controls.",
                place: None,
                link: None,
            },
            Note {
                title: "More ways to add calendars",
                body: "Add CalDAV, calendar files and folders, holiday feeds and calendars from system accounts.",
                place: None,
                link: None,
            },
            Note {
                title: "Clearer navigation and recovery",
                body: "Return from Devices to activities, undo Clear all, and find clearer next steps in Settings.",
                place: None,
                link: None,
            },
        ],
    },
    Release {
        version: "0.7.0",
        notes: &[
            Note {
                title: "Looks, part by part",
                body: "Take only the parts of a look you want, or make your own in the Look studio.",
                place: Some(navigation::LOOKS),
                link: None,
            },
            Note {
                title: "Rainy Lake and Deep Purple",
                body: "Two new ready-made themes, each with a matching look and wallpaper.",
                place: None,
                link: None,
            },
            Note {
                title: "Icon packs",
                body: "Get more icons, give app icons one shape and tint folders with your accent.",
                place: Some(navigation::GET_MORE_ICONS),
                link: None,
            },
            Note {
                title: "Edge menu",
                body: "Move it, show it as icons or a grid, or turn it off, and choose what it lists.",
                place: Some(navigation::EDGE_MENU),
                link: None,
            },
            Note {
                title: "Settings Home",
                body: "Settings opens on a picture of your desktop. Click a part to change it.",
                place: None,
                link: None,
            },
            Note {
                title: "Rain on glass",
                body: "Rain fogs the glass and runs down in natural drops, with the clock behind it.",
                place: Some(navigation::WEATHER_EFFECTS),
                link: None,
            },
            Note {
                title: "Activity island",
                body: "Grouped notifications, live progress, a quick timer and a shelf for files.",
                place: Some(navigation::ACTIVITY_ISLAND),
                link: None,
            },
            Note {
                title: "Devices and battery",
                body: "See the battery of headphones, mice and phones in the island and a widget.",
                place: Some(navigation::DEVICES),
                link: None,
            },
        ],
    },
    Release {
        version: "0.6.5",
        notes: &[
            Note {
                title: "Match the weather",
                body: "Rain, snow, fog and cloud shadows on your wallpaper can follow the Weather widget.",
                place: Some(navigation::MATCH_WEATHER),
                link: None,
            },
            Note {
                title: "Clock stage",
                body: "The Clock page shows a small copy of your screen. Drag the clock to move or resize it.",
                place: None,
                link: None,
            },
            Note {
                title: "The scene covers the clock",
                body: "Now on your own wallpapers too, and Scene lighting tints the digits with the sky.",
                place: Some(navigation::SCENE_COVERS_CLOCK),
                link: None,
            },
            Note {
                title: "Islands setup",
                body: "Pick Islands under Shape and Halcyon shows one clear next step to finish switching.",
                place: None,
                link: None,
            },
            Note {
                title: "Changes",
                body: "Your history by day, at the bottom of the sidebar. Undo any change on its own.",
                place: Some(navigation::CHANGES),
                link: None,
            },
            Note {
                title: "Time of day",
                body: "One page switches your whole look or just the widget style for Day, Evening and Night.",
                place: Some(navigation::TIME_OF_DAY),
                link: None,
            },
            Note {
                title: "Settings, tidied up",
                body: "Explanations behind a ?, search by the names you see, and every control works by keyboard.",
                place: None,
                link: None,
            },
            Note {
                title: "Lighter on your computer",
                body: "Much less CPU while idle and far less video memory.",
                place: None,
                link: None,
            },
        ],
    },
    Release {
        version: "0.6.1",
        notes: &[
            Note {
                title: "Usage reports go straight to Halcyon",
                body: "If you share usage data, reports now go directly to Halcyon's own collector.",
                place: Some(navigation::PRIVACY),
                link: None,
            },
            Note {
                title: "Which features are on",
                body: "The daily report also says which main features are switched on. Never what's in your widgets.",
                place: Some(navigation::PRIVACY),
                link: None,
            },
            Note {
                title: "Public statistics",
                body: "Totals from all reports are public at halcyon-reports.profilaz3.workers.dev.",
                place: None,
                link: Some("https://halcyon-reports.profilaz3.workers.dev"),
            },
        ],
    },
    Release {
        version: "0.6.0",
        notes: &[
            Note {
                title: "Activity island (beta)",
                body: "Music, meetings, notifications and camera or mic use, in the top panel. Needs Islands.",
                place: Some(navigation::ACTIVITY_ISLAND),
                link: None,
            },
            Note {
                title: "Rain, snow and fog looks",
                body: "Three new looks, each with its own wallpaper, colors and weather effect.",
                place: Some(navigation::LOOKS),
                link: None,
            },
            Note {
                title: "Tidier built-in looks",
                body: "Time and weather together top left; system monitor and music on the right.",
                place: Some(navigation::LOOKS),
                link: None,
            },
            Note {
                title: "Much more see-through",
                body: "Widgets can now be up to 90% see-through.",
                place: Some(navigation::SEE_THROUGH),
                link: None,
            },
            Note {
                title: "Settings, rearranged",
                body: "Organized by what you change, and Back returns where you came from.",
                place: None,
                link: None,
            },
            Note {
                title: "Set up again, step by step",
                body: "Pick a look, bars, widgets and city, then review once before applying.",
                place: Some(navigation::STARTUP),
                link: None,
            },
        ],
    },
];

/// The notes for the version that is running, if it has any.
pub(super) fn current() -> Option<&'static Release> {
    RELEASES
        .iter()
        .find(|release| release.version == env!("CARGO_PKG_VERSION"))
}

const SEEN_FILE: &str = "release-notes-seen";

/// The newest version whose notes were shown, kept beside Settings' other
/// state. None on a first run and in versions that never recorded it.
pub(super) fn seen() -> Option<String> {
    let store = crate::desktop::DesktopStore::from_env().ok()?;
    let text = std::fs::read_to_string(store.state_dir().join(SEEN_FILE)).ok()?;
    let text = text.trim();
    (!text.is_empty() && text.len() <= 32).then(|| text.to_owned())
}

/// Records the running version's notes as seen.
pub(super) fn record_seen() -> Result<(), String> {
    let store = crate::desktop::DesktopStore::from_env().map_err(|e| e.to_string())?;
    let path = store.state_file(SEEN_FILE).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(store.state_dir()).map_err(|e| e.to_string())?;
    crate::config::write_config_text(&path, Some(env!("CARGO_PKG_VERSION")))
}

/// Every release newer than `seen` up to the running one, newest first.
/// With nothing recorded, only the running version's notes.
pub(super) fn since(seen: Option<&str>) -> Vec<&'static Release> {
    since_in(RELEASES, seen, env!("CARGO_PKG_VERSION"))
}

fn since_in(
    releases: &'static [Release],
    seen: Option<&str>,
    running: &str,
) -> Vec<&'static Release> {
    releases
        .iter()
        .filter(|release| match seen {
            Some(seen) => newer(release.version, seen) && !newer(release.version, running),
            None => release.version == running,
        })
        .collect()
}

/// Dotted version order; a part that isn't a number counts as 0.
fn newer(a: &str, b: &str) -> bool {
    let parts = |v: &str| -> Vec<u32> { v.split('.').map(|p| p.parse().unwrap_or(0)).collect() };
    parts(a) > parts(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_running_version_has_notes_and_they_read_plainly() {
        // A version bump needs its notes before it builds a release.
        let release = current().expect("notes for this version");
        assert_eq!(RELEASES[0].version, release.version, "newest first");
        assert!(!release.notes.is_empty() && release.notes.len() <= 8);
        let mut versions: Vec<_> = RELEASES.iter().map(|r| r.version).collect();
        versions.dedup();
        assert_eq!(versions.len(), RELEASES.len());
        for note in RELEASES.iter().flat_map(|r| r.notes) {
            // One short line each: what it is, not how it works.
            assert!(!note.title.is_empty() && note.body.len() <= 100, "{}", note.title);
            for text in [note.title, note.body] {
                assert!(!text.contains(['\u{2013}', '\u{2014}']), "{text}");
                assert!(!text.contains("  "), "{text}");
            }
        }
    }

    #[test]
    fn notes_since_the_last_seen_version_cover_every_release_in_between() {
        static THREE: &[Release] = &[
            Release {
                version: "0.7.0",
                notes: &[],
            },
            Release {
                version: "0.6.10",
                notes: &[],
            },
            Release {
                version: "0.6.2",
                notes: &[],
            },
        ];
        let versions = |seen, running| -> Vec<_> {
            since_in(THREE, seen, running)
                .iter()
                .map(|r| r.version)
                .collect()
        };
        assert_eq!(
            versions(Some("0.6.1"), "0.7.0"),
            ["0.7.0", "0.6.10", "0.6.2"]
        );
        assert_eq!(versions(Some("0.6.2"), "0.7.0"), ["0.7.0", "0.6.10"]);
        assert!(versions(Some("0.7.0"), "0.7.0").is_empty());
        // Notes for a version not yet running stay hidden.
        assert_eq!(versions(Some("0.6.1"), "0.6.10"), ["0.6.10", "0.6.2"]);
        // Nothing recorded: only what is running.
        assert_eq!(versions(None, "0.7.0"), ["0.7.0"]);
        assert_eq!(since(None).len(), 1);
        assert!(since(Some(env!("CARGO_PKG_VERSION"))).is_empty());
        for note in RELEASES.iter().flat_map(|r| r.notes) {
            assert!(note.link.is_none_or(|link| link.starts_with("https://")));
        }
    }

    #[test]
    fn every_link_is_also_found_by_search() {
        for note in RELEASES.iter().flat_map(|r| r.notes) {
            if let Some(place) = note.place {
                assert!(
                    navigation::search(place.label).contains(&place),
                    "{} links to a place search cannot find",
                    note.title
                );
            }
        }
    }
}
