//! Look studio behavior. Every test writes only below its own temporary
//! fixture root: the desktop, the library and built-in looks are all inside.
use super::*;
use crate::desktop::profiles::SourceLook;
use crate::desktop::store::tests::Fixture;
use std::collections::BTreeMap;

const DOCK: &str = "com.system76.CosmicPanel.Dock";
const PREFERENCES: &str = r#"{"theme":"teal","location":{"name":"SENTINEL","latitude":1.0,"longitude":2.0},"appearance":{"opacity":92}}"#;

struct Desk {
    fixture: Fixture,
    config: PathBuf,
}

impl Desk {
    fn new(name: &str) -> Self {
        let fixture = Fixture::new(&format!("studio-{name}"));
        fixture.system(
            "com.system76.CosmicPanel",
            "entries",
            "[\"Panel\",\"Dock\"]",
        );
        fixture.system(DOCK, "anchor", "Bottom");
        fixture.system(DOCK, "size", "L");
        fixture.system("com.system76.CosmicPanel.Panel", "anchor", "Top");
        fixture.user("com.system76.CosmicTheme.Mode", "is_dark", "true");
        let config = fixture.0.join("app/config.json");
        fs::create_dir_all(config.parent().unwrap()).unwrap();
        fs::write(&config, PREFERENCES).unwrap();
        Self { fixture, config }
    }
    fn editor(&self) -> ProfilesEditor {
        ProfilesEditor::with_store(self.fixture.store().with_app_config(self.config.clone()))
    }
    /// Every desktop, widget and Undo file: all but the library and the
    /// built-in looks folder.
    fn desktop(&self) -> BTreeMap<PathBuf, Vec<u8>> {
        let library = self.fixture.0.join("state/profiles");
        let built = self.fixture.0.join(".local");
        self.fixture
            .tree()
            .into_iter()
            .filter(|(path, _)| !path.starts_with(&library) && !path.starts_with(&built))
            .filter_map(|(path, bytes)| Some((path, bytes?)))
            .filter(|(_, bytes)| !bytes.is_empty())
            .collect()
    }
}

fn studio(editor: &mut ProfilesEditor, edit: Edit) -> Outcome {
    editor.update(Message::Studio(edit))
}

fn draft(editor: &ProfilesEditor) -> &Draft {
    editor.studio.as_ref().expect("the studio is open")
}

fn saved(editor: &ProfilesEditor) -> Vec<(ProfileId, Profile)> {
    let store = editor.store().unwrap();
    ProfileLibrary::new(store)
        .list()
        .unwrap()
        .into_iter()
        .map(|entry| (entry.id, entry.profile.unwrap()))
        .collect()
}

/// Runs the wallpaper color jobs a draft queued, as the app does.
fn finish_theme(editor: &mut ProfilesEditor) {
    for job in editor.take_theme_jobs() {
        editor.update(job.run());
    }
}

/// A look as the library stores it: in the oldest format that holds it.
fn stored(profile: &Profile) -> Profile {
    let mut profile = profile.clone();
    profile.version = 0;
    profile
}

fn bundled(profile: &Profile) -> Option<String> {
    match profile
        .wallpaper
        .as_ref()?
        .background
        .as_ref()?
        .source
        .as_ref()?
    {
        SourceLook::Bundled(name) => Some(name.clone()),
        _ => None,
    }
}

#[test]
fn studio_edits_change_only_the_draft_until_apply() {
    let desk = Desk::new("draft-only");
    let before = desk.desktop();
    let mut editor = desk.editor();
    studio(&mut editor, Edit::Start(Start::Desktop));
    let opened = draft(&editor).profile.clone();
    for (element, pick) in [
        (Element::Wallpaper, Pick::Wallpaper("halcyon-calm")),
        (Element::Weather, Pick::Weather("snow")),
        (Element::Colors, Pick::Accent([0xe0, 0x50, 0x70])),
        (Element::Colors, Pick::Mode(ModeName::Light)),
        (Element::Windows, Pick::Corners(2)),
        (Element::Windows, Pick::Gaps(10, 14)),
        (Element::Font, Pick::Font("Fira Sans".into())),
        (
            Element::Dock,
            Pick::Look(Selection::Preset("presentation".into())),
        ),
    ] {
        studio(&mut editor, Edit::Open(Some(element)));
        studio(&mut editor, Edit::Pick(element, pick));
    }
    studio(&mut editor, Edit::Name("Studio draft".into()));
    studio(&mut editor, Edit::Description("Calm and snowy".into()));
    studio(&mut editor, Edit::Undo);
    studio(&mut editor, Edit::Redo);
    studio(&mut editor, Edit::Open(None));
    let edited = &draft(&editor).profile;
    assert_ne!(*edited, opened);
    assert_eq!(bundled(edited).as_deref(), Some("halcyon-calm"));
    assert_eq!(edited.name, "Studio draft");
    assert!(
        editor.plan().is_some(),
        "the draft is planned for the preview"
    );
    assert_eq!(desk.desktop(), before, "the desktop is untouched");
    assert!(saved(&editor).is_empty(), "nothing was saved");

    // Reviewing shows the parts; only Apply writes.
    studio(&mut editor, Edit::Review(true));
    assert!(draft(&editor).reviewing);
    finish_theme(&mut editor);
    assert_eq!(desk.desktop(), before, "reviewing writes nothing");
    // Fixtures have no installed wallpapers; the parts picker leaves the
    // wallpaper out, as a person would.
    editor.update(Message::Include(Domain::Wallpaper, false));
    assert!(editor.can_apply());
    assert_eq!(editor.update(Message::Apply), Outcome::Changed);
    assert_ne!(desk.desktop(), before, "Apply writes the draft");

    // Closing leaves the studio without touching anything else.
    let applied = desk.desktop();
    let mut editor = desk.editor();
    studio(&mut editor, Edit::Start(Start::Desktop));
    studio(
        &mut editor,
        Edit::Pick(Element::Weather, Pick::Weather("rain")),
    );
    studio(&mut editor, Edit::Close);
    assert!(editor.studio.is_none());
    assert_eq!(desk.desktop(), applied);
}

#[test]
fn a_blank_look_keeps_the_dock_and_widget_layout_untouched() {
    let desk = Desk::new("blank-no-hidden-changes");
    let original = desk.desktop();
    let mut editor = desk.editor();
    studio(&mut editor, Edit::Start(Start::Plain));
    let empty = draft(&editor);
    assert!(empty.profile.domains().is_empty());
    assert!(studio_ready(&empty.profile).is_err());
    assert!(!editor.can_apply());
    studio(&mut editor, Edit::Pick(Element::Wallpaper, Pick::Wallpaper("halcyon-calm")));
    let look = &draft(&editor).profile;
    assert_eq!(look.domains().into_iter().collect::<BTreeSet<_>>(), [Domain::Wallpaper].into());
    assert!(look.dock.is_none() && look.panel.is_none() && look.widget_layout.is_none());
    studio(&mut editor, Edit::Undo);
    assert!(draft(&editor).profile.domains().is_empty());
    assert_eq!(desk.desktop(), original);
}

#[test]
fn glass_picker_stages_one_effect_and_keeps_personal_finishes() {
    use crate::rain::{GlassMode, Preferences};
    let desk = Desk::new("studio-lens");
    let original = desk.desktop();
    let mut editor = desk.editor();
    studio(&mut editor, Edit::Start(Start::Plain));
    editor.studio.as_mut().unwrap().desktop.widget_style = Some(json!({
        "rain": {"enabled": true, "weather": true, "quality": "eco",
            "widget_glass": true, "pause_on_battery": false, "refraction": 33,
            "finishes": {"local": {"music":"crystal"}}}
    }));
    studio(&mut editor, Edit::Open(Some(Element::Weather)));
    let current = |editor: &ProfilesEditor| -> Preferences {
        serde_json::from_value(member(&draft(editor).profile, "/rain").unwrap()).unwrap()
    };
    for mode in GlassMode::ALL {
        let pick = Pick::Glass(Some(mode));
        assert!(editor.studio_choices().iter().any(|choice| choice.pick == pick));
        assert!(editor.picked(Element::Wallpaper, &pick).is_none());
        studio(&mut editor, Edit::Pick(Element::Weather, pick));
        let prefs = current(&editor);
        assert_eq!(prefs.active_glass().unwrap().mode, mode);
        assert!(!prefs.weather && !prefs.widget_glass && !prefs.pause_on_battery);
        assert_eq!(prefs.quality, crate::rain::Quality::Eco);
        assert_eq!(prefs.refraction, 33);
        assert_eq!(prefs.finishes.individual(crate::drawer::Widget::Music).unwrap().mode, GlassMode::Crystal);
        assert_eq!(draft(&editor).profile.domains().into_iter().collect::<BTreeSet<_>>(), [Domain::WidgetStyle].into());
    }
    let prism = current(&editor);
    studio(&mut editor, Edit::Pick(Element::Weather, Pick::Glass(None)));
    let classic = current(&editor);
    assert!(classic.enabled && classic.effect == crate::rain::Effect::Lens);
    assert!(classic.glass.is_none());
    assert_eq!(classic.finishes, prism.finishes);
    studio(&mut editor, Edit::Undo);
    assert_eq!(current(&editor), prism);
    studio(&mut editor, Edit::Pick(Element::Weather, Pick::Weather("snow")));
    assert_eq!(current(&editor).effect, crate::rain::Effect::Snow);
    assert_eq!(current(&editor).finishes, prism.finishes);
    studio(&mut editor, Edit::Undo);
    assert_eq!(current(&editor), prism);
    assert_eq!(desk.desktop(), original);
}

#[test]
fn glass_picker_names_the_active_stock_finish_once() {
    use crate::rain::{Effect, Glass, GlassMode, Preferences};
    let desk = Desk::new("active-lens");
    let mut editor = desk.editor();
    let prefs = Preferences {
        enabled: true,
        effect: Effect::Lens,
        glass: Some(Glass::default().preset(GlassMode::Prism)),
        ..Default::default()
    };
    studio(&mut editor, Edit::Start(Start::Plain));
    editor.studio.as_mut().unwrap().desktop.widget_style = Some(json!({"rain": prefs}));
    studio(&mut editor, Edit::Open(Some(Element::Weather)));
    let options = editor.studio_choices();
    let mut matching = options.iter().filter(|c| c.title == "Prism");
    let current = matching.next().unwrap();
    assert_eq!(current.pick, Pick::Desktop);
    assert_eq!(current.source, "From my desktop");
    assert!(matching.next().is_none());
    assert!(options.iter().any(|c| c.pick == Pick::Glass(None)));
    assert!(options.iter().any(|c| c.pick == Pick::Leave));
    studio(&mut editor, Edit::Pick(Element::Weather, Pick::Desktop));
    assert_eq!(member(&draft(&editor).profile, "/rain"), Some(json!(prefs)));
}

#[test]
fn each_picker_sets_exactly_its_element() {
    let desk = Desk::new("pickers");
    let mut editor = desk.editor();
    studio(&mut editor, Edit::Start(Start::Plain));
    let mut checked = 0;
    for element in Element::ALL {
        studio(&mut editor, Edit::Open(Some(element)));
        let choices = editor.studio_choices().to_vec();
        assert!(!choices.is_empty(), "{element:?} has choices");
        assert!(
            choices.iter().any(|choice| choice.pick == Pick::Desktop),
            "{element:?} offers your desktop"
        );
        let before = draft(&editor).profile.clone();
        for choice in &choices {
            let after = editor
                .picked(element, &choice.pick)
                .unwrap_or_else(|| panic!("{element:?} {:?}", choice.pick));
            assert_eq!(after, choice.profile, "{element:?} {:?}", choice.pick);
            assert_eq!(after.name, before.name);
            assert_eq!(after.description, before.description);
            for other in Element::ALL.into_iter().filter(|other| *other != element) {
                assert!(
                    other.same(&before, &after),
                    "{element:?} {:?} changed {other:?}",
                    choice.pick
                );
            }
            match &choice.pick {
                Pick::Desktop => assert!(element.same(&after, draft(&editor).desktop())),
                Pick::Look(selection) => {
                    let source = editor.look(selection).unwrap();
                    assert!(element.same(&after, source), "{element:?} {selection:?}");
                }
                Pick::Leave => {
                    assert_eq!(choice.title, "Skip this part");
                    assert!(!element.has(&after));
                }
                _ => {}
            }
            checked += 1;
        }
        // Picking through the editor keeps to the element, too.
        let last = choices.last().unwrap().pick.clone();
        studio(&mut editor, Edit::Pick(element, last.clone()));
        let after = draft(&editor).profile.clone();
        for other in Element::ALL.into_iter().filter(|other| *other != element) {
            assert!(
                other.same(&before, &after),
                "{element:?} {last:?} {other:?}"
            );
        }
    }
    assert!(checked > 40, "{checked} choices checked");
}

#[test]
fn from_my_desktop_takes_the_current_value() {
    let desk = Desk::new("from-desktop");
    let mut editor = desk.editor();
    studio(&mut editor, Edit::Start(Start::Plain));
    for element in [
        Element::Dock,
        Element::Panel,
        Element::Font,
        Element::Colors,
    ] {
        studio(&mut editor, Edit::Pick(element, Pick::Desktop));
        let draft = draft(&editor);
        assert!(element.same(&draft.profile, draft.desktop()), "{element:?}");
    }
    let dock = draft(&editor).profile.dock.clone().expect("a dock");
    assert_eq!(
        serde_json::to_value(&dock).unwrap()["size"],
        "L",
        "the desktop's dock size"
    );
    // A change to the desktop after the studio opened is not taken.
    desk.fixture.user(DOCK, "size", "S");
    studio(&mut editor, Edit::Pick(Element::Dock, Pick::Desktop));
    assert_eq!(draft(&editor).profile.dock, Some(dock));
}

#[test]
fn matching_widgets_changes_only_the_color_of_each_existing_bar_in_one_step() {
    let desk = Desk::new("match-bars");
    let mut editor = desk.editor();
    let before = desk.desktop();
    studio(&mut editor, Edit::Start(Start::Plain));
    assert_eq!(
        editor.studio_bar_action(),
        Some(("Match bars to widgets", true))
    );
    studio(&mut editor, Edit::MatchBars);
    let matched = draft(&editor).profile.clone();
    let dock = matched.dock.as_ref().unwrap();
    let panel = matched.panel.as_ref().unwrap();
    assert!(dock.colors_only() && panel.colors_only());
    assert_eq!(dock.background, panel.background);
    assert!(matches!(
        dock.background,
        Some(crate::desktop::panels::Background::Dark | crate::desktop::panels::Background::Light)
    ));
    assert!(panel.opacity >= dock.opacity);
    assert_eq!(matched.domains(), [Domain::Dock, Domain::Panel]);
    assert_eq!(
        editor.studio_bar_action(),
        Some(("Bar colors matched", false))
    );
    studio(&mut editor, Edit::MatchBars);
    studio(&mut editor, Edit::Undo);
    assert!(draft(&editor).profile.domains().is_empty());
    studio(&mut editor, Edit::Redo);
    assert_eq!(draft(&editor).profile, matched);
    assert_eq!(desk.desktop(), before);

    studio(&mut editor, Edit::Pick(Element::Dock, Pick::Desktop));
    let original = draft(&editor).profile.dock.clone().unwrap();
    studio(&mut editor, Edit::MatchBars);
    let mut expected = original;
    expected.background = dock.background.clone();
    expected.opacity = dock.opacity;
    assert_eq!(draft(&editor).profile.dock.as_ref(), Some(&expected));
    assert_eq!(desk.desktop(), before);

    // Undo the second match and the explicit layout, leaving only the
    // original color match. Applying it must leave applets and sizes alone.
    studio(&mut editor, Edit::Undo);
    studio(&mut editor, Edit::Undo);
    assert_eq!(draft(&editor).profile, matched);
    studio(&mut editor, Edit::Review(true));
    finish_theme(&mut editor);
    assert!(editor.can_apply());
    assert_eq!(editor.update(Message::Apply), Outcome::Changed);
    let mut reopened = desk.editor();
    let entries = reopened.latest().unwrap().change.entries();
    assert_eq!(entries.len(), 4, "{entries:?}");
    let keys = [DOCK, "com.system76.CosmicPanel.Panel"]
        .into_iter()
        .flat_map(|bar| ["background", "opacity"].map(move |key| (bar, key)));
    for (bar, key) in keys {
        assert!(
            entries
                .iter()
                .any(|entry| { entry.key.namespace() == bar && entry.key.key() == key })
        );
    }
    assert_eq!(reopened.update(Message::Undo), Outcome::Changed);
    assert!(reopened.latest().is_none());
    let cosmic = desk.fixture.0.join("config/cosmic");
    assert!(
        desk.desktop()
            .keys()
            .all(|path| { !path.starts_with(&cosmic) || before.contains_key(path) })
    );
    for (path, bytes) in before {
        assert_eq!(fs::read(path).unwrap(), bytes);
    }
}

#[test]
fn matching_and_islands_preserve_local_arrangements_and_respect_missing_bars() {
    use crate::desktop::panels::PanelKind;
    let desk = Desk::new("island-choices");
    desk.fixture
        .system("com.system76.CosmicPanel", "entries", r#"["Panel"]"#);
    let mut absent = desk.editor();
    studio(&mut absent, Edit::Start(Start::Plain));
    assert_eq!(absent.studio_panel_grouped(), None);
    studio(&mut absent, Edit::PanelIslands(true));
    assert!(draft(&absent).profile.panel.is_none());
    studio(&mut absent, Edit::MatchBars);
    assert!(draft(&absent).profile.dock.is_none());

    crate::desktop::islands::fixture_installed(&desk.fixture.0);
    let key = crate::desktop::islands::key(PanelKind::Panel);
    let mut current = dock_islands_core::Settings {
        gap: 26,
        ..Default::default()
    };
    current.default_layout.together.position = 3200;
    current
        .outputs
        .insert("DP-1".into(), current.default_layout.clone());
    desk.fixture.user(
        key.namespace(),
        key.key(),
        &ron::to_string(&current).unwrap(),
    );
    let mut editor = desk.editor();
    let original = desk.desktop();
    studio(&mut editor, Edit::Start(Start::Plain));
    assert_eq!(editor.studio_panel_grouped(), Some(false));
    studio(&mut editor, Edit::PanelIslands(true));
    assert_eq!(editor.studio_panel_grouped(), Some(true));
    studio(&mut editor, Edit::MatchBars);
    let bar = draft(&editor).profile.panel.as_ref().unwrap();
    let islands = bar.islands.as_ref().unwrap();
    assert!(islands.enabled && islands.outputs.is_empty());
    assert!(bar.background.is_some());
    assert_eq!(islands.gap, 26);
    let planned = editor
        .preview()
        .unwrap()
        .bars
        .iter()
        .find(|b| b.kind() == PanelKind::Panel)
        .unwrap()
        .islands();
    let planned = planned.known().unwrap();
    assert_eq!(planned.outputs, current.outputs);
    assert_eq!(planned.default_layout, current.default_layout);
    assert_eq!(desk.desktop(), original);
    studio(&mut editor, Edit::Undo);
    assert_eq!(editor.studio_panel_grouped(), Some(true));
    studio(&mut editor, Edit::Undo);
    assert_eq!(editor.studio_panel_grouped(), Some(false));

    desk.fixture
        .system("com.system76.CosmicPanel.Panel", "anchor", "Left");
    let mut vertical = desk.editor();
    studio(&mut vertical, Edit::Start(Start::Plain));
    assert_eq!(vertical.studio_panel_grouped(), None);
}

#[test]
fn text_history_groups_keystrokes_and_rejects_stale_redo() {
    let desk = Desk::new("text-history");
    let mut editor = desk.editor();
    studio(&mut editor, Edit::Start(Start::Plain));
    let initial = draft(&editor).profile.clone();
    for name in ["", "N", "Ni", "Night"] {
        studio(&mut editor, Edit::Name(name.into()));
    }
    for line in ["By", "By the lake"] {
        studio(&mut editor, Edit::Description(line.into()));
    }
    assert_eq!(draft(&editor).undo.len(), 2);
    draft(&editor).validate().unwrap();
    studio(&mut editor, Edit::Undo);
    assert!(draft(&editor).profile.description.is_none());
    assert_eq!(draft(&editor).profile.name, "Night");
    studio(&mut editor, Edit::Undo);
    assert_eq!(draft(&editor).profile, initial);
    studio(&mut editor, Edit::Redo);
    studio(&mut editor, Edit::Name("Afterglow".into()));
    assert!(!draft(&editor).can_redo());
    studio(&mut editor, Edit::Undo);
    assert_eq!(draft(&editor).profile.name, "Night");
}

#[test]
fn undo_redo_and_discard_move_only_the_draft() {
    let desk = Desk::new("undo");
    let mut editor = desk.editor();
    studio(&mut editor, Edit::Start(Start::Plain));
    let opened = draft(&editor).profile.clone();
    assert!(!draft(&editor).can_undo());
    studio(
        &mut editor,
        Edit::Pick(Element::Weather, Pick::Weather("fog")),
    );
    studio(&mut editor, Edit::Pick(Element::Windows, Pick::Corners(2)));
    let edited = draft(&editor).profile.clone();
    studio(&mut editor, Edit::Undo);
    studio(&mut editor, Edit::Undo);
    assert_eq!(draft(&editor).profile, opened);
    assert!(draft(&editor).can_redo());
    studio(&mut editor, Edit::Redo);
    studio(&mut editor, Edit::Redo);
    assert_eq!(draft(&editor).profile, edited);
    assert!(draft(&editor).dirty());
    studio(&mut editor, Edit::Discard);
    assert_eq!(draft(&editor).profile, opened);
    assert!(!draft(&editor).dirty());
    // Discard is one step back, too.
    studio(&mut editor, Edit::Undo);
    assert_eq!(draft(&editor).profile, edited);
}

#[test]
fn save_save_as_rename_duplicate_and_delete_go_through_the_library() {
    let desk = Desk::new("library");
    let before = desk.desktop();
    let mut editor = desk.editor();
    studio(&mut editor, Edit::Start(Start::Desktop));
    studio(&mut editor, Edit::Name("Studio look".into()));
    studio(&mut editor, Edit::Save);
    let first = draft(&editor).saved().expect("saved as a new look");
    assert!(!draft(&editor).dirty());
    let looks = saved(&editor);
    assert_eq!(looks.len(), 1);
    assert_eq!(looks[0].0, first);
    assert_eq!(stored(&looks[0].1), stored(&draft(&editor).profile));

    // Save writes the edits into the same look.
    studio(
        &mut editor,
        Edit::Pick(Element::Weather, Pick::Weather("rain")),
    );
    assert!(draft(&editor).dirty());
    studio(&mut editor, Edit::Save);
    assert!(!draft(&editor).dirty());
    let looks = saved(&editor);
    assert_eq!(looks.len(), 1);
    assert_eq!(stored(&looks[0].1), stored(&draft(&editor).profile));

    // Save as new keeps the first look and edits the new one.
    studio(&mut editor, Edit::Name("Second look".into()));
    studio(&mut editor, Edit::SaveAsNew);
    let second = draft(&editor).saved().unwrap();
    assert_ne!(second, first);
    let names: Vec<String> = saved(&editor).into_iter().map(|(_, p)| p.name).collect();
    assert_eq!(names, ["Second look", "Studio look"]);

    // Rename renames the saved look, keeping its other parts as saved.
    studio(&mut editor, Edit::Pick(Element::Windows, Pick::Corners(2)));
    studio(&mut editor, Edit::Name("Renamed look".into()));
    assert!(draft(&editor).renamed());
    studio(&mut editor, Edit::Rename);
    let stored = ProfileLibrary::new(editor.store().unwrap())
        .load(&second)
        .unwrap();
    assert_eq!(stored.name, "Renamed look");
    assert!(Element::Windows.same(&stored, &looks[0].1));
    assert!(draft(&editor).dirty(), "the corner change is still unsaved");

    // Duplicate stores a copy with the unsaved edits and edits the copy.
    studio(&mut editor, Edit::Duplicate);
    let copy = draft(&editor).saved().unwrap();
    assert!(copy != first && copy != second);
    assert_eq!(draft(&editor).profile.name, "Renamed look copy");
    assert!(!draft(&editor).dirty());
    assert_eq!(saved(&editor).len(), 3);

    // Delete asks first, then removes only the look being edited.
    studio(&mut editor, Edit::Delete(false));
    assert!(draft(&editor).confirm_delete);
    assert_eq!(saved(&editor).len(), 3, "asking deletes nothing");
    studio(&mut editor, Edit::Delete(true));
    assert!(editor.studio.is_none(), "the studio closes");
    let left: Vec<ProfileId> = saved(&editor).into_iter().map(|(id, _)| id).collect();
    assert!(left.contains(&first) && left.contains(&second) && !left.contains(&copy));

    // A saved look opens for editing as itself.
    studio(&mut editor, Edit::Start(Start::Saved(first.clone())));
    assert_eq!(draft(&editor).saved(), Some(first));
    assert_eq!(draft(&editor).profile.name, "Studio look");
    assert!(!draft(&editor).dirty());
    assert_eq!(
        desk.desktop(),
        before,
        "the library never touches the desktop"
    );
}

#[test]
fn a_curated_look_opens_as_a_copy() {
    let desk = Desk::new("curated");
    let mut editor = desk.editor();
    editor.update(Message::Select(Selection::Preset(profiles::CLEAN.into())));
    let name = editor.profile().unwrap().name.clone();
    studio(&mut editor, Edit::Start(Start::Selected));
    assert_eq!(draft(&editor).saved(), None);
    assert_eq!(draft(&editor).profile.name, format!("{name} copy"));
    studio(&mut editor, Edit::Save);
    assert!(draft(&editor).saved().is_some(), "Save stores a new look");
    assert_eq!(saved(&editor).len(), 1);
}

#[test]
fn make_built_in_refuses_personal_wallpapers_and_writes_a_clean_file() {
    let desk = Desk::new("built-in");
    let before = desk.desktop();
    let mut editor = desk.editor();
    studio(&mut editor, Edit::Start(Start::Desktop));
    studio(&mut editor, Edit::Name("Studio harbor".into()));
    let mut personal = draft(&editor).profile.clone();
    personal.wallpaper = Some(
        serde_json::from_value(json!({
            "background": {"source": {"image": "/home/someone/Pictures/cat.jpg"}, "fit": "fill"}
        }))
        .unwrap(),
    );
    editor.studio.as_mut().unwrap().profile = personal;
    studio(&mut editor, Edit::MakeBuiltIn);
    let folder = desk.fixture.0.join(".local/share/halcyon/built-in-looks");
    assert!(matches!(
        draft(&editor).built,
        Some(Built::Refused {
            wallpaper: true,
            ..
        })
    ));
    assert!(!folder.exists(), "nothing written");
    assert!(matches!(
        studio(&mut editor, Edit::MakeBuiltInAs),
        Outcome::None
    ));

    // A Halcyon wallpaper makes it shippable; personal data stays out.
    studio(
        &mut editor,
        Edit::Pick(Element::Wallpaper, Pick::Wallpaper("halcyon-ridge")),
    );
    assert_eq!(draft(&editor).built, None, "a new edit clears the result");
    studio(&mut editor, Edit::MakeBuiltIn);
    let Some(Built::Written { path, .. }) = draft(&editor).built.clone() else {
        panic!("expected a written file, got {:?}", draft(&editor).built);
    };
    assert_eq!(path, folder.join("studio-harbor.json"));
    let text = fs::read_to_string(&path).unwrap();
    assert!(!text.contains("SENTINEL") && !text.contains("/home/"));
    let shipped = profiles::parse_built_in("studio-harbor", &text).unwrap();
    assert_eq!(shipped.name, "Studio harbor");
    assert_eq!(bundled(&shipped).as_deref(), Some("halcyon-ridge"));
    assert_eq!(
        studio(&mut editor, Edit::CopyPath),
        Outcome::Copy(path.display().to_string())
    );

    // Make built-in as a file asks where, inside the fixture.
    match studio(&mut editor, Edit::MakeBuiltInAs) {
        Outcome::Dialog(Request::Export {
            id,
            file_name,
            bytes,
            confine,
        }) => {
            assert_eq!(file_name, "studio-harbor.json");
            assert_eq!(String::from_utf8(bytes).unwrap(), text);
            assert_eq!(confine.as_deref(), Some(desk.fixture.0.as_path()));
            let chosen = desk.fixture.0.join("chosen.json");
            editor.update(Message::Exported(id, Ok(Some(chosen.clone()))));
            assert!(matches!(
                &draft(&editor).built,
                Some(Built::Written { path, .. }) if *path == chosen
            ));
        }
        other => panic!("expected an export dialog, got {other:?}"),
    }
    assert_eq!(desk.desktop(), before, "the desktop is untouched");
}

#[test]
fn the_draft_survives_a_parked_preview() {
    let desk = Desk::new("parked");
    let mut editor = desk.editor();
    studio(&mut editor, Edit::Start(Start::Plain));
    studio(
        &mut editor,
        Edit::Pick(Element::Weather, Pick::Weather("snow")),
    );
    studio(&mut editor, Edit::Open(Some(Element::Weather)));
    let draft_before = draft(&editor).clone();
    let json = serde_json::to_string(&draft_before).unwrap();
    let back: Draft = serde_json::from_str(&json).unwrap();
    assert_eq!(back, draft_before);
    assert!(back.validate().is_ok());
}

#[test]
fn icon_shape_and_folder_choices_set_exactly_the_shape_and_tint() {
    use crate::desktop::icon_packs::overlay::{self, Shape};
    let desk = Desk::new("icon-shape");
    let mut editor = desk.editor();
    studio(&mut editor, Edit::Start(Start::Desktop));
    studio(&mut editor, Edit::Open(Some(Element::Icons)));
    let choices = editor.studio_choices().to_vec();
    // The picker offers every shape and both folder choices, each a tile,
    // and never Halcyon's overlay.
    for shape in Shape::ALL {
        let tile = choices
            .iter()
            .find(|choice| choice.pick == Pick::IconShape(shape))
            .unwrap_or_else(|| panic!("{shape:?} offered"));
        assert_eq!(tile.title, shape.title());
        assert_eq!(tile.source, "App icon shape");
    }
    for tint in [true, false] {
        assert!(
            choices
                .iter()
                .any(|choice| choice.pick == Pick::FolderTint(tint))
        );
    }
    assert!(!choices.iter().any(|choice| matches!(
        &choice.pick,
        Pick::IconTheme(id) if overlay::is_overlay(id)
    )));
    let appearance =
        |editor: &ProfilesEditor| draft(editor).profile.appearance.clone().unwrap_or_default();
    let before = appearance(&editor);
    studio(
        &mut editor,
        Edit::Pick(Element::Icons, Pick::IconShape(Shape::Squircle)),
    );
    let shaped = appearance(&editor);
    assert_eq!(shaped.icon_shape, Some(Shape::Squircle));
    assert_eq!(
        AppearanceLook {
            icon_shape: before.icon_shape,
            ..shaped.clone()
        },
        before,
        "only the shape changed"
    );
    studio(
        &mut editor,
        Edit::Pick(Element::Icons, Pick::FolderTint(true)),
    );
    let tinted = appearance(&editor);
    assert_eq!(tinted.folder_tint, Some(true));
    assert_eq!(
        AppearanceLook {
            folder_tint: shaped.folder_tint,
            ..tinted.clone()
        },
        shaped,
        "only the tint changed"
    );
    // The tile and its words show both.
    let style = editor.icon_style_of(&draft(&editor).profile);
    assert_eq!(style.shape, Shape::Squircle);
    assert!(style.tint);
    let choices = editor.studio_choices().to_vec();
    let selected = |pick: Pick| {
        choices
            .iter()
            .find(|choice| choice.pick == pick)
            .unwrap()
            .selected
    };
    assert!(selected(Pick::IconShape(Shape::Squircle)));
    assert!(!selected(Pick::IconShape(Shape::Circle)));
    assert!(selected(Pick::FolderTint(true)));
    assert_eq!(
        crate::settings::profiles::icon_art::words(&style),
        ["squircle", "accent folders"]
    );
    // A theme choice keeps the shape and tint.
    studio(
        &mut editor,
        Edit::Pick(Element::Icons, Pick::IconTheme("Pop".into())),
    );
    let themed = appearance(&editor);
    assert_eq!(themed.icon_theme.as_deref(), Some("Pop"));
    assert_eq!(
        (themed.icon_shape, themed.folder_tint),
        (Some(Shape::Squircle), Some(true))
    );
    // Leave as is clears all three.
    studio(&mut editor, Edit::Pick(Element::Icons, Pick::Leave));
    let left = appearance(&editor);
    assert_eq!(
        (left.icon_theme, left.icon_shape, left.folder_tint),
        (None, None, None)
    );
}

#[test]
fn make_built_in_keeps_the_icon_shape_and_tint() {
    use crate::desktop::icon_packs::overlay::Shape;
    let desk = Desk::new("built-in-icons");
    let mut editor = desk.editor();
    studio(&mut editor, Edit::Start(Start::Desktop));
    studio(&mut editor, Edit::Name("Shaped harbor".into()));
    studio(
        &mut editor,
        Edit::Pick(Element::Wallpaper, Pick::Wallpaper("halcyon-ridge")),
    );
    for pick in [
        Pick::IconTheme("Cosmic".into()),
        Pick::IconShape(Shape::Circle),
        Pick::FolderTint(true),
    ] {
        studio(&mut editor, Edit::Pick(Element::Icons, pick));
    }
    studio(&mut editor, Edit::MakeBuiltIn);
    let Some(Built::Written { path, .. }) = draft(&editor).built.clone() else {
        panic!("expected a written file, got {:?}", draft(&editor).built);
    };
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains("\"icon_shape\": \"circle\""), "{text}");
    assert!(!text.contains("Halcyon-Shaped"));
    let shipped = profiles::parse_built_in("shaped-harbor", &text).unwrap();
    assert_eq!(
        shipped.version, 22,
        "an icon-only change stays portable to version 22"
    );
    let look = shipped.appearance.as_ref().unwrap();
    assert_eq!(look.icon_theme.as_deref(), Some("Cosmic"));
    assert_eq!(look.icon_shape, Some(Shape::Circle));
    assert_eq!(look.folder_tint, Some(true));
    assert!(
        crate::desktop::profiles::built_in::fallbacks(&shipped).is_empty(),
        "nothing to install on Cosmic"
    );
}

#[test]
fn visual_card_changes_save_apply_and_undo_without_capturing_personal_data() {
    use crate::drawer::Widget;
    use crate::rain::GlassMode;
    use crate::settings::visual::{Change, Dial};

    let desk = Desk::new("visual-look");
    let before = desk.desktop();
    let mut editor = desk.editor();
    studio(&mut editor, Edit::Start(Start::Plain));
    for change in [
        Change::Glass(None, Some(GlassMode::SmokedGlass)),
        Change::Glass(Some(Widget::Clock), Some(GlassMode::FrostedSilk)),
        Change::Set(Dial::Color, 21, Some(Widget::Clock)),
        Change::Shadow(Some(crate::desktop_theme::Shadow::Glow)),
        Change::Set(Dial::Radius, 19, None),
        Change::Set(Dial::Outline, 16, None),
        Change::Font(true, Some("Noto Sans".into())),
        Change::Match([54, 98, 207], false),
        Change::Surface(Some(crate::desktop_theme::Surface::Transparent)),
    ] {
        studio(&mut editor, Edit::Paint(change));
        assert!(
            !matches!(editor.notice, Some(Notice::Error(_))),
            "{:?}",
            editor.notice
        );
    }
    let painted = draft(&editor).profile.clone();
    assert_eq!(
        painted.domains().into_iter().collect::<Vec<_>>(),
        vec![Domain::WidgetStyle]
    );
    assert!(
        !serde_json::to_string(&painted)
            .unwrap()
            .contains("SENTINEL")
    );
    assert_eq!(
        member(&painted, "/appearance/corner_radius"),
        Some(json!(19))
    );
    assert_eq!(
        member(&painted, "/appearance/color_policy"),
        Some(json!("wallpaper"))
    );
    let prefs: crate::rain::Preferences =
        serde_json::from_value(member(&painted, "/rain").unwrap()).unwrap();
    assert_eq!(prefs.active_glass().unwrap().mode, GlassMode::SmokedGlass);
    let clock = prefs.finishes.individual(Widget::Clock).unwrap();
    assert_eq!((clock.mode, clock.tint), (GlassMode::FrostedSilk, 21));
    studio(&mut editor, Edit::Paint(Change::Set(Dial::Blur, 33, None)));
    assert_eq!(draft(&editor).profile, painted);
    assert!(matches!(editor.notice, Some(Notice::Error(_))));
    studio(&mut editor, Edit::Name("Under the stars".into()));
    studio(&mut editor, Edit::Save);
    let stored = saved(&editor).pop().unwrap().1;
    assert_eq!(stored.widget_style, painted.widget_style);
    assert_eq!(desk.desktop(), before);
    studio(&mut editor, Edit::Review(true));
    finish_theme(&mut editor);
    assert!(editor.can_apply());
    assert_eq!(editor.update(Message::Apply), Outcome::Changed);
    let json: Json = serde_json::from_slice(&fs::read(&desk.config).unwrap()).unwrap();
    assert_eq!(json["appearance"]["widget_shadow"], "glow");
    assert_eq!(json["appearance"]["surface"], "transparent");
    let active = crate::config::Config::from_saved_value(json.clone()).unwrap();
    assert!(active.borderless_widgets());
    assert_eq!(active.rain.finishes.individual(Widget::Clock), Some(clock));
    assert_eq!(json["appearance"]["border_opacity"], 16);
    assert_eq!(json["location"]["name"], "SENTINEL");
    assert_eq!(editor.update(Message::Undo), Outcome::Changed);
    let restored: Json = serde_json::from_slice(&fs::read(&desk.config).unwrap()).unwrap();
    assert_eq!(restored, serde_json::from_str::<Json>(PREFERENCES).unwrap());
}
