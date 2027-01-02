//! First-run setup through the production Settings view in the headless
//! renderer, on a private fixture desktop: every screen at the smallest and
//! a common window size, a look and dock choices applied live, Cancel
//! putting the desktop back and Finish keeping it.
use super::*;
use crate::native_test::Native;
use cosmic::iced::{Event, mouse};

const DOCK: &str = "com.system76.CosmicPanel.Dock";
const PANEL: &str = "com.system76.CosmicPanel.Panel";

fn child(name: &str) -> bool {
    if std::env::var("DESKTOP_CARDS_WIZARD_TEST").as_deref() == Ok(name) {
        return false;
    }
    let root = std::env::temp_dir().join(format!("cards-wizard-{}-{name}", std::process::id()));
    for dir in ["config", "data", "cache", "state", "desktop"] {
        std::fs::create_dir_all(root.join(dir)).unwrap();
    }
    std::fs::write(root.join("config.json"), "{}").unwrap();
    let result = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            &format!("settings::wizard_tests::{name}"),
            "--include-ignored",
            "--nocapture",
        ])
        .env("DESKTOP_CARDS_WIZARD_TEST", name)
        .env("DESKTOP_CARDS_CONFIG", root.join("config.json"))
        .env("DESKTOP_CARDS_DESKTOP_ROOT", root.join("desktop"))
        .env("XDG_CONFIG_HOME", root.join("config"))
        .env("XDG_DATA_HOME", root.join("data"))
        .env("XDG_CACHE_HOME", root.join("cache"))
        .env("XDG_STATE_HOME", root.join("state"))
        .env("GSETTINGS_BACKEND", "memory")
        .output()
        .unwrap();
    std::fs::remove_dir_all(root).unwrap();
    if matches!(
        name,
        "responsiveness_probe" | "rendering_probe" | "widget_picker_probe"
    ) {
        eprint!("{}", String::from_utf8_lossy(&result.stdout));
    }
    assert!(
        result.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
    true
}

fn desktop_root() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var_os("DESKTOP_CARDS_DESKTOP_ROOT").unwrap())
}

/// A stock dock and panel, and the bundled wallpapers where the installer
/// puts them.
fn seed_desktop() {
    let system = |namespace: &str, key: &str, value: &str| {
        let path = desktop_root()
            .join("system/cosmic")
            .join(namespace)
            .join("v1")
            .join(key);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, value).unwrap();
    };
    system(
        "com.system76.CosmicPanel",
        "entries",
        "[\"Panel\",\"Dock\"]",
    );
    system(DOCK, "anchor", "Bottom");
    system(
        DOCK,
        "plugins_center",
        "Some([\"com.system76.CosmicAppList\"])",
    );
    system(PANEL, "anchor", "Top");
    system(
        PANEL,
        "plugins_wings",
        "Some(([\"com.system76.CosmicPanelWorkspacesButton\"], [\"com.system76.CosmicAppletTime\"]))",
    );
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    let bundled = crate::desktop::wallpaper::bundled_dir(&store);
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
}

/// The user's own value of a COSMIC key, if they have one.
fn user(namespace: &str, key: &str) -> Option<String> {
    std::fs::read_to_string(
        desktop_root()
            .join("config/cosmic")
            .join(namespace)
            .join("v1")
            .join(key),
    )
    .ok()
}

/// Scrolls the step body from the top so `id` sits above the footer.
fn reveal(app: &mut Settings, native: &mut Native, id: &str) {
    native.scroll(app.settings_view(), "wizard-body", 0.);
    let footer = native.bounds(app.settings_view(), "wizard-next");
    let bounds = native.bounds(app.settings_view(), id);
    let overflow = bounds.y + bounds.height - (footer.y - 60.);
    if overflow > 0. {
        native.scroll(app.settings_view(), "wizard-body", overflow);
    }
}

/// Most widgets, the sets and the order wait behind one row.
fn more_widgets(app: &mut Settings, native: &mut Native) {
    if native
        .try_bounds(app.settings_view(), "wizard-set-today")
        .is_none()
    {
        reveal(app, native, "wizard-more-widgets");
        click(app, native, "wizard-more-widgets");
    }
}

fn step_of(app: &Settings) -> Option<wizard::Step> {
    app.wizard.as_ref().map(|wizard| wizard.step)
}

fn click(app: &mut Settings, native: &mut Native, id: &str) {
    // Older setups follow the complete desktop themes in the gallery.
    // Only these require scrolling. Test theme buttons at their actual positions.
    if let Some(look) = id.strip_prefix("wizard-look-") {
        if look == "current" {
            native.scroll(app.settings_view(), "wizard-body", 0.);
        } else if !crate::desktop::profiles::STARTER_THEMES.contains(&look) {
            reveal(app, native, id);
        }
    }
    if step_of(app) == Some(wizard::Step::Widgets)
        && (id.starts_with("wizard-set-") || id.starts_with("wizard-widget-"))
    {
        if native.try_bounds(app.settings_view(), id).is_none() {
            more_widgets(app, native);
        }
        reveal(app, native, id);
    }
    let bounds = native
        .try_bounds(app.settings_view(), id)
        .unwrap_or_else(|| {
            panic!(
                "Missing {id} on {:?}: {:?}",
                step(app),
                native.all_text(app.settings_view())
            )
        });
    assert!(
        bounds.x >= 0.
            && bounds.x + bounds.width <= native.size.width
            && bounds.y >= 0.
            && bounds.y + bounds.height <= native.size.height,
        "{id} is off screen: {bounds:?}"
    );
    let point = bounds.center();
    for input in [
        mouse::Event::CursorMoved { position: point },
        mouse::Event::ButtonPressed(mouse::Button::Left),
        mouse::Event::ButtonReleased(mouse::Button::Left),
    ] {
        for message in native
            .event(app.settings_view(), Event::Mouse(input), point)
            .0
        {
            super::tests::send_settings(app, message);
        }
    }
}

fn open(size: Size) -> (Settings, Native) {
    OPEN_WIZARD.store(true, std::sync::atomic::Ordering::Relaxed);
    let (mut app, initial) = Settings::init(Core::default(), Page::Overview);
    if app.native_worker_needed() {
        super::tests::settle_settings(&mut app, initial);
    }
    let _ = app.update(Message::Resized(size));
    assert!(app.wizard.is_some());
    (app, Native::new(size))
}

/// A click whose message runs on the native worker, finished before returning.
fn click_worker(app: &mut Settings, native: &mut Native, id: &str) {
    let point = native.bounds(app.settings_view(), id).center();
    let mut messages = Vec::new();
    for event in [
        mouse::Event::CursorMoved { position: point },
        mouse::Event::ButtonPressed(mouse::Button::Left),
        mouse::Event::ButtonReleased(mouse::Button::Left),
    ] {
        messages.extend(
            native
                .event(app.settings_view(), Event::Mouse(event), point)
                .0,
        );
    }
    for message in messages {
        let task = app.update(message);
        super::tests::settle_settings(app, task);
    }
}

fn step(app: &Settings) -> wizard::Step {
    app.wizard.as_ref().unwrap().step
}

#[test]
fn quick_sets_are_reversible_widget_choices_on_any_theme() {
    use super::tests::send_settings;
    if child("quick_sets_are_reversible_widget_choices_on_any_theme") {
        return;
    }
    seed_desktop();
    let before = wizard::widgets::raw().unwrap();
    let (mut app, mut native) = open(Size::new(852., 432.));
    send_settings(&mut app, Message::Resized(Size::new(852., 480.)));
    for id in ["wizard-start", "wizard-look-sunwake", "wizard-next"] {
        click(&mut app, &mut native, id);
    }
    let initial = app.wizard.as_ref().unwrap();
    let bars = initial.bars;
    let positions = initial.widget_plan(&app.config).positions;
    more_widgets(&mut app, &mut native);
    check_setup_actions(
        &app,
        &mut native,
        &[
            "Use the Today widget set",
            "Use the Focus widget set",
            "Use the System widget set",
        ],
    );
    for set in wizard::widgets::Set::ALL {
        let id = format!("wizard-set-{}", set.title().to_ascii_lowercase());
        click(&mut app, &mut native, &id);
        let chosen = app.wizard.as_ref().unwrap();
        assert!(chosen.widgets.matches_set(set));
        assert_eq!(chosen.look, Some("sunwake"));
        assert_eq!(chosen.bars, bars);
        assert!(chosen.uses_cover_bars());
        let plan = chosen.widget_plan(&app.config);
        assert_eq!(plan.error, None);
        if set == wizard::widgets::Set::Today {
            assert_eq!(plan.visible, [Widget::Glance]);
        } else {
            assert_eq!(plan.visible, set.widgets());
        }
        native.capture(app.settings_view(), &cosmic::Theme::dark(), &id);
        assert!(native.overflowing_text(app.settings_view()).is_empty());
        send_settings(&mut app, Message::KeyboardUndo(false));
        let restored = app.wizard.as_ref().unwrap();
        assert!(restored.widgets.signature);
        assert_eq!(restored.widget_plan(&app.config).positions, positions);
    }
    click(&mut app, &mut native, "wizard-set-focus");
    check_setup_actions(
        &app,
        &mut native,
        &[
            "Reset to starting widgets",
            "Undo widget change",
            "Clear all widgets",
        ],
    );
    native.scroll(app.settings_view(), "wizard-body", 0.);
    let reset = native.bounds(app.settings_view(), "wizard-restore-widgets");
    assert!(reset.y + reset.height < native.bounds(app.settings_view(), "wizard-next").y);
    click(&mut app, &mut native, "wizard-restore-widgets");
    assert!(!app.wizard.as_ref().unwrap().widgets.customized);
    click(&mut app, &mut native, "wizard-widget-undo");
    assert!(
        app.wizard
            .as_ref()
            .unwrap()
            .widgets
            .matches_set(wizard::widgets::Set::Focus)
    );
    click(&mut app, &mut native, "wizard-widget-calendar");
    for _ in 0..3 {
        for tab in [wizard::Step::Arrange, wizard::Step::Widgets] {
            send_settings(&mut app, Message::Wizard(wizard::Message::Show(tab)));
        }
    }
    click(&mut app, &mut native, "wizard-back");
    assert_eq!(step(&app), wizard::Step::Look);
    click(&mut app, &mut native, "wizard-look-folio");
    click(&mut app, &mut native, "wizard-next");
    let switched = app.wizard.as_ref().unwrap();
    assert_eq!(switched.look, Some("folio"));
    assert!(switched.widgets.selected(Widget::Calendar));
    assert!(switched.widgets.selected(Widget::Focus));
    assert_eq!(
        switched.widget_plan(&app.config).positions["clock"],
        positions["clock"]
    );
    assert_eq!(wizard::widgets::raw().unwrap(), before);
}

#[test]
fn theme_to_widgets_personalizes_the_picture_before_one_apply() {
    if child("theme_to_widgets_personalizes_the_picture_before_one_apply") {
        return;
    }
    seed_desktop();
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    let before = wizard::widgets::raw().unwrap();
    let (mut app, mut native) = open(Size::new(1280., 800.));
    let capture = |app: &mut Settings, native: &mut Native, name: &str| {
        for (w, h) in [(820., 480.), (852., 532.), (1280., 800.)] {
            native.size = Size::new(w, h);
            let _ = app.update(Message::Resized(native.size));
            native.capture(
                app.settings_view(),
                &cosmic::Theme::dark(),
                &format!("guided-{name}-{w}"),
            );
            let overflow = native.overflowing_text(app.settings_view());
            assert!(overflow.is_empty(), "{name} {w}: {overflow:?}");
        }
    };
    for id in ["wizard-start", "wizard-look-halcyon-wing"] {
        click(&mut app, &mut native, id);
    }
    capture(&mut app, &mut native, "theme");
    click(&mut app, &mut native, "wizard-next");
    assert_eq!(step(&app), wizard::Step::Widgets);
    capture(&mut app, &mut native, "widgets");
    let original = app.wizard.as_ref().unwrap().widget_plan(&app.config);
    assert_eq!(original.visible, profiles::signature::WIDGETS);
    click(&mut app, &mut native, "wizard-widget-clock");
    let edited = app.wizard.as_ref().unwrap().widget_plan(&app.config);
    assert_eq!(edited.error, None);
    assert!(edited.visible.contains(&Widget::Clock));
    assert_eq!(edited.sizes, original.sizes);
    for (key, point) in &original.positions {
        assert_eq!(edited.positions.get(key), Some(point));
    }
    capture(&mut app, &mut native, "personalized");
    click(&mut app, &mut native, "wizard-widget-undo");
    assert!(app.wizard.as_ref().unwrap().widgets.signature);
    click(&mut app, &mut native, "wizard-widget-clock");
    click(&mut app, &mut native, "wizard-widget-clear");
    assert!(app.wizard.as_ref().unwrap().widgets.active().is_empty());
    click(&mut app, &mut native, "wizard-widget-undo");
    // Reset returns the widgets of the picture, not those of the old desktop.
    click(&mut app, &mut native, "wizard-restore-widgets");
    assert_eq!(
        app.wizard.as_ref().unwrap().widgets.active(),
        original.visible
    );
    click(&mut app, &mut native, "wizard-widget-undo");
    let resumed =
        wizard::Wizard::resume(&store, false, wizard::Bars::starter(false), true).unwrap();
    assert_eq!(resumed.widgets.active(), edited.visible);
    assert_eq!(resumed.widget_plan(&app.config).positions, edited.positions);
    click(&mut app, &mut native, "wizard-customize-bars");
    assert_eq!(step(&app), wizard::Step::Bars);
    click(&mut app, &mut native, "wizard-next");
    assert_eq!(step(&app), wizard::Step::Ready);
    capture(&mut app, &mut native, "review");
    assert_eq!(wizard::widgets::raw().unwrap(), before);
    click(&mut app, &mut native, "wizard-apply");
    assert_eq!(step(&app), wizard::Step::Done);
    let applied = Config::load();
    for (key, position) in edited.positions {
        assert_eq!(applied.widget_positions[&key], position);
    }
    click(&mut app, &mut native, "wizard-undo");
    assert_eq!(wizard::widgets::raw().unwrap(), before);
}

fn check_setup_actions(app: &Settings, native: &mut Native, labels: &[&str]) {
    use iced_accessibility::accesskit::Role;
    let nodes = native.a11y(app.settings_view());
    for label in labels {
        assert!(
            nodes.iter().any(|(role, name, _)| {
                *role == Role::Button && name.as_deref() == Some(*label)
            }),
            "Missing setup action {label}: {nodes:?}"
        );
    }
}

#[test]
fn onboarding_full_display_explains_and_recovers_without_discarding_choices() {
    if child("onboarding_full_display_explains_and_recovers_without_discarding_choices") {
        return;
    }
    seed_desktop();
    use crate::displays::{
        OutputEvent,
        test_support::{Wire, info},
    };
    let wire = Wire::new();
    for size in [Size::new(820., 600.), Size::new(1280., 800.)] {
        Config::save_changes(json!({
            "enabled_widgets":["clock"], "glance":{"enabled":false},
            "notes":{"enabled":false}, "widget_sizes":{"clock":[730.,430.]}
        }))
        .unwrap();
        let baseline = wizard::widgets::raw().unwrap();
        let (mut app, mut native) = open(size);
        let _ = app.update(Message::DisplayOutput(
            OutputEvent::Created(Some(info(Some("A"), (800, 600)))),
            wire.output(1),
        ));
        let _ = app.update(Message::Wizard(wizard::Message::Show(
            wizard::Step::Widgets,
        )));
        reveal(&mut app, &mut native, "wizard-widget-notes");
        click(&mut app, &mut native, "wizard-widget-notes");
        assert!(
            app.wizard
                .as_ref()
                .unwrap()
                .widget_plan(&app.config)
                .error
                .is_some()
        );
        let warning = native.bounds(app.settings_view(), "wizard-step-error");
        let footer = native.bounds(app.settings_view(), "wizard-next");
        assert!(
            warning.y >= 0. && warning.y + warning.height <= footer.y,
            "The error is visible above the footer: {warning:?}, {footer:?}"
        );
        native.scroll(app.settings_view(), "wizard-body", 1000.);
        assert_eq!(
            warning,
            native.bounds(app.settings_view(), "wizard-step-error")
        );
        native.capture(
            app.settings_view(),
            &window_style::current(&app.config),
            &format!("wizard-full-display-{}", size.width),
        );
        // A direct request cannot move on or write the invalid layout.
        let _ = app.update(Message::Wizard(wizard::Message::Next));
        assert_eq!(step(&app), wizard::Step::Widgets);
        assert_eq!(wizard::widgets::raw().unwrap(), baseline);
        let draft = &app.wizard.as_ref().unwrap().widgets;
        assert!(draft.selected(Widget::Clock) && draft.selected(Widget::Notes));
        native.scroll(app.settings_view(), "wizard-body", 0.);
        click(&mut app, &mut native, "wizard-widget-clock");
        assert!(
            app.wizard
                .as_ref()
                .unwrap()
                .widget_plan(&app.config)
                .error
                .is_none()
        );
        click(&mut app, &mut native, "wizard-next");
        assert_eq!(step(&app), wizard::Step::Ready);
        assert_eq!(wizard::widgets::raw().unwrap(), baseline, "still staged");
        click(&mut app, &mut native, "wizard-apply");
        assert_eq!(step(&app), wizard::Step::Done);
        assert!(Config::load().notes.enabled);
        assert!(!Config::load().widget_visible(Widget::Clock));
        click(&mut app, &mut native, "wizard-undo");
        assert_eq!(step(&app), wizard::Step::Done);
        assert!(app.wizard.as_ref().unwrap().undone);
        assert_eq!(Config::load().widget_sizes["clock"], [730., 430.]);
        assert!(!Config::load().notes.enabled);
        // Close setup leaves the desktop as it is and keeps the choices.
        click(&mut app, &mut native, "wizard-close");
        assert!(app.wizard.is_none());
        assert!(app.setup_kept);
        assert!(!Config::load().notes.enabled);

        // Explicit Resume returns to the editable review straight away. An
        // automatic restart can still show the receipt until it is dismissed.
        super::tests::send_settings(
            &mut app,
            Message::ResumeKept(super::navigation::KeptTarget::SetupChoices),
        );
        assert_eq!(step(&app), wizard::Step::Ready);
        let draft = &app.wizard.as_ref().unwrap().widgets;
        assert!(draft.pending && draft.selected(Widget::Notes));
        assert!(!draft.selected(Widget::Clock));
        assert!(!Config::load().notes.enabled);
        drop(app);
        wizard::Wizard::forget(&crate::desktop::DesktopStore::from_env().unwrap());
    }
}

/// Measure construction of the live picker independently of screenshot
/// readback and desktop writes. Use the median across warm batches.
#[test]
#[ignore]
fn widget_picker_probe() {
    if child("widget_picker_probe") {
        return;
    }
    seed_desktop();
    let (mut app, mut native) = open(Size::new(1280., 800.));
    for id in [
        "wizard-start",
        "wizard-look-halcyon-wing",
        "wizard-next",
        "wizard-widget-clock",
    ] {
        click(&mut app, &mut native, id);
    }
    for (label, stage) in [
        ("widgets", wizard::Step::Widgets),
        ("order", wizard::Step::Arrange),
        ("review", wizard::Step::Ready),
    ] {
        app.wizard.as_mut().unwrap().step = stage;
        drop(app.settings_view());
        let mut times = [0_u128; 7];
        for sample in &mut times {
            let start = std::time::Instant::now();
            for _ in 0..32 {
                drop(std::hint::black_box(app.settings_view()));
            }
            *sample = start.elapsed().as_micros();
        }
        times.sort();
        println!(
            "PERF {label} median view build: {:.1} µs",
            times[3] as f64 / 32.
        );
    }
}

/// Explicit diagnostic, not a wall-time CI assertion. Uses an isolated desktop
/// and the real widget tree; software-rendered timings are not GPU frame rates.
#[test]
#[ignore]
fn responsiveness_probe() {
    if child("responsiveness_probe") {
        return;
    }
    seed_desktop();
    let measure = |label: &str, f: &mut dyn FnMut()| {
        let start = std::time::Instant::now();
        f();
        println!(
            "PERF {label}: {:.3} ms",
            start.elapsed().as_secs_f64() * 1000.
        );
    };
    let start = std::time::Instant::now();
    let (mut app, mut native) = open(Size::new(1280., 800.));
    println!(
        "PERF init_and_renderer: {:.3} ms",
        start.elapsed().as_secs_f64() * 1000.
    );
    let theme = window_style::current(&app.config);
    measure("welcome_cold_view", &mut || {
        drop(app.settings_view());
    });
    measure("welcome_render", &mut || {
        native.render(app.settings_view(), &theme);
    });
    measure("start_click", &mut || {
        click(&mut app, &mut native, "wizard-start");
    });
    measure("look_cold_view", &mut || {
        drop(app.settings_view());
    });
    measure("look_warm_views_20", &mut || {
        for _ in 0..20 {
            drop(app.settings_view());
        }
    });
    app.wizard.as_mut().unwrap().step = wizard::Step::Bars;
    measure("bars_resize_views_80", &mut || {
        for n in 0..80 {
            app.window = Size::new(820. + n as f32 * 3., 600. + n as f32);
            drop(app.settings_view());
        }
    });
    app.wizard = None;
    app.window = Size::new(1280., 800.);
    for page in [
        Page::Overview,
        Page::Themes,
        Page::General,
        Page::DesktopDock,
        Page::Calendar,
        Page::Appearance,
    ] {
        measure(&format!("page_{page:?}"), &mut || {
            let _ = app.update(Message::Page(page));
        });
        measure(&format!("view_{page:?}_20"), &mut || {
            for _ in 0..20 {
                drop(app.settings_view());
            }
        });
        if matches!(page, Page::Themes | Page::General | Page::DesktopDock) {
            native.render(app.settings_view(), &theme);
            measure(&format!("software_scroll_{page:?}_10"), &mut || {
                for _ in 0..10 {
                    native.event(
                        app.settings_view(),
                        Event::Mouse(mouse::Event::WheelScrolled {
                            delta: mouse::ScrollDelta::Lines { x: 0., y: -1. },
                        }),
                        cosmic::iced::Point::new(700., 400.),
                    );
                    native.render(app.settings_view(), &theme);
                }
            });
        }
    }
}

/// Offline CPU/GPU comparison on the same widget tree. Screenshot readback is
/// included, so these timings are not compositor presentation rates.
#[test]
#[ignore]
fn rendering_probe() {
    if child("rendering_probe") {
        return;
    }
    seed_desktop();
    let (mut app, _) = open(Size::new(1280., 800.));
    app.wizard = None;
    let theme = window_style::current(&app.config);
    for backend in ["tiny-skia", "wgpu"] {
        let mut native = Native::with_backend(Size::new(1280., 800.), backend);
        println!("RENDERER {}", native.renderer_name());
        for page in [Page::Themes, Page::General, Page::DesktopDock] {
            let _ = app.update(Message::Page(page));
            native.render(app.settings_view(), &theme);
            let start = std::time::Instant::now();
            for n in 0..30 {
                native.event(
                    app.settings_view(),
                    Event::Mouse(mouse::Event::WheelScrolled {
                        delta: mouse::ScrollDelta::Lines {
                            x: 0.,
                            y: if n < 15 { -1. } else { 1. },
                        },
                    }),
                    cosmic::iced::Point::new(700., 400.),
                );
                let pixels = native.render(app.settings_view(), &theme);
                assert_eq!(pixels.len(), 1280 * 800 * 4);
                assert!(pixels.chunks_exact(4).any(|pixel| pixel[3] != 0));
            }
            println!(
                "RENDER {backend} {page:?} 30 scroll/draw/readback cycles: {:.3} ms",
                start.elapsed().as_secs_f64() * 1000.
            );
        }
    }
}

/// The GPU renderer's image atlas starts as a placeholder and makes its real
/// texture on the first upload. A small image and one that exactly fills an
/// atlas layer (which adds no layer) must both draw on a fresh renderer.
/// Needs a GPU adapter, like `rendering_probe`.
#[test]
#[ignore]
fn gpu_images_draw_on_a_fresh_renderer() {
    use crate::desktop::wallpaper::media::SETTINGS_SCENE;
    use cosmic::iced::widget::image as native_image;
    for ((width, height), rgb, attempts) in [
        ((64, 64), [220, 30, 40], 1),
        (SETTINGS_SCENE, [74, 120, 185], 1),
        ((2048, 2048), [30, 160, 60], 50),
    ] {
        let pixels: Vec<u8> =
            std::iter::repeat_n([rgb[0], rgb[1], rgb[2], 255], (width * height) as usize)
                .flatten()
                .collect();
        let handle = native_image::Handle::from_rgba(width, height, pixels);
        let mut native = Native::with_backend(Size::new(128., 128.), "wgpu");
        assert_eq!(native.renderer_name(), "wgpu");
        let theme = cosmic::Theme::dark();
        let drawn = |p: &[u8; 4]| p[..3].iter().zip(rgb).all(|(&a, b)| a.abs_diff(b) <= 2);
        let mut center = [0; 4];
        // Settings scenes must draw even when there is no follow-up input.
        // Only the full atlas layer has to wait for a background upload.
        for _ in 0..attempts {
            let view: cosmic::Element<'_, Message> =
                native_image(handle.clone()).width(128.).height(128.).into();
            let frame = native.render(view, &theme);
            let at = (64 * 128 + 64) * 4;
            center.copy_from_slice(&frame[at..at + 4]);
            if drawn(&center) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(
            drawn(&center),
            "{width}x{height} image drew {center:?}, expected {rgb:?}"
        );
    }
}

#[test]
fn every_screen_fits_and_cancel_puts_the_desktop_back() {
    if child("every_screen_fits_and_cancel_puts_the_desktop_back") {
        return;
    }
    seed_desktop();
    crate::test_env::native_worker(&desktop_root(), true);
    for size in [Size::new(820., 600.), Size::new(1280., 800.)] {
        let (mut app, mut native) = open(size);
        let theme = window_style::current(&app.config);
        let shot = |app: &Settings, native: &mut Native, name: &str| {
            native.capture(
                app.settings_view(),
                &theme,
                &format!("wizard-{name}-{}", size.width),
            )
        };
        shot(&app, &mut native, "1-welcome");
        click(&mut app, &mut native, "wizard-start");
        assert_eq!(step(&app), wizard::Step::Look);
        check_setup_actions(
            &app,
            &mut native,
            &["My desktop", "Halcyon", "Treeline", "Slow morning"],
        );
        click(&mut app, &mut native, "wizard-look-calm");
        let wizard = app.wizard.as_ref().unwrap();
        assert_eq!(wizard.error, None);
        assert_eq!(wizard.look, Some("calm"));
        assert_eq!(
            Config::load().appearance.family,
            None,
            "choosing only stages"
        );
        shot(&app, &mut native, "2-look");
        // Trying another look replaces the first.
        click(&mut app, &mut native, "wizard-look-evening");
        assert_eq!(app.wizard.as_ref().unwrap().look, Some("evening"));
        click(&mut app, &mut native, "wizard-next");
        click(&mut app, &mut native, "wizard-customize-bars");
        assert_eq!(step(&app), wizard::Step::Bars);
        let _ = app.update(Message::Wizard(wizard::Message::KeepBars(false)));
        let footer = native.bounds(app.settings_view(), "wizard-next");
        for id in [
            "wizard-panel-bar",
            "wizard-panel-islands",
            "wizard-panel-pill",
            "wizard-panel-rounded",
            "wizard-panel-square",
            "wizard-dock-pill",
            "wizard-dock-rounded",
            "wizard-dock-square",
            "wizard-dock-floating",
            "wizard-dock-attached",
            "wizard-dock-shown",
            "wizard-dock-hides",
            "wizard-dock-auto",
        ] {
            let bounds = native.bounds(app.settings_view(), id);
            assert!(
                bounds.x >= 0.
                    && bounds.x + bounds.width <= size.width
                    && bounds.y >= 0.
                    && bounds.y + bounds.height < footer.y,
                "{id} must fit above the fixed footer without scrolling: {bounds:?}"
            );
        }
        click(&mut app, &mut native, "wizard-dock-rounded");
        click(&mut app, &mut native, "wizard-dock-hides");
        shot(&app, &mut native, "3-bars");
        click(&mut app, &mut native, "wizard-back");
        assert_eq!(app.wizard.as_ref().unwrap().error, None);
        assert_eq!(step(&app), wizard::Step::Widgets);
        assert_eq!(user(DOCK, "border_radius"), None, "bars wait for Apply");
        more_widgets(&mut app, &mut native);
        let nodes = native.a11y(app.settings_view());
        for widget in Widget::ALL {
            if widget == Widget::Glance {
                continue;
            }
            let verb = if app.wizard.as_ref().unwrap().widgets.selected(widget) {
                "Remove"
            } else {
                "Add"
            };
            let action = format!("{verb} {}", widget.title());
            assert!(
                nodes.iter().any(|(role, name, _)| {
                    *role == iced_accessibility::accesskit::Role::Button
                        && name.as_ref() == Some(&action)
                }),
                "Missing named widget action {action}"
            );
        }
        shot(&app, &mut native, "4-widgets");
        if !app
            .wizard
            .as_ref()
            .unwrap()
            .widgets
            .selected(Widget::Weather)
        {
            click(&mut app, &mut native, "wizard-widget-weather");
        }
        click(&mut app, &mut native, "wizard-next");
        assert_eq!(step(&app), wizard::Step::Ready);
        // WID-04: a first setup shows where the edge menu is, and says so.
        let edge_line = "Edge menu: a handle on the right edge";
        assert!(
            app.wizard
                .as_ref()
                .unwrap()
                .summary_lines(&app.config)
                .iter()
                .any(|line| line == edge_line)
        );
        assert!(Config::load().edge_menu.is_default(), "it waits for Apply");
        let actions = native.a11y(app.settings_view());
        for label in [
            "Start Halcyon at sign-in",
            "Edge menu",
            "Help improve Halcyon",
        ] {
            assert!(
                actions.iter().any(|(role, name, _)| {
                    *role == iced_accessibility::accesskit::Role::Switch
                        && name.as_deref() == Some(label)
                }),
                "Missing Review switch {label}"
            );
        }
        let changes = actions
            .iter()
            .filter_map(|(role, name, _)| {
                (*role == iced_accessibility::accesskit::Role::Button)
                    .then_some(name.as_deref()?)
                    .filter(|name| name.starts_with("Change "))
            })
            .collect::<std::collections::HashSet<_>>();
        assert!(
            changes.len() >= 3,
            "Review actions need distinct names: {changes:?}"
        );
        shot(&app, &mut native, "5-ready");
        let startup = native.bounds(app.settings_view(), "wizard-startup");
        let apply = native.bounds(app.settings_view(), "wizard-apply");
        assert!(
            startup.y + startup.height < apply.y,
            "startup stays above footer: {startup:?}"
        );
        assert_eq!(user(DOCK, "autohide"), None);
        click_worker(&mut app, &mut native, "wizard-apply");
        assert_eq!(
            step(&app),
            wizard::Step::Done,
            "{:?}",
            app.wizard.as_ref().unwrap().error
        );
        assert!(Config::load().appearance.family.is_some());
        let edge = Config::load().edge_menu;
        assert!(edge.handle, "a visible handle after a first setup");
        assert_eq!(edge.length, crate::config::edge_menu::NEW_INSTALL_LENGTH);
        assert_eq!(edge.position, 50, "in the middle of the edge");
        assert_eq!(user(DOCK, "autohide").as_deref(), Some("OnOverlap"));
        assert_eq!(user(DOCK, "border_radius").as_deref(), Some("12"));
        // Applets and their order are never part of a look.
        assert_eq!(user(DOCK, "plugins_center"), None);
        assert_eq!(user(PANEL, "plugins_wings"), None);
        shot(&app, &mut native, "6-done");
        click_worker(&mut app, &mut native, "wizard-undo");
        // The ending says the undo worked, and the choices stay.
        assert_eq!(step(&app), wizard::Step::Done);
        assert!(app.wizard.as_ref().unwrap().undone);
        native.text_bounds(app.settings_view(), "Setup undone");
        native.text_bounds(app.settings_view(), "Your desktop is back as it was");
        assert!(
            native
                .try_bounds(app.settings_view(), "wizard-undo")
                .is_none()
        );
        let art = native.bounds(app.settings_view(), "wizard-restored-art");
        let choice = native.text_bounds(app.settings_view(), "Saved choice · After hours");
        assert!(art.contains(choice.center()));
        for id in ["wizard-close", "wizard-change-choices"] {
            let button = native.bounds(app.settings_view(), id);
            assert!(
                art.contains(button.center()) && button.y + button.height < choice.y,
                "{id}: {button:?}"
            );
        }
        assert!(native.overflowing_text(app.settings_view()).is_empty());
        check_setup_actions(&app, &mut native, &["Close setup", "Change choices"]);
        shot(&app, &mut native, "7-undone");
        let config = Config::load();
        assert_eq!(
            config.appearance.family, None,
            "one Undo reverses the whole setup"
        );
        assert!(config.edge_menu.is_default(), "the edge menu too");
        for key in ["autohide", "border_radius"] {
            assert!(user(DOCK, key).is_none(), "{key}: {:?}", user(DOCK, key));
        }
        assert_eq!(app.wizard.as_ref().unwrap().look, Some("evening"));
        // Change choices goes back to Review with the look still chosen.
        click(&mut app, &mut native, "wizard-change-choices");
        assert_eq!(step(&app), wizard::Step::Ready);
        assert!(!app.wizard.as_ref().unwrap().undone);
        let draft = app.wizard.as_ref().unwrap();
        assert_eq!(draft.bars.dock_shape, wizard::Shape::Rounded);
        assert!(draft.bar_choices().dock_shape && draft.bar_choices().hides);
        assert!(
            app.wizard
                .as_ref()
                .unwrap()
                .summary_lines(&app.config)
                .iter()
                .any(|line| line.starts_with("Look: ")),
            "the look is not My current desktop"
        );
        let task = app.update(Message::Wizard(wizard::Message::Cancel));
        super::tests::settle_settings(&mut app, task);
        assert!(
            app.wizard.is_none(),
            "{:?}",
            app.wizard.as_ref().and_then(|w| w.error.clone())
        );
        assert!(Config::load().onboarded);
        // The next size starts from a fresh first run.
        Config::save_changes(serde_json::json!({"onboarded": false})).unwrap();
    }
}

#[test]
fn finishing_keeps_the_look_and_skip_leaves_the_desktop_alone() {
    if child("finishing_keeps_the_look_and_skip_leaves_the_desktop_alone") {
        return;
    }
    seed_desktop();
    let size = Size::new(1020., 760.);
    let (mut app, mut native) = open(size);
    assert_eq!(
        native.all_text(app.settings_view()),
        [
            "Welcome to",
            "Halcyon",
            "Desktop widgets and themes for COSMIC.",
            "Choose a look",
            "Only add widgets",
            "Set up later",
        ],
        "First launch should say what Halcyon is and offer the setup actions"
    );
    check_setup_actions(
        &app,
        &mut native,
        &["Choose a look", "Only add widgets", "Set up later"],
    );
    click(&mut app, &mut native, "wizard-leave");
    assert!(app.wizard.is_none());
    // Set up later on the welcome screen isn't finishing: Home keeps
    // offering setup.
    assert!(!Config::load().onboarded);
    assert!(app.needs_setup());
    assert_eq!(Config::load().appearance.family, None);
    assert_eq!(
        user(DOCK, "border_radius"),
        None,
        "Set up later changes nothing"
    );

    let (mut app, mut native) = open(size);
    click(&mut app, &mut native, "wizard-start");
    reveal(&mut app, &mut native, "wizard-look-focus");
    click(&mut app, &mut native, "wizard-look-focus");
    for _ in 0..2 {
        click(&mut app, &mut native, "wizard-next");
    }
    assert_eq!(step(&app), wizard::Step::Ready);
    click(&mut app, &mut native, "wizard-apply");
    assert_eq!(step(&app), wizard::Step::Done);
    let store = crate::desktop::actions::history_store().unwrap();
    let setup = store.latest_change().unwrap().unwrap();
    click(&mut app, &mut native, "wizard-finish");
    assert!(app.wizard.is_none());
    assert_eq!(app.page, Page::Overview);
    assert_eq!(store.latest_change().unwrap().unwrap().id, setup.id);
    assert!(
        matches!(
            app.profiles.home_entry().map(|entry| &entry.source),
            Some(crate::desktop::wallpaper::BgSource::Path(path))
                if path.file_stem().is_some_and(|stem| stem == "halcyon-focus")
        ),
        "Home must show the wallpaper just applied, got {:?}",
        app.profiles.home_entry()
    );
    let config = Config::load();
    assert_eq!(
        config.appearance.family,
        Some(crate::desktop_theme::Family::Bare)
    );
    assert!(config.widget_visible(crate::drawer::Widget::Focus));
    assert!(config.widget_visible(crate::drawer::Widget::Clock));
    assert!(!config.widget_visible(crate::drawer::Widget::Devbox));
    assert!(!config.glance.enabled && !config.glance.show_calendar);
    // Finished setup isn't offered again, even after undoing the look.
    assert!(!app.needs_setup());
    assert!(config.onboarded);
    super::tests::send_settings(&mut app, Message::Page(Page::Changes));
    native.text_bounds(app.settings_view(), "Applied look “Deep work”");
    let summary = &app.support.local.recent.entries[0];
    assert!(summary.title().starts_with("Applied a look · "));
    assert_eq!(support::change_headline(summary, None), "Applied a look");
    let other = (
        crate::desktop::Owner::Profile,
        "Look “Other”".into(),
        "different".into(),
    );
    assert_eq!(
        support::change_headline(summary, Some(&other)),
        "Applied a look"
    );
    store.undo_latest(&setup.id).unwrap();
    let restored = Config::load();
    assert_eq!(restored.appearance.family, None);
    assert!(restored.onboarded);
    assert_eq!(user(DOCK, "border_radius"), None);
}

#[test]
fn an_untouched_dock_and_panel_step_keeps_the_persons_own_setup() {
    if child("an_untouched_dock_and_panel_step_keeps_the_persons_own_setup") {
        return;
    }
    seed_desktop();
    // Their own dock: hidden, square, attached.
    let own = |key: &str, value: &str| {
        let path = desktop_root()
            .join("config/cosmic")
            .join(DOCK)
            .join("v1")
            .join(key);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, value).unwrap();
    };
    own("autohide", "Always");
    own("border_radius", "0");
    let (mut app, mut native) = open(Size::new(1020., 760.));
    let bars = app.wizard.as_ref().unwrap().bars;
    assert_eq!(bars.visibility, crate::desktop::panels::AutoHide::Always);
    assert_eq!(bars.dock_shape, wizard::Shape::Square);
    click(&mut app, &mut native, "wizard-start");
    click(&mut app, &mut native, "wizard-next");
    click(&mut app, &mut native, "wizard-customize-bars");
    assert_eq!(step(&app), wizard::Step::Bars);
    let text = native.all_text(app.settings_view());
    assert!(text.iter().any(|s| s.contains("Auto-hide")), "{text:?}");
    click(&mut app, &mut native, "wizard-back");
    assert_eq!(step(&app), wizard::Step::Widgets);
    assert_eq!(user(DOCK, "autohide").as_deref(), Some("Always"));
    assert_eq!(user(DOCK, "border_radius").as_deref(), Some("0"));
    assert_eq!(user(DOCK, "anchor_gap"), None);
    assert_eq!(user(PANEL, "border_radius"), None);
    // Changing one thing writes only that, and only on Apply.
    click(&mut app, &mut native, "wizard-customize-bars");
    let _ = app.update(Message::Wizard(wizard::Message::KeepBars(false)));
    click(&mut app, &mut native, "wizard-dock-pill");
    click(&mut app, &mut native, "wizard-next");
    assert_eq!(user(DOCK, "border_radius").as_deref(), Some("0"));
    let _ = app.update(Message::Wizard(wizard::Message::Show(wizard::Step::Ready)));
    let _ = app.update(Message::Wizard(wizard::Message::ApplyAll));
    assert_eq!(user(DOCK, "autohide").as_deref(), Some("Always"));
    assert_eq!(user(DOCK, "border_radius").as_deref(), Some("160"));
    assert_eq!(user(PANEL, "border_radius"), None);
}

#[test]
fn cancel_undoes_setup_after_a_city_and_after_reopening() {
    if child("cancel_undoes_setup_after_a_city_and_after_reopening") {
        return;
    }
    seed_desktop();
    let size = Size::new(1020., 760.);
    let (mut app, mut native) = open(size);
    click(&mut app, &mut native, "wizard-start");
    click(&mut app, &mut native, "wizard-look-calm");
    assert_eq!(Config::load().appearance.family, None);
    // Close Settings halfway: setup resumes with its choices.
    drop(app);
    let (mut app, mut native) = open(size);
    let wizard = app.wizard.as_ref().unwrap();
    assert_eq!(wizard.step, wizard::Step::Look);
    assert_eq!(wizard.look, Some("calm"));
    assert!(!wizard.has_changes(), "choices are not desktop changes");
    click(&mut app, &mut native, "wizard-next");
    assert_eq!(step(&app), wizard::Step::Widgets);
    // The city is part of this draft, so leaving cannot leave it behind.
    app.cities = vec![City {
        name: "Belgrade".into(),
        latitude: 44.8,
        longitude: 20.5,
        admin1: String::new(),
        country: "Serbia".into(),
        timezone: None,
    }];
    let _ = app.update(Message::ChooseCity(0));
    assert!(Config::load().location.is_none());
    assert_eq!(
        app.wizard.as_ref().unwrap().city.as_ref().unwrap().name,
        "Belgrade"
    );
    // Keep: nothing is written and it waits in Recovery.
    let _ = app.update(Message::Wizard(wizard::Message::AskLeave(true)));
    click(&mut app, &mut native, "wizard-keep");
    assert!(app.wizard.is_none());
    assert!(Config::load().location.is_none());
    assert_eq!(Config::load().appearance.family, None);
    assert!(
        app.kept_previews()
            .iter()
            .any(|item| item.title == "Setup choices")
    );
    // FIRST-11: Home keeps offering setup while its choices wait, with a
    // way back in, also after Settings is opened again.
    let (mut app, mut native) = {
        drop(app);
        let (app, _) = Settings::init(Core::default(), Page::Home);
        (app, Native::new(size))
    };
    let _ = app.update(Message::Resized(size));
    assert!(app.setup_kept && app.offers_setup());
    native.text_bounds(app.settings_view(), "Resume setup");
    assert!(
        native
            .all_text(app.settings_view())
            .iter()
            .any(|line| line.contains("saved for later")),
        "Home must explain that the setup is saved"
    );
    super::tests::native_click(&mut app, &mut native, "setup-resume");
    let wizard = app.wizard.as_ref().unwrap();
    assert_eq!(wizard.city.as_ref().unwrap().name, "Belgrade");
    assert_eq!(wizard.look, Some("calm"));
    // Forget: the same desktop, and no city left behind.
    let _ = app.update(Message::Wizard(wizard::Message::AskLeave(true)));
    click(&mut app, &mut native, "wizard-cancel");
    assert!(
        app.wizard.is_none(),
        "{:?}",
        app.wizard.as_ref().and_then(|wizard| wizard.error.clone())
    );
    assert!(Config::load().location.is_none());
    assert_eq!(Config::load().appearance.family, None);
    assert!(app.kept_previews().is_empty());
}

#[test]
fn setup_auto_hide_survives_apply_reopen_undo_and_reapply() {
    if child("setup_auto_hide_survives_apply_reopen_undo_and_reapply") {
        return;
    }
    use crate::desktop::panels::AutoHide;
    seed_desktop();
    let size = Size::new(820., 552.);
    let (mut app, mut native) = open(size);
    for id in [
        "wizard-start",
        "wizard-look-evening",
        "wizard-next",
        "wizard-customize-bars",
        "wizard-bars-custom",
        "wizard-dock-rounded",
        "wizard-dock-auto",
        "wizard-next",
    ] {
        click(&mut app, &mut native, id);
    }
    assert_eq!(step(&app), wizard::Step::Ready);
    assert_eq!(user(DOCK, "autohide"), None);
    let expected = app.wizard.as_ref().unwrap().widgets.active();
    assert_eq!(expected, [Widget::Clock, Widget::Music]);
    drop(app);
    let (mut app, mut native) = open(size);
    let check = |app: &Settings, native: &mut Native| {
        assert_eq!(step(app), wizard::Step::Ready);
        let wizard = app.wizard.as_ref().unwrap();
        assert_eq!(wizard.bars.visibility, AutoHide::Always);
        assert_eq!(wizard.bars.dock_shape, wizard::Shape::Rounded);
        assert_eq!(wizard.widgets.active(), expected);
        assert!(wizard.widgets.pending);
        assert!(!wizard.widgets.customized);
        assert!(
            native
                .all_text(app.settings_view())
                .iter()
                .any(|line| line.contains("Auto-hide"))
        );
    };
    check(&app, &mut native);
    click_worker(&mut app, &mut native, "wizard-apply");
    assert_eq!(user(DOCK, "autohide").as_deref(), Some("Always"));
    drop(app);
    let (mut app, mut native) = open(size);
    assert_eq!(step(&app), wizard::Step::Done);
    assert!(
        native
            .all_text(app.settings_view())
            .iter()
            .any(|line| line.contains("auto-hide"))
    );
    click_worker(&mut app, &mut native, "wizard-undo");
    assert_eq!(user(DOCK, "autohide"), None);
    assert_eq!(user(DOCK, "border_radius"), None);
    click(&mut app, &mut native, "wizard-change-choices");
    check(&app, &mut native);
    click(&mut app, &mut native, "wizard-back");
    assert_eq!(step(&app), wizard::Step::Bars);
    click(&mut app, &mut native, "wizard-next");
    check(&app, &mut native);
    click_worker(&mut app, &mut native, "wizard-apply");
    assert_eq!(user(DOCK, "autohide").as_deref(), Some("Always"));
    assert_eq!(user(DOCK, "border_radius").as_deref(), Some("12"));
    click_worker(&mut app, &mut native, "wizard-undo");
    assert_eq!(user(DOCK, "autohide"), None);
}

#[test]
fn review_back_skips_old_completion_entries_and_resets_edit_shortcuts() {
    if child("review_back_skips_old_completion_entries_and_resets_edit_shortcuts") {
        return;
    }
    seed_desktop();
    let size = Size::new(820., 552.);
    let (mut app, mut native) = open(size);
    for id in ["wizard-start", "wizard-next", "wizard-next"] {
        click(&mut app, &mut native, id);
    }
    assert_eq!(step(&app), wizard::Step::Ready);
    drop(app);

    // Earlier versions left Ready and Done in history after Change choices.
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    let path = store.state_file("setup-wizard.json").unwrap();
    let mut saved: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    saved["visited"] = json!(["welcome", "look", "bars", "widgets", "ready", "done"]);
    std::fs::write(&path, saved.to_string()).unwrap();
    let (mut app, mut native) = open(size);
    let before = wizard::widgets::raw().unwrap();
    super::tests::send_settings(&mut app, Message::Back);
    assert_eq!(step(&app), wizard::Step::Widgets);
    click(&mut app, &mut native, "wizard-next");
    super::tests::send_settings(
        &mut app,
        Message::Wizard(wizard::Message::Show(wizard::Step::Look)),
    );
    // Leaving a one-off edit must not skip Widgets on a later normal Next.
    super::tests::send_settings(&mut app, Message::Back);
    assert_eq!(step(&app), wizard::Step::Ready);
    for expected in [wizard::Step::Widgets, wizard::Step::Bars] {
        click(&mut app, &mut native, "wizard-back");
        assert_eq!(step(&app), expected);
    }
    click(&mut app, &mut native, "wizard-next");
    assert_eq!(step(&app), wizard::Step::Widgets);
    assert_eq!(wizard::widgets::raw().unwrap(), before);
}

#[test]
fn switching_looks_preserves_only_explicit_bar_edits() {
    if child("switching_looks_preserves_only_explicit_bar_edits") {
        return;
    }
    seed_desktop();
    let path = desktop_root().join("config/cosmic").join(PANEL).join("v1");
    std::fs::create_dir_all(&path).unwrap();
    std::fs::write(path.join("border_radius"), "0").unwrap();
    let (mut app, mut native) = open(Size::new(820., 552.));
    let original = app.wizard.as_ref().unwrap().bars;
    assert_eq!(original.panel_shape, wizard::Shape::Square);
    click(&mut app, &mut native, "wizard-start");
    click(&mut app, &mut native, "wizard-look-calm");
    click(&mut app, &mut native, "wizard-next");
    click(&mut app, &mut native, "wizard-customize-bars");
    click(&mut app, &mut native, "wizard-bars-custom");
    let automatic = app.wizard.as_ref().unwrap().bars;
    assert_ne!(original.panel_shape, automatic.panel_shape);
    click(&mut app, &mut native, "wizard-dock-rounded");
    click(&mut app, &mut native, "wizard-back");
    click(&mut app, &mut native, "wizard-back");
    click(&mut app, &mut native, "wizard-look-current");
    let with_edit = |mut bars: wizard::Bars| {
        bars.dock_shape = wizard::Shape::Rounded;
        bars
    };
    assert_eq!(app.wizard.as_ref().unwrap().bars, with_edit(original));
    click(&mut app, &mut native, "wizard-look-calm");
    assert_eq!(app.wizard.as_ref().unwrap().bars, with_edit(automatic));
    click(&mut app, &mut native, "wizard-next");
    click(&mut app, &mut native, "wizard-customize-bars");
    click(&mut app, &mut native, "wizard-bars-keep");
    assert_eq!(app.wizard.as_ref().unwrap().bars, original);
    assert_eq!(user(PANEL, "border_radius").as_deref(), Some("0"));
    assert_eq!(user(DOCK, "border_radius"), None);
}

#[test]
fn skipping_dock_and_panel_keeps_them_and_ready_says_so() {
    if child("skipping_dock_and_panel_keeps_them_and_ready_says_so") {
        return;
    }
    seed_desktop();
    let (mut app, mut native) = open(Size::new(1020., 760.));
    click(&mut app, &mut native, "wizard-start");
    click(&mut app, &mut native, "wizard-next");
    click(&mut app, &mut native, "wizard-customize-bars");
    let before = app.wizard.as_ref().unwrap().bars;
    let _ = app.update(Message::Wizard(wizard::Message::KeepBars(false)));
    click(&mut app, &mut native, "wizard-dock-square");
    assert_ne!(app.wizard.as_ref().unwrap().bars, before);
    let _ = app.update(Message::Wizard(wizard::Message::Skip));
    assert_eq!(step(&app), wizard::Step::Ready);
    assert_eq!(
        app.wizard.as_ref().unwrap().bars,
        before,
        "the summary shows what stays"
    );
    assert_eq!(user(DOCK, "border_radius"), None, "nothing was written");
}

#[test]
fn busy_sliders_keep_latest_sample_and_preserve_completion_and_undo_order() {
    if child("busy_sliders_keep_latest_sample_and_preserve_completion_and_undo_order") {
        return;
    }
    seed_desktop();
    let (mut app, _) = Settings::init(Core::default(), Page::DesktopDock);
    app.native_busy = true;
    app.last_desktop_change = Some((
        crate::desktop::Owner::DockPanel,
        "Earlier action".into(),
        "shown-id".into(),
    ));
    for value in 0..100 {
        let _ = app.update(Message::DesktopEditor(desktop::Message::Opacity(value)));
    }
    assert_eq!(
        app.native_deferred.len(),
        1,
        "obsolete pointer samples must not form a backlog"
    );
    let _ = app.update(Message::DesktopEditor(desktop::Message::Apply));
    let _ = app.update(Message::DesktopEditor(desktop::Message::Select(
        crate::desktop::panels::PanelKind::Panel,
    )));
    for value in 0..50 {
        let _ = app.update(Message::DesktopEditor(desktop::Message::Opacity(value)));
    }
    let _ = app.update(Message::DesktopEditor(desktop::Message::Apply));
    let _ = app.update(Message::UndoDesktop);
    let queued = &app.native_deferred;
    assert_eq!(queued.len(), 6);
    assert!(matches!(
        &queued[0],
        Message::DesktopEditor(desktop::Message::Opacity(99))
    ));
    assert!(matches!(
        &queued[1],
        Message::DesktopEditor(desktop::Message::Apply)
    ));
    assert!(matches!(
        &queued[2],
        Message::DesktopEditor(desktop::Message::Select(
            crate::desktop::panels::PanelKind::Panel
        ))
    ));
    assert!(matches!(
        &queued[3],
        Message::DesktopEditor(desktop::Message::Opacity(49))
    ));
    assert!(matches!(
        &queued[4],
        Message::DesktopEditor(desktop::Message::Apply)
    ));
    assert!(matches!(&queued[5], Message::UndoDesktopShown(Some(id)) if id == "shown-id"));
    app.native_deferred.pop_back(); // Verify final slider values before Undo.
    app.native_busy = false;
    while let Some(message) = app.native_deferred.pop_front() {
        let _ = app.update(message);
    }
    assert_eq!(user(DOCK, "opacity").as_deref(), Some("0.99"));
    assert_eq!(user(PANEL, "opacity").as_deref(), Some("0.49"));
}

#[test]
fn dock_panel_navigation_does_not_wait_for_islands_and_checks_discover_once() {
    if child("dock_panel_navigation_does_not_wait_for_islands_and_checks_discover_once") {
        return;
    }
    seed_desktop();
    let (mut app, _) = Settings::init(Core::default(), Page::DesktopDock);
    let root = desktop_root();
    crate::desktop::islands::fixture_installed(&root);
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    app.desktop.islands.installation = crate::desktop::islands::Installation::discover(&store);
    let counter = root.join("check-count");
    crate::test_env::native_worker(&root, true);
    std::fs::write(root.join("slow-islands-probe.py"), format!(
        "import pathlib,time\np=pathlib.Path({:?})\np.write_text(str(int(p.read_text())+1 if p.exists() else 1))\ntime.sleep(0.3)\nprint(pathlib.Path({:?}).read_text())\n",
        counter.to_str().unwrap(), root.join("islands-installation.json").to_str().unwrap()
    )).unwrap();
    for kind in [
        crate::desktop::panels::PanelKind::Panel,
        crate::desktop::panels::PanelKind::Dock,
    ] {
        let _ = app.update(Message::DesktopEditor(desktop::Message::Select(kind)));
        assert_eq!(
            app.desktop.selected, kind,
            "tab selection updates immediately"
        );
        assert!(!app.native_busy, "tab selection is not a native write job");
        assert!(app.native_deferred.is_empty());
        assert!(
            !counter.exists(),
            "plain navigation must not start compatibility discovery"
        );
    }
    // Real checking still observes installation afresh, but only once per read.
    app.desktop.check_islands();
    assert_eq!(std::fs::read_to_string(counter).unwrap(), "1");
}

#[test]
fn onboarding_widgets_stage_resume_apply_once_and_cancel_without_losing_content() {
    if child("onboarding_widgets_stage_resume_apply_once_and_cancel_without_losing_content") {
        return;
    }
    seed_desktop();
    Config::save_changes(json!({"enabled_widgets":["clock","weather"],"glance":{"enabled":false},"notes":{"enabled":false},"widget_sizes":{"notes":[360.,240.]},"location":{"name":"Zagreb","latitude":45.8,"longitude":16.0},"project_roots":["/private/projects"],"unknown":"keep"})).unwrap();
    let baseline = wizard::widgets::raw().unwrap();
    let size = Size::new(820., 600.);
    let (mut app, mut native) = open(size);
    let _ = app.update(Message::Wizard(wizard::Message::Show(
        wizard::Step::Widgets,
    )));
    reveal(&mut app, &mut native, "wizard-widget-notes");
    click(&mut app, &mut native, "wizard-widget-notes");
    let _ = app.update(Message::Wizard(wizard::Message::GroupWidgets(true)));
    assert_eq!(
        wizard::widgets::raw().unwrap(),
        baseline,
        "preview is staged"
    );
    let _ = app.update(Message::Wizard(wizard::Message::Show(
        wizard::Step::Arrange,
    )));
    click(&mut app, &mut native, "wizard-down-glance");
    assert_eq!(
        app.wizard.as_ref().unwrap().widgets.active()[0],
        Widget::Notes
    );
    drop(app);
    let (mut app, mut native) = open(size);
    assert_eq!(step(&app), wizard::Step::Arrange);
    assert_eq!(
        app.wizard.as_ref().unwrap().widgets.active()[0],
        Widget::Notes
    );
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    let state = std::fs::read_to_string(store.state_file("setup-wizard.json").unwrap()).unwrap();
    assert!(!state.contains("/private/projects") && !state.contains("Zagreb"));
    let draft = serde_json::to_value(&app.wizard.as_ref().unwrap().widgets).unwrap();
    let expected = app.wizard.as_ref().unwrap().widget_plan(&app.config);
    assert!(expected.error.is_none(), "{:?}", expected.error);
    native.capture(
        app.settings_view(),
        &window_style::current(&app.config),
        "widgets-arranged-820",
    );
    click(&mut app, &mut native, "wizard-next");
    assert_eq!(step(&app), wizard::Step::Ready);
    assert_eq!(
        wizard::widgets::raw().unwrap(),
        baseline,
        "Review writes nothing"
    );
    click(&mut app, &mut native, "wizard-apply");
    assert_eq!(step(&app), wizard::Step::Done);
    let saved = Config::load();
    assert!(saved.glance.enabled && saved.notes.enabled);
    assert!(!saved.widget_visible(Widget::Clock));
    assert_eq!(saved.project_roots, vec!["/private/projects"]);
    assert_eq!(saved.widget_sizes["notes"], [360., 240.]);
    for (key, position) in expected.positions {
        assert_eq!(saved.widget_positions[&key], position);
    }
    click(&mut app, &mut native, "wizard-undo");
    let mut after = wizard::widgets::raw().unwrap();
    after.as_object_mut().unwrap().remove("onboarded");
    assert_eq!(
        after, baseline,
        "one receipt restores selection and geometry exactly"
    );

    // Undo restored the real desktop. Reopening should still offer the exact
    // grouping and order the person had chosen before pressing Apply.
    drop(app);
    let (mut app, mut native) = open(size);
    click(&mut app, &mut native, "wizard-change-choices");
    let wizard = app.wizard.as_ref().unwrap();
    assert_eq!(serde_json::to_value(&wizard.widgets).unwrap(), draft);
    assert_eq!(wizard.widgets.active()[0], Widget::Notes);
    super::tests::send_settings(&mut app, Message::Back);
    assert_eq!(step(&app), wizard::Step::Arrange);
    click(&mut app, &mut native, "wizard-next");
    assert_eq!(step(&app), wizard::Step::Ready);
    let unchanged = wizard::widgets::raw().unwrap();
    assert_eq!(
        unchanged.get("enabled_widgets"),
        baseline.get("enabled_widgets")
    );
    click(&mut app, &mut native, "wizard-apply");
    assert_eq!(step(&app), wizard::Step::Done);
    let reapplied = Config::load();
    assert!(reapplied.glance.enabled && reapplied.notes.enabled);
    assert_eq!(reapplied.widget_positions, saved.widget_positions);
    click(&mut app, &mut native, "wizard-undo");
}

#[test]
fn onboarding_widgets_conflict_and_failed_write_keep_draft_for_retry() {
    if child("onboarding_widgets_conflict_and_failed_write_keep_draft_for_retry") {
        return;
    }
    seed_desktop();
    Config::save_changes(json!({"enabled_widgets":["clock"],"glance":{"enabled":false}})).unwrap();
    let (mut app, _) = open(Size::new(820., 600.));
    let _ = app.update(Message::Wizard(wizard::Message::Show(
        wizard::Step::Widgets,
    )));
    let _ = app.update(Message::Wizard(wizard::Message::Widget(Widget::Notes)));
    let _ = app.update(Message::Wizard(wizard::Message::Show(wizard::Step::Ready)));
    Config::save_changes(json!({"enabled_widgets":["clock","calendar"]})).unwrap();
    let _ = app.update(Message::Wizard(wizard::Message::ApplyAll));
    assert_eq!(step(&app), wizard::Step::Ready);
    assert!(app.wizard.as_ref().unwrap().error.is_some());
    assert!(!Config::load().notes.enabled);
    assert!(app.wizard.as_ref().unwrap().widgets.pending);
    Config::save_changes(json!({"enabled_widgets":["clock"]})).unwrap();
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    let before = wizard::widgets::raw().unwrap();
    store.inject(Some(crate::desktop::store::Fault::FailWidget));
    let outcome = app.wizard.as_mut().unwrap().update(
        wizard::Message::ApplyAll,
        Some(&store),
        &Config::load(),
    );
    assert_eq!(outcome, wizard::Outcome::None);
    assert!(app.wizard.as_ref().unwrap().error.is_some());
    assert_eq!(step(&app), wizard::Step::Ready);
    assert_eq!(wizard::widgets::raw().unwrap(), before);
    store.inject(None);
    let _ = app.update(Message::Wizard(wizard::Message::ApplyAll));
    assert_eq!(step(&app), wizard::Step::Done);
    assert!(Config::load().notes.enabled);
}

#[test]
fn onboarding_widgets_empty_and_customized_choices_survive_setup_changes() {
    if child("onboarding_widgets_empty_and_customized_choices_survive_setup_changes") {
        return;
    }
    seed_desktop();
    let (mut app, _) = open(Size::new(820., 600.));
    let _ = app.update(Message::Wizard(wizard::Message::Show(
        wizard::Step::Widgets,
    )));
    for w in wizard::widgets::CHOICES {
        if app.wizard.as_ref().unwrap().widgets.selected(w) {
            let _ = app.update(Message::Wizard(wizard::Message::Widget(w)));
        }
    }
    let _ = app.update(Message::Wizard(wizard::Message::Show(wizard::Step::Look)));
    let _ = app.update(Message::Wizard(wizard::Message::Look("calm")));
    assert!(
        app.wizard.as_ref().unwrap().widgets.active().is_empty(),
        "a later setup does not replace customized choices"
    );
    let _ = app.update(Message::Wizard(wizard::Message::UseSetupWidgets));
    assert!(
        app.wizard.as_ref().unwrap().error.is_none(),
        "{:?}",
        app.wizard.as_ref().unwrap().error
    );
    assert!(!app.wizard.as_ref().unwrap().widgets.active().is_empty());
    assert!(app.wizard.as_ref().unwrap().widgets.pending);
    assert!(Config::load().widgets_visible || !Config::load().widget_visible(Widget::Notes));
    for w in wizard::widgets::CHOICES {
        if app.wizard.as_ref().unwrap().widgets.selected(w) {
            let _ = app.update(Message::Wizard(wizard::Message::Widget(w)));
        }
    }
    let _ = app.update(Message::Wizard(wizard::Message::Show(wizard::Step::Ready)));
    let _ = app.update(Message::Wizard(wizard::Message::ApplyAll));
    assert_eq!(step(&app), wizard::Step::Done);
    assert!(!Config::load().widgets_visible);
    assert!(
        Widget::ALL
            .into_iter()
            .all(|w| !Config::load().widget_visible(w))
    );
}

#[test]
fn onboarding_widgets_disconnection_cancels_drag_and_preserves_other_display() {
    if child("onboarding_widgets_disconnection_cancels_drag_and_preserves_other_display") {
        return;
    }
    use crate::displays::{
        OutputEvent,
        test_support::{Wire, info},
    };
    seed_desktop();
    Config::save_changes(json!({"enabled_widgets":["clock","weather"],"widget_display":"A","widget_monitors":{"notes":{"display":"B","hide_disconnected":true}},"notes":{"enabled":true},"glance":{"enabled":false}})).unwrap();
    let (mut app, _) = open(Size::new(820., 600.));
    let wire = Wire::new();
    let a = wire.output(1);
    let b = wire.output(2);
    let _ = app.update(Message::DisplayOutput(
        OutputEvent::Created(Some(info(Some("A"), (1920, 1080)))),
        a,
    ));
    let _ = app.update(Message::DisplayOutput(
        OutputEvent::Created(Some(info(Some("B"), (1080, 1920)))),
        b.clone(),
    ));
    let _ = app.update(Message::Wizard(wizard::Message::Show(
        wizard::Step::Arrange,
    )));
    let plan = app.wizard.as_ref().unwrap().widget_plan(&app.config);
    assert_eq!(plan.elsewhere, vec![Widget::Notes]);
    let _ = app.update(Message::Wizard(wizard::Message::DragWidget("clock".into())));
    let _ = app.update(Message::DisplayOutput(OutputEvent::Removed, b));
    assert!(app.wizard.as_ref().unwrap().widgets.dragging.is_none());
    let _ = app.update(Message::Wizard(wizard::Message::MoveWidget(
        "weather".into(),
        -1,
    )));
    let _ = app.update(Message::Wizard(wizard::Message::Next));
    let c = Config::load();
    assert_eq!(c.widget_monitors["notes"].display.as_deref(), Some("B"));
    assert!(c.widget_monitors["notes"].hide_disconnected);
    assert!(!c.monitor_layouts.contains_key("notes"));
}

#[test]
fn onboarding_widgets_native_drag_keyboard_target_and_light_views() {
    if child("onboarding_widgets_native_drag_keyboard_target_and_light_views") {
        return;
    }
    seed_desktop();
    Config::save_changes(json!({"enabled_widgets":["clock","weather"],"glance":{"enabled":false},"notes":{"enabled":true}})).unwrap();
    let (mut app, mut native) = open(Size::new(820., 600.));
    let _ = app.update(Message::Wizard(wizard::Message::Show(
        wizard::Step::Arrange,
    )));
    let before = app.wizard.as_ref().unwrap().widgets.active();
    let key = before[0].key();
    let target = before[1].key();
    let grip = native
        .bounds(app.settings_view(), &format!("wizard-grip-{key}"))
        .center();
    for event in [
        mouse::Event::CursorMoved { position: grip },
        mouse::Event::ButtonPressed(mouse::Button::Left),
    ] {
        for message in native
            .event(app.settings_view(), Event::Mouse(event), grip)
            .0
        {
            let _ = app.update(message);
        }
    }
    assert_eq!(
        app.wizard.as_ref().unwrap().widgets.dragging.as_deref(),
        Some(key)
    );
    let over = native
        .bounds(app.settings_view(), &format!("wizard-order-{target}"))
        .center();
    for message in native
        .event(
            app.settings_view(),
            Event::Mouse(mouse::Event::CursorMoved { position: over }),
            over,
        )
        .0
    {
        let _ = app.update(message);
    }
    let release = wizard::widget_input(
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        cosmic::iced::event::Status::Ignored,
    )
    .unwrap();
    let _ = app.update(Message::Wizard(release));
    assert_eq!(app.wizard.as_ref().unwrap().widgets.active()[1].key(), key);
    assert!(
        !Config::load().widget_positions.contains_key(key),
        "drag remains a draft"
    );
    // Focus resolution ignores the stale clicked selection and resolves the actual native ID.
    native.operate(
        app.settings_view(),
        Box::new(cosmic::iced::advanced::widget::operation::focusable::focus(
            cosmic::widget::Id::new(format!("wizard-order-{target}")),
        )),
    );
    let found = std::sync::Arc::new(std::sync::Mutex::new(None));
    let output = found.clone();
    native.operate(
        app.settings_view(),
        Box::new(cosmic::iced::advanced::widget::operation::map(
            Box::new(wizard::FocusedWidget::default()),
            move |key| {
                *output.lock().unwrap() = Some(key);
            },
        )),
    );
    let found = found.lock().unwrap().clone().unwrap();
    assert_eq!(found, target);
    for (size, name) in [
        (Size::new(820., 600.), "820"),
        (Size::new(1280., 800.), "1280"),
    ] {
        let _ = app.update(Message::Resized(size));
        native = Native::new(size);
        for step in [
            wizard::Step::Widgets,
            wizard::Step::Arrange,
            wizard::Step::Ready,
        ] {
            let _ = app.update(Message::Wizard(wizard::Message::Show(step)));
            native.capture(
                app.settings_view(),
                &cosmic::Theme::light(),
                &format!("onboarding-{step:?}-light-{name}"),
            );
            native.capture(
                app.settings_view(),
                &cosmic::Theme::dark(),
                &format!("onboarding-{step:?}-dark-{name}"),
            );
            if name == "820" {
                native.capture_scaled(
                    app.settings_view(),
                    &cosmic::Theme::dark(),
                    1.5,
                    &format!("onboarding-{step:?}-150"),
                );
            }
        }
    }
}

#[test]
fn onboarding_widgets_worker_serializes_apply_and_queued_back() {
    if child("onboarding_widgets_worker_serializes_apply_and_queued_back") {
        return;
    }
    use cosmic::iced::futures::StreamExt;
    seed_desktop();
    Config::save_changes(json!({"enabled_widgets":["clock"],"glance":{"enabled":false}})).unwrap();
    let (mut app, _) = open(Size::new(820., 600.));
    let _ = app.update(Message::Wizard(wizard::Message::Show(
        wizard::Step::Widgets,
    )));
    let _ = app.update(Message::Wizard(wizard::Message::Widget(Widget::Notes)));
    let _ = app.update(Message::Wizard(wizard::Message::Show(wizard::Step::Ready)));
    // The same worker admission as the installed app, on the private desktop.
    crate::test_env::native_worker(&desktop_root(), true);
    std::fs::write(
        desktop_root().join("status-islands-probe.py"),
        "print('{}')\n",
    )
    .unwrap();
    let task = app.update(Message::Wizard(wizard::Message::ApplyAll));
    assert!(app.native_busy);
    let _ = app.update(Message::Wizard(wizard::Message::Back));
    assert_eq!(app.native_deferred.len(), 1);
    let messages = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap()
        .block_on(async {
            let mut messages = Vec::new();
            if let Some(mut stream) = cosmic::iced::runtime::task::into_stream(task) {
                while let Some(action) = stream.next().await {
                    if let cosmic::iced::runtime::Action::Output(cosmic::Action::App(message)) =
                        action
                    {
                        messages.push(message);
                    }
                }
            }
            messages
        });
    assert_eq!(messages.len(), 1);
    for message in messages {
        let _ = app.update(message);
    }
    assert!(!app.native_busy);
    assert!(app.native_deferred.is_empty());
    assert_eq!(
        step(&app),
        wizard::Step::Ready,
        "the queued Back ran after Apply"
    );
    assert!(Config::load().notes.enabled);
    assert!(!app.wizard.as_ref().unwrap().widgets.pending);
}

#[test]
fn reopened_setup_uses_connected_displays_before_the_first_click() {
    if child("reopened_setup_uses_connected_displays_before_the_first_click") {
        return;
    }
    use super::tests::send_settings;
    use crate::displays::{
        OutputEvent,
        test_support::{Wire, info},
    };
    seed_desktop();
    let (mut app, _) = open(Size::new(820., 552.));
    let wire = Wire::new();
    for (id, name, size) in [(1, "A", (820, 600)), (2, "B", (1024, 768))] {
        let _ = app.update(Message::DisplayOutput(
            OutputEvent::Created(Some(info(Some(name), size))),
            wire.output(id),
        ));
    }
    send_settings(
        &mut app,
        Message::Wizard(wizard::Message::Show(wizard::Step::Widgets)),
    );
    // Both a saved draft and the general setup button work without a hotplug event.
    for (reopen, display, size) in [
        (
            Message::ResumeKept(super::navigation::KeptTarget::SetupChoices),
            "B",
            [1024., 768.],
        ),
        (Message::OpenWizard, "A", [820., 600.]),
    ] {
        send_settings(&mut app, Message::Wizard(wizard::Message::KeepForLater));
        assert!(app.wizard.is_none() && app.setup_kept);
        // Leaving first use records that setup was acknowledged. From here,
        // resuming and switching previews must leave all preferences untouched.
        let before = wizard::widgets::raw().unwrap();
        send_settings(&mut app, reopen);
        assert_eq!(step(&app), wizard::Step::Widgets);
        assert_eq!(app.wizard.as_ref().unwrap().displays.outputs().len(), 2);
        send_settings(
            &mut app,
            Message::Wizard(wizard::Message::WidgetDisplay(Some(display.into()))),
        );
        let wizard = app.wizard.as_ref().unwrap();
        assert_eq!(wizard.widgets.display.as_deref(), Some(display));
        assert_eq!(wizard.widget_plan(&app.config).snapshot.screen, size);
        assert_eq!(wizard::widgets::raw().unwrap(), before);
    }
}

#[test]
fn onboarding_widgets_reorders_multiple_displays_in_one_transaction() {
    if child("onboarding_widgets_reorders_multiple_displays_in_one_transaction") {
        return;
    }
    use crate::displays::{
        OutputEvent,
        test_support::{Wire, info},
    };
    seed_desktop();
    Config::save_changes(json!({"enabled_widgets":["clock","weather"],"glance":{"enabled":false},"notes":{"enabled":true},"music":{"enabled":true},"widget_display":"A","widget_monitors":{"notes":{"display":"B"},"music":{"display":"B"}}})).unwrap();
    let (mut app, _) = open(Size::new(820., 600.));
    let wire = Wire::new();
    let _ = app.update(Message::DisplayOutput(
        OutputEvent::Created(Some(info(Some("A"), (1920, 1080)))),
        wire.output(1),
    ));
    let _ = app.update(Message::DisplayOutput(
        OutputEvent::Created(Some(info(Some("B"), (1080, 1920)))),
        wire.output(2),
    ));
    let _ = app.update(Message::Wizard(wizard::Message::Show(
        wizard::Step::Arrange,
    )));
    let _ = app.update(Message::Wizard(wizard::Message::SetupWidgetOrder));
    let _ = app.update(Message::Wizard(wizard::Message::WidgetDisplay(Some(
        "B".into(),
    ))));
    let _ = app.update(Message::Wizard(wizard::Message::SetupWidgetOrder));
    let plan = app.wizard.as_ref().unwrap().widget_plan(&app.config);
    assert!(plan.error.is_none(), "{:?}", plan.error);
    assert_eq!(plan.positions.len(), 4);
    let _ = app.update(Message::Wizard(wizard::Message::ApplyAll));
    assert!(app.wizard.as_ref().unwrap().error.is_none());
    let saved = Config::load();
    for (key, display) in [
        ("clock", "A"),
        ("weather", "A"),
        ("notes", "B"),
        ("music", "B"),
    ] {
        assert_eq!(
            saved.monitor_layouts[key][display].position,
            Some(plan.positions[key])
        );
    }
    let _ = app.update(Message::Wizard(wizard::Message::UndoSetup));
    let _ = app.update(Message::Wizard(wizard::Message::Show(wizard::Step::Ready)));
    let wizard = app.wizard.as_ref().unwrap();
    assert_eq!(wizard.widgets.display.as_deref(), Some("B"));
    assert_eq!(wizard.widget_plan(&app.config).positions, plan.positions);
}

#[test]
fn onboarding_widgets_legacy_sessions_and_progress_write_failure_are_explicit() {
    if child("onboarding_widgets_legacy_sessions_and_progress_write_failure_are_explicit") {
        return;
    }
    seed_desktop();
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    let path = store.state_file("setup-wizard.json").unwrap();
    let mut fresh = wizard::Wizard::new(false, wizard::Bars::starter(false), true);
    fresh.update(wizard::Message::Start, Some(&store), &Config::load());
    assert!(fresh.error.is_none(), "{:?}", fresh.error);
    assert!(path.is_file());
    for step in ["welcome", "look", "bars", "weather", "ready"] {
        crate::config::write_config_text(
            &path,
            Some(
                &json!({"format":"halcyon-setup","version":1,"step":step,"changes":[]}).to_string(),
            ),
        )
        .unwrap();
        assert!(
            wizard::Wizard::resume(&store, false, wizard::Bars::starter(false), true).is_some(),
            "legacy {step}"
        );
    }
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    let mut wizard = wizard::Wizard::new(false, wizard::Bars::starter(false), true);
    wizard.update(wizard::Message::Start, Some(&store), &Config::load());
    // A plain sentence; the system's words wait under Details.
    assert_eq!(
        wizard.error.as_deref(),
        Some("Could not save setup progress.")
    );
    assert!(
        wizard.error_details().is_some_and(|details| details
            .starts_with("Could not save setup progress:")
            && details.contains("os error")),
        "{:?}",
        wizard.error_details()
    );
    std::fs::remove_dir(path).unwrap();
}

#[test]
fn onboarding_widgets_ready_requires_review_of_unapplied_choices() {
    if child("onboarding_widgets_ready_requires_review_of_unapplied_choices") {
        return;
    }
    seed_desktop();
    let (mut app, _) = open(Size::new(820., 600.));
    let before = wizard::widgets::raw().unwrap();
    let _ = app.update(Message::Wizard(wizard::Message::Show(wizard::Step::Ready)));
    let _ = app.update(Message::Wizard(wizard::Message::Show(
        wizard::Step::Widgets,
    )));
    let _ = app.update(Message::Wizard(wizard::Message::Widget(Widget::Notes)));
    // Change from Review goes straight back to Review, with the choice staged.
    let _ = app.update(Message::Wizard(wizard::Message::Next));
    assert_eq!(step(&app), wizard::Step::Ready);
    assert_eq!(
        wizard::widgets::raw().unwrap(),
        before,
        "Review holds the staged edit"
    );
    let _ = app.update(Message::Wizard(wizard::Message::Show(
        wizard::Step::Arrange,
    )));
    let order = app.wizard.as_ref().unwrap().widgets.active();
    let _ = app.update(Message::Wizard(wizard::Message::SetupWidgetOrder));
    let _ = app.update(Message::UndoDesktop);
    assert_eq!(app.wizard.as_ref().unwrap().widgets.active(), order);
    assert_eq!(
        wizard::widgets::raw().unwrap(),
        before,
        "Ctrl+Z only undoes a move here"
    );
    let _ = app.update(Message::Wizard(wizard::Message::Skip));
    assert!(!app.wizard.as_ref().unwrap().widgets.pending);
    assert_eq!(wizard::widgets::raw().unwrap(), before);
}

fn auditfix_complete_native(app: &mut Settings, task: Task<Message>) {
    use cosmic::iced::futures::StreamExt;
    let messages = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap()
        .block_on(async {
            let mut messages = Vec::new();
            if let Some(mut stream) = cosmic::iced::runtime::task::into_stream(task) {
                while let Some(action) = stream.next().await {
                    if let cosmic::iced::runtime::Action::Output(cosmic::Action::App(message)) =
                        action
                    {
                        messages.push(message);
                    }
                }
            }
            messages
        });
    for message in messages {
        let _ = app.update(message);
    }
}

#[test]
fn setup_position_follows_the_pending_dock_before_apply() {
    if child("setup_position_follows_the_pending_dock_before_apply") {
        return;
    }
    seed_desktop();
    let system = desktop_root().join("system/cosmic");
    for (key, value) in [
        ("anchor", "Left"),
        ("size", "M"),
        ("padding", "4"),
        ("margin", "0"),
        ("autohide", "Always"),
    ] {
        std::fs::write(system.join(DOCK).join("v1").join(key), value).unwrap();
    }
    std::fs::write(system.join(PANEL).join("v1/expand_to_edges"), "false").unwrap();
    Config::save_changes(json!({"enabled_widgets":["clock"],"glance":{"enabled":false}})).unwrap();
    use crate::desktop::panels::AutoHide;
    use wizard::Message as Step;
    let size = Size::new(820., 552.);
    let (mut app, _) = open(size);
    let x = |app: &Settings| {
        let plan = app.wizard.as_ref().unwrap().widget_plan(&app.config);
        plan.snapshot
            .widgets
            .iter()
            .find(|g| g.key == "clock")
            .unwrap()
            .position[0]
    };
    for action in [
        Step::Start,
        Step::Show(wizard::Step::Arrange),
        Step::SetupWidgetOrder,
    ] {
        let _ = app.update(Message::Wizard(action));
    }
    let hidden = x(&app);
    assert_eq!(app.wizard.as_ref().unwrap().panel_span, "Compact");
    let _ = app.update(Message::Wizard(Step::Visibility(AutoHide::Never)));
    assert_eq!(x(&app), 88., "space for the visible dock before Apply");
    let _ = app.update(Message::Wizard(Step::Floating(true)));
    assert_eq!(x(&app), 94., "the staged margin is counted too");
    assert_eq!(user(DOCK, "autohide"), None);
    assert_eq!(user(DOCK, "margin"), None);
    drop(app);
    let (mut app, _) = open(size);
    assert_eq!(x(&app), 94., "same preview after reopening");
    let _ = app.update(Message::Wizard(Step::KeepBars(true)));
    assert_eq!(x(&app), hidden);
    assert!(hidden < 88.);
}

#[test]
fn auditfix_ob04_resume_and_apply_recapture_named_panel_clearance() {
    if child("auditfix_ob04_resume_and_apply_recapture_named_panel_clearance") {
        return;
    }
    seed_desktop();
    let system = desktop_root().join("system/cosmic");
    std::fs::write(
        system.join("com.system76.CosmicPanel/v1/entries"),
        "[\"Panel\"]",
    )
    .unwrap();
    for (key, value) in [
        ("anchor", "Left"),
        ("size", "M"),
        ("padding", "4"),
        ("margin", "0"),
        ("autohide", "Never"),
        ("output", "Name(\"A\")"),
    ] {
        std::fs::write(system.join(PANEL).join("v1").join(key), value).unwrap();
    }
    Config::save_changes(
        json!({"enabled_widgets":["clock"],"glance":{"enabled":false},"widget_display":"A"}),
    )
    .unwrap();
    use crate::displays::{
        OutputEvent,
        test_support::{Wire, info},
    };
    let wire = Wire::new();
    let (mut app, _) = open(Size::new(820., 600.));
    for (id, name) in [(1, "A"), (2, "B")] {
        let _ = app.update(Message::DisplayOutput(
            OutputEvent::Created(Some(info(Some(name), (1920, 1080)))),
            wire.output(id),
        ));
    }
    let _ = app.update(Message::Wizard(wizard::Message::Show(
        wizard::Step::Arrange,
    )));
    let _ = app.update(Message::Wizard(wizard::Message::SetupWidgetOrder));
    let first = app.wizard.as_ref().unwrap().widget_plan(&app.config);
    let clock = first
        .snapshot
        .widgets
        .iter()
        .find(|g| g.key == "clock")
        .unwrap();
    assert_eq!(clock.position[0], 88.);
    let displays = app.displays.clone();
    drop(app);
    let (mut app, _) = open(Size::new(820., 600.));
    app.displays = displays;
    app.wizard
        .as_mut()
        .unwrap()
        .refresh_widgets(&app.config, &app.displays);
    assert_eq!(step(&app), wizard::Step::Arrange);
    let resumed = app.wizard.as_ref().unwrap().widget_plan(&app.config);
    assert_eq!(first.positions, resumed.positions);
    // A newly changed bar is also reread at review/apply, without restarting.
    std::fs::write(system.join(PANEL).join("v1/padding"), "8").unwrap();
    let _ = app.update(Message::Wizard(wizard::Message::Next));
    assert!(app.wizard.as_ref().unwrap().error.is_none());
    let applied = app.wizard.as_ref().unwrap().widget_plan(&app.config);
    assert!(
        (applied
            .snapshot
            .widgets
            .iter()
            .find(|g| g.key == "clock")
            .unwrap()
            .position[0]
            - 96.)
            .abs()
            < 0.01
    );
    // The named left bar on A must not consume space when moving to B.
    let _ = app.update(Message::Wizard(wizard::Message::Show(
        wizard::Step::Arrange,
    )));
    let _ = app.update(Message::Wizard(wizard::Message::WidgetDisplay(Some(
        "B".into(),
    ))));
    let _ = app.update(Message::Wizard(wizard::Message::MoveWidgetsHere));
    let plan = app.wizard.as_ref().unwrap().widget_plan(&app.config);
    assert_eq!(
        plan.snapshot
            .widgets
            .iter()
            .find(|g| g.key == "clock")
            .unwrap()
            .position[0],
        24.
    );
}

fn auditfix_ob05_undo_then_cancel(worker: bool) {
    seed_desktop();
    let (mut app, _) = open(Size::new(820., 600.));
    let _ = app.update(Message::Wizard(wizard::Message::Start));
    let _ = app.update(Message::Wizard(wizard::Message::Look("calm")));
    let before_notes = Config::load().notes.enabled;
    let _ = app.update(Message::Wizard(wizard::Message::Show(
        wizard::Step::Arrange,
    )));
    let _ = app.update(Message::Wizard(wizard::Message::Widget(Widget::Notes)));
    let _ = app.update(Message::Wizard(wizard::Message::Show(wizard::Step::Ready)));
    let _ = app.update(Message::Wizard(wizard::Message::ApplyAll));
    assert!(app.wizard.as_ref().unwrap().error.is_none());
    assert!(Config::load().appearance.family.is_some());
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    let id = store.latest_change().unwrap().unwrap().id;
    if worker {
        crate::test_env::native_worker(&desktop_root(), true);
        std::fs::write(
            desktop_root().join("status-islands-probe.py"),
            "print('{}')\n",
        )
        .unwrap();
    }
    let task = app.update(Message::UndoDesktop);
    if worker {
        assert!(app.native_busy);
        auditfix_complete_native(&mut app, task);
        std::fs::remove_file(desktop_root().join("status-islands-probe.py")).unwrap();
        crate::test_env::native_worker(&desktop_root(), false);
    }
    assert!(!app.error, "{}", app.status);
    assert_eq!(Config::load().notes.enabled, before_notes);
    let state: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(store.state_file("setup-wizard.json").unwrap()).unwrap(),
    )
    .unwrap();
    assert!(state["changes"].as_array().unwrap().iter().all(|c| {
        crate::desktop::store::LatestChange::decode(c.as_str().unwrap())
            .unwrap()
            .id
            != id
    }));
    drop(app);
    let (mut app, _) = open(Size::new(820., 600.));
    let _ = app.update(Message::Wizard(wizard::Message::Cancel));
    assert!(app.wizard.is_none());
    assert_eq!(Config::load().appearance.family, None);
}

#[test]
fn auditfix_ob05_ready_global_undo_retires_wizard_receipt_across_reopen() {
    if child("auditfix_ob05_ready_global_undo_retires_wizard_receipt_across_reopen") {
        return;
    }
    auditfix_ob05_undo_then_cancel(false);
}

#[test]
fn auditfix_ob05_worker_undo_retires_wizard_receipt_before_cancel() {
    if child("auditfix_ob05_worker_undo_retires_wizard_receipt_before_cancel") {
        return;
    }
    auditfix_ob05_undo_then_cancel(true);
}

#[test]
fn auditfix_ob06_rendered_next_cannot_apply_after_worker_navigation() {
    if child("auditfix_ob06_rendered_next_cannot_apply_after_worker_navigation") {
        return;
    }
    seed_desktop();
    Config::save_changes(
        json!({"enabled_widgets":["clock"],"glance":{"enabled":false},"notes":{"enabled":false}}),
    )
    .unwrap();
    let (mut app, mut native) = open(Size::new(820., 600.));
    let _ = app.update(Message::Wizard(wizard::Message::Show(
        wizard::Step::Widgets,
    )));
    let _ = app.update(Message::Wizard(wizard::Message::Widget(Widget::Notes)));
    // Obtain the actual message emitted by the rendered control.
    let point = native.bounds(app.settings_view(), "wizard-next").center();
    let mut emitted = Vec::new();
    for event in [
        mouse::Event::CursorMoved { position: point },
        mouse::Event::ButtonPressed(mouse::Button::Left),
        mouse::Event::ButtonReleased(mouse::Button::Left),
    ] {
        emitted.extend(
            native
                .event(app.settings_view(), Event::Mouse(event), point)
                .0,
        );
    }
    let next = emitted
        .into_iter()
        .find(|m| matches!(m, Message::Wizard(edit) if matches!(edit.action(), wizard::Message::Next)))
        .unwrap();
    assert!(matches!(
        &next,
        Message::Wizard(wizard::Message::Rendered(wizard::Step::Widgets, _, _))
    ));
    let before = wizard::widgets::raw().unwrap();
    let _ = app.update(next.clone());
    assert_eq!(step(&app), wizard::Step::Ready);
    // The old rendered identity cannot act on the next screen.
    let _ = app.update(next.clone());
    assert_eq!(step(&app), wizard::Step::Ready);
    assert_eq!(wizard::widgets::raw().unwrap(), before);
    // Returning to the same step does not make it current again.
    let _ = app.update(Message::Wizard(wizard::Message::Back));
    assert_eq!(step(&app), wizard::Step::Widgets);
    let _ = app.update(next);
    assert_eq!(step(&app), wizard::Step::Widgets);
    let _ = app.update(Message::Wizard(wizard::Message::Next));
    // A rendered Apply commits once, even when a second click queues behind it.
    let apply = Message::Wizard(
        app.wizard
            .as_ref()
            .unwrap()
            .rendered(wizard::Message::ApplyAll),
    );
    crate::test_env::native_worker(&desktop_root(), true);
    std::fs::write(
        desktop_root().join("status-islands-probe.py"),
        "print('{}')\n",
    )
    .unwrap();
    let task = app.update(apply.clone());
    assert!(app.native_busy);
    let _ = app.update(apply);
    assert_eq!(app.native_deferred.len(), 1);
    auditfix_complete_native(&mut app, task);
    assert!(!app.native_busy);
    assert!(app.native_deferred.is_empty());
    assert_eq!(step(&app), wizard::Step::Done);
    assert!(Config::load().notes.enabled);
}

#[test]
fn auditfix_ob05_failed_global_undo_keeps_receipt_for_conflict_review() {
    if child("auditfix_ob05_failed_global_undo_keeps_receipt_for_conflict_review") {
        return;
    }
    seed_desktop();
    Config::save_changes(
        json!({"enabled_widgets":["clock"],"glance":{"enabled":false},"notes":{"enabled":false}}),
    )
    .unwrap();
    let (mut app, _) = open(Size::new(820., 600.));
    let _ = app.update(Message::Wizard(wizard::Message::Show(
        wizard::Step::Arrange,
    )));
    let _ = app.update(Message::Wizard(wizard::Message::Widget(Widget::Notes)));
    let _ = app.update(Message::Wizard(wizard::Message::Show(wizard::Step::Ready)));
    let _ = app.update(Message::Wizard(wizard::Message::ApplyAll));
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    let id = store.latest_change().unwrap().unwrap().id;
    let state_path = store.state_file("setup-wizard.json").unwrap();
    let progress = std::fs::read(&state_path).unwrap();
    // Simulate an external writer, outside the owned action history.
    let mut raw = wizard::widgets::raw().unwrap();
    raw["notes"]["enabled"] = false.into();
    std::fs::write(Config::path().unwrap(), raw.to_string()).unwrap();
    let _ = app.update(Message::UndoDesktop);
    assert!(app.error);
    assert!(app.undo_review.is_some());
    assert_eq!(store.latest_change().unwrap().unwrap().id, id);
    assert!(app.wizard.as_ref().unwrap().has_changes());
    assert_eq!(std::fs::read(state_path).unwrap(), progress);
    assert_eq!(wizard::widgets::raw().unwrap(), raw);
}

/// Leave two real wizard transactions and a separate, unapplied draft on disk.
/// The next Settings instance must take the ordinary destination/init path.
fn auditfix_state02_unfinished_setup() -> (crate::desktop::DesktopStore, String, String) {
    seed_desktop();
    OPEN_WIZARD.store(true, std::sync::atomic::Ordering::Relaxed);
    let (mut app, _) = Settings::init(Core::default(), Page::Overview);
    let _ = app.update(Message::Wizard(wizard::Message::Start));
    let _ = app.update(Message::Wizard(wizard::Message::Look("focus")));
    let _ = app.update(Message::Wizard(wizard::Message::Show(wizard::Step::Ready)));
    let _ = app.update(Message::Wizard(wizard::Message::ApplyAll));
    assert!(app.wizard.as_ref().unwrap().error.is_none());
    assert!(Config::load().appearance.family.is_some());
    assert!(!Config::load().notes.enabled);
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    let look_id = store.latest_change().unwrap().unwrap().id;
    // Applying again after a further change is a second, separate receipt.
    let _ = app.update(Message::Wizard(wizard::Message::Show(
        wizard::Step::Arrange,
    )));
    let _ = app.update(Message::Wizard(wizard::Message::Widget(Widget::Notes)));
    let _ = app.update(Message::Wizard(wizard::Message::Show(wizard::Step::Ready)));
    let _ = app.update(Message::Wizard(wizard::Message::ApplyAll));
    assert!(app.wizard.as_ref().unwrap().error.is_none());
    assert!(Config::load().notes.enabled);
    let widget_id = store.latest_change().unwrap().unwrap().id;
    assert_ne!(widget_id, look_id);
    let _ = app.update(Message::Wizard(wizard::Message::Show(
        wizard::Step::Widgets,
    )));
    let _ = app.update(Message::Wizard(wizard::Message::Widget(Widget::Music)));
    let _ = app.update(Message::Wizard(wizard::Message::Startup(false)));
    assert!(app.wizard.as_ref().unwrap().widgets.pending);
    assert!(app.wizard.as_ref().unwrap().error.is_none());
    drop(app);
    (store, widget_id, look_id)
}

fn auditfix_state02_shown_undo(app: &mut Settings, id: &str, worker: bool) {
    assert!(app.wizard.is_none());
    assert_eq!(
        app.last_desktop_change
            .as_ref()
            .map(|(_, _, id)| id.as_str()),
        Some(id)
    );
    let probe = desktop_root().join("status-islands-probe.py");
    if worker {
        crate::test_env::native_worker(&desktop_root(), true);
        std::fs::write(&probe, "print('{}')\n").unwrap();
    }
    let task = app.update(Message::UndoDesktopShown(Some(id.into())));
    assert_eq!(app.native_busy, worker);
    if worker {
        auditfix_complete_native(app, task);
        std::fs::remove_file(probe).unwrap();
        crate::test_env::native_worker(&desktop_root(), false);
    }
    assert!(!app.native_busy);
    assert!(app.wizard.is_none());
}

fn auditfix_state02_ordinary_undo_then_cancel(worker: bool) {
    let (store, widget_id, look_id) = auditfix_state02_unfinished_setup();
    let path = store.state_file("setup-wizard.json").unwrap();
    let mut expected: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    // Updating a closed wizard must preserve fields not modeled by this version.
    expected["future_progress"] = json!({"page":"review", "choices":[1,2,3]});
    std::fs::write(&path, expected.to_string()).unwrap();
    let receipts = expected["changes"].as_array_mut().unwrap();
    assert_eq!(receipts.len(), 2);
    assert_eq!(
        crate::desktop::store::LatestChange::decode(receipts[1].as_str().unwrap())
            .unwrap()
            .id,
        widget_id
    );
    receipts.pop();

    let (mut app, _) = Settings::init(Core::default(), Page::General);
    auditfix_state02_shown_undo(&mut app, &widget_id, worker);
    assert!(!app.error, "{}", app.status);
    assert!(!Config::load().notes.enabled);
    assert!(Config::load().appearance.family.is_some());
    let saved: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(saved, expected, "all unrelated durable progress stays");
    assert_eq!(store.latest_change().unwrap().unwrap().id, look_id);

    let _ = app.update(Message::OpenWizard);
    let resumed = app.wizard.as_ref().unwrap();
    assert_eq!(resumed.step, wizard::Step::Widgets);
    assert_eq!(resumed.look, Some("focus"));
    assert!(!resumed.startup);
    assert!(resumed.startup_touched);
    assert!(resumed.widgets.pending);
    assert_eq!(
        serde_json::to_value(&resumed.widgets).unwrap(),
        saved["widgets"]
    );
    let _ = app.update(Message::Wizard(wizard::Message::Cancel));
    assert!(
        app.wizard.is_none(),
        "{:?}",
        app.wizard.as_ref().and_then(|w| w.error.as_ref())
    );
    assert_eq!(Config::load().appearance.family, None);
    assert!(!Config::load().notes.enabled);
    assert!(!path.exists());
}

#[test]
fn auditfix_state02_ordinary_settings_undo_then_reopen_cancel() {
    if child("auditfix_state02_ordinary_settings_undo_then_reopen_cancel") {
        return;
    }
    auditfix_state02_ordinary_undo_then_cancel(false);
}

#[test]
fn auditfix_state02_ordinary_settings_worker_undo_then_reopen_cancel() {
    if child("auditfix_state02_ordinary_settings_worker_undo_then_reopen_cancel") {
        return;
    }
    auditfix_state02_ordinary_undo_then_cancel(true);
}

fn auditfix_state02_ordinary_conflict_keeps_progress(worker: bool) {
    let (store, widget_id, _) = auditfix_state02_unfinished_setup();
    let path = store.state_file("setup-wizard.json").unwrap();
    let progress = std::fs::read(&path).unwrap();
    // Matching the old field value is not proof that the receipt was undone.
    let mut external = wizard::widgets::raw().unwrap();
    external["notes"]["enabled"] = false.into();
    std::fs::write(Config::path().unwrap(), external.to_string()).unwrap();
    let (mut app, _) = Settings::init(Core::default(), Page::General);
    auditfix_state02_shown_undo(&mut app, &widget_id, worker);
    assert!(app.error);
    assert!(app.undo_review.is_some());
    assert_eq!(store.latest_change().unwrap().unwrap().id, widget_id);
    assert_eq!(std::fs::read(&path).unwrap(), progress);
    assert_eq!(wizard::widgets::raw().unwrap(), external);

    let _ = app.update(Message::OpenWizard);
    let _ = app.update(Message::Wizard(wizard::Message::Cancel));
    let wizard = app
        .wizard
        .as_ref()
        .expect("Cancel must keep the real conflict");
    assert!(wizard.error.is_some());
    assert!(wizard.has_changes());
    assert_eq!(std::fs::read(&path).unwrap(), progress);
    assert_eq!(wizard::widgets::raw().unwrap(), external);
}

#[test]
fn auditfix_state02_ordinary_settings_conflict_keeps_receipt() {
    if child("auditfix_state02_ordinary_settings_conflict_keeps_receipt") {
        return;
    }
    auditfix_state02_ordinary_conflict_keeps_progress(false);
}

#[test]
fn auditfix_state02_ordinary_settings_worker_conflict_keeps_receipt() {
    if child("auditfix_state02_ordinary_settings_worker_conflict_keeps_receipt") {
        return;
    }
    auditfix_state02_ordinary_conflict_keeps_progress(true);
}

#[test]
fn auditfix_state02_ordinary_undo_preserves_opaque_receipts_and_progress() {
    if child("auditfix_state02_ordinary_undo_preserves_opaque_receipts_and_progress") {
        return;
    }
    let (store, widget_id, look_id) = auditfix_state02_unfinished_setup();
    let path = store.state_file("setup-wizard.json").unwrap();
    let mut expected: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    expected["future_progress"] = json!({"revision":2});
    let receipts = expected["changes"].as_array_mut().unwrap();
    assert_eq!(receipts.len(), 2);
    receipts.push(json!(format!("{{\"id\":\"{widget_id}\"}}")));
    receipts.push(json!({"id":widget_id, "future_receipt":true}));
    receipts.push(json!("damaged receipt"));
    std::fs::write(&path, expected.to_string()).unwrap();
    expected["changes"].as_array_mut().unwrap().remove(1);
    let (mut app, _) = Settings::init(Core::default(), Page::General);
    auditfix_state02_shown_undo(&mut app, &widget_id, false);
    assert!(!app.error, "{}", app.status);
    assert!(!Config::load().notes.enabled);
    assert_eq!(store.latest_change().unwrap().unwrap().id, look_id);
    let saved: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(saved, expected);
}

#[test]
fn auditfix_state02_ordinary_undo_does_not_create_or_replace_unknown_state() {
    if child("auditfix_state02_ordinary_undo_does_not_create_or_replace_unknown_state") {
        return;
    }
    seed_desktop();
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    let path = store.state_file("setup-wizard.json").unwrap();
    for (state, invalid) in [
        (None, false),
        (Some("{broken".into()), true),
        (Some(json!({"format":"unknown", "version":1, "changes":[]}).to_string()), true),
        (Some(json!({"format":"halcyon-setup", "version":99, "changes":[]}).to_string()), true),
        (Some(json!({"format":"halcyon-setup", "version":1, "changes":{}}).to_string()), true),
        (Some(" ".repeat(2 * 1024 * 1024 + 1)), true),
        (Some(json!({"format":"halcyon-setup", "version":1, "changes":["unknown receipt"], "future_progress":true}).to_string()), false),
    ] {
        let before = Config::load().notes.enabled;
        crate::desktop::actions::preferences(&Config::path().unwrap(), "Notes", |raw| {
            raw["notes"] = json!({"enabled":!before});
            Ok(())
        })
        .unwrap();
        let id = store.latest_change().unwrap().unwrap().id;
        if let Some(text) = state.as_ref() {
            std::fs::write(&path, text).unwrap();
        }
        let (mut app, _) = Settings::init(Core::default(), Page::General);
        auditfix_state02_shown_undo(&mut app, &id, false);
        assert_eq!(Config::load().notes.enabled, before);
        assert_eq!(app.error, invalid, "{}", app.status);
        if invalid {
            assert!(app.status.starts_with("Undo succeeded, but could not save setup progress:"));
        }
        assert_eq!(std::fs::read_to_string(&path).ok(), state);
    }
}

#[test]
fn compact_choices_and_three_step_progress_with_optional_bars() {
    if child("compact_choices_and_three_step_progress_with_optional_bars") {
        return;
    }
    seed_desktop();
    for size in [Size::new(820., 600.), Size::new(1024., 760.)] {
        let (mut app, mut native) = open(size);
        click(&mut app, &mut native, "wizard-start");
        click(&mut app, &mut native, "wizard-look-calm");
        click(&mut app, &mut native, "wizard-next");
        click(&mut app, &mut native, "wizard-customize-bars");
        assert_eq!(step(&app), wizard::Step::Bars);
        native.text_bounds(app.settings_view(), "Step 2 of 3");
        let _ = app.update(Message::Wizard(wizard::Message::KeepBars(false)));
        // The same name as on the Dock and panel pages.
        native.text_bounds(app.settings_view(), "Islands");
        let baseline = wizard::widgets::raw().unwrap();
        let dock = user(DOCK, "border_radius");
        let footer = native.bounds(app.settings_view(), "wizard-next");
        for id in [
            "wizard-panel-bar",
            "wizard-panel-islands",
            "wizard-panel-square",
            "wizard-dock-rounded",
            "wizard-dock-floating",
            "wizard-dock-hides",
        ] {
            let bounds = native.bounds(app.settings_view(), id);
            assert!(
                bounds.y >= 0. && bounds.y + bounds.height < footer.y,
                "{id}: {bounds:?}"
            );
        }
        native.capture(
            app.settings_view(),
            &window_style::current(&app.config),
            &format!("polish050-bars-{}", size.width),
        );
        click(&mut app, &mut native, "wizard-back");
        assert_eq!(step(&app), wizard::Step::Widgets);
        assert_eq!(wizard::widgets::raw().unwrap(), baseline);
        assert_eq!(user(DOCK, "border_radius"), dock);
        native.text_bounds(app.settings_view(), "Step 2 of 3");
        let footer = native.bounds(app.settings_view(), "wizard-next");
        more_widgets(&mut app, &mut native);
        for widget in wizard::widgets::CHOICES {
            let id = format!("wizard-widget-{}", widget.key());
            reveal(&mut app, &mut native, &id);
            let bounds = native.bounds(app.settings_view(), &id);
            assert!(
                bounds.y >= 0. && bounds.y + bounds.height < footer.y,
                "{} must be reachable above the footer: {bounds:?}, {footer:?}",
                widget.key()
            );
        }
        reveal(&mut app, &mut native, "wizard-widget-group");
        let grouping = native.bounds(app.settings_view(), "wizard-widget-group");
        assert!(grouping.y >= 0. && grouping.y + grouping.height < footer.y);
        let selected = app.wizard.as_ref().unwrap().widgets.selected.clone();
        let grouped = app.wizard.as_ref().unwrap().widgets.grouped;
        click(&mut app, &mut native, "wizard-widget-group");
        assert_eq!(app.wizard.as_ref().unwrap().widgets.grouped, !grouped);
        assert_eq!(app.wizard.as_ref().unwrap().widgets.selected, selected);
        click(&mut app, &mut native, "wizard-widget-group");
        assert_eq!(app.wizard.as_ref().unwrap().widgets.grouped, grouped);
        assert_eq!(
            wizard::widgets::raw().unwrap(),
            baseline,
            "Group preview must not commit before Arrange"
        );
        native.capture(
            app.settings_view(),
            &window_style::current(&app.config),
            &format!("polish050-widget-choices-{}", size.width),
        );
        for (current, title) in [
            (wizard::Step::Arrange, "Step 2 of 3"),
            (wizard::Step::Ready, "Step 3 of 3"),
        ] {
            let _ = app.update(Message::Wizard(wizard::Message::Show(current)));
            native.text_bounds(app.settings_view(), title);
        }
        let _ = app.update(Message::Wizard(wizard::Message::AskLeave(true)));
        click(&mut app, &mut native, "wizard-cancel");
        assert!(app.wizard.is_none());
    }
}

/// ON-07: a missing Islands panel says so on the Bars step, with the way to
/// get it. ON-08: Review names a combined card once, with what it holds.
#[test]
fn on07_on08_bars_and_review_at_820() {
    if child("on07_on08_bars_and_review_at_820") {
        return;
    }
    on07_on08_bars_and_review(Size::new(820., 600.));
}

#[test]
fn on07_on08_bars_and_review_at_1280() {
    if child("on07_on08_bars_and_review_at_1280") {
        return;
    }
    on07_on08_bars_and_review(Size::new(1280., 800.));
}

fn on07_on08_bars_and_review(size: Size) {
    seed_desktop();
    let themes = [
        (cosmic::Theme::light(), "light"),
        (cosmic::Theme::dark(), "dark"),
    ];
    {
        let (mut app, mut native) = open(size);
        app.desktop.islands.installation = crate::desktop::islands::Installation::Absent;
        click(&mut app, &mut native, "wizard-start");
        click(&mut app, &mut native, "wizard-look-calm");
        click(&mut app, &mut native, "wizard-next");
        click(&mut app, &mut native, "wizard-customize-bars");
        assert_eq!(step(&app), wizard::Step::Bars);
        let _ = app.update(Message::Wizard(wizard::Message::KeepBars(false)));
        native.text_bounds(
            app.settings_view(),
            crate::settings::desktop::islands::MISSING,
        );
        for (theme, name) in &themes {
            native.capture(
                app.settings_view(),
                theme,
                &format!("on07-bars-{}-{name}", size.width),
            );
        }
        let _ = app.update(Message::Wizard(wizard::Message::Show(
            wizard::Step::Widgets,
        )));
        if !app.wizard.as_ref().unwrap().widgets.grouped {
            click(&mut app, &mut native, "wizard-widget-group");
        }
        let widgets = &app.wizard.as_ref().unwrap().widgets;
        assert!(widgets.grouped);
        let names = widgets.names(widgets.active());
        assert!(names[0].starts_with("Daily overview (clock"), "{names:?}");
        for daily in ["Clock", "Weather", "Calendar"] {
            assert!(!names.iter().any(|name| name == daily), "{names:?}");
        }
        let _ = app.update(Message::Wizard(wizard::Message::Show(wizard::Step::Ready)));
        native.text_bounds(app.settings_view(), &names.join(", "));
        for (theme, name) in &themes {
            native.capture(
                app.settings_view(),
                theme,
                &format!("on08-review-{}-{name}", size.width),
            );
        }
    }
}

/// ON-03: the Look step says everything a look changes, and Review and Done
/// name its light or dark mode and COSMIC accent.
#[test]
fn on03_look_names_style_and_accent_at_820() {
    if child("on03_look_names_style_and_accent_at_820") {
        return;
    }
    on03_look_names_style_and_accent(Size::new(820., 600.));
}

#[test]
fn on03_look_names_style_and_accent_at_1280() {
    if child("on03_look_names_style_and_accent_at_1280") {
        return;
    }
    on03_look_names_style_and_accent(Size::new(1280., 800.));
}

fn on03_look_names_style_and_accent(size: Size) {
    seed_desktop();
    let themes = [
        (cosmic::Theme::light(), "light"),
        (cosmic::Theme::dark(), "dark"),
    ];
    let colors = "Mode: Dark · Accent: Teal (all COSMIC apps)";
    let (mut app, mut native) = open(size);
    click(&mut app, &mut native, "wizard-start");
    assert_eq!(step(&app), wizard::Step::Look);
    native.text_bounds(app.settings_view(), "Choose a look");
    native.text_bounds(
        app.settings_view(),
        "A look brings its own widgets, dock and panel. Nothing changes until you apply.",
    );
    reveal(&mut app, &mut native, "wizard-look-calm");
    click(&mut app, &mut native, "wizard-look-calm");
    for (theme, name) in &themes {
        native.capture(
            app.settings_view(),
            theme,
            &format!("on03-look-{}-{name}", size.width),
        );
    }
    let _ = app.update(Message::Wizard(wizard::Message::Show(wizard::Step::Ready)));
    native.text_bounds(app.settings_view(), &format!("Slow morning\n{colors}"));
    for (theme, name) in &themes {
        native.capture(
            app.settings_view(),
            theme,
            &format!("on03-review-{}-{name}", size.width),
        );
    }
    click(&mut app, &mut native, "wizard-apply");
    assert_eq!(step(&app), wizard::Step::Done);
    let lines = &app.wizard.as_ref().unwrap().applied.as_ref().unwrap().lines;
    let look = lines.iter().position(|line| line == "Look: Slow morning");
    assert_eq!(
        look.map(|at| lines[at + 1].as_str()),
        Some(colors),
        "{lines:?}"
    );
    native.text_bounds(app.settings_view(), colors);
    for (theme, name) in &themes {
        native.capture(
            app.settings_view(),
            theme,
            &format!("on03-done-{}-{name}", size.width),
        );
    }
}

/// ON-14: a fresh wizard starts on My current desktop, and going on without
/// picking a look keeps the desktop's own colors.
#[test]
fn on14_look_step_starts_on_the_current_desktop_at_820() {
    if child("on14_look_step_starts_on_the_current_desktop_at_820") {
        return;
    }
    on14_look_step_starts_on_the_current_desktop(Size::new(820., 600.));
}

#[test]
fn on14_look_step_starts_on_the_current_desktop_at_1280() {
    if child("on14_look_step_starts_on_the_current_desktop_at_1280") {
        return;
    }
    on14_look_step_starts_on_the_current_desktop(Size::new(1280., 800.));
}

fn on14_look_step_starts_on_the_current_desktop(size: Size) {
    seed_desktop();
    let themes = [
        (cosmic::Theme::light(), "light"),
        (cosmic::Theme::dark(), "dark"),
    ];
    let (mut app, mut native) = open(size);
    click(&mut app, &mut native, "wizard-start");
    assert_eq!(step(&app), wizard::Step::Look);
    assert_eq!(app.wizard.as_ref().unwrap().look, None);
    native.bounds(app.settings_view(), "wizard-look-current");
    for (theme, name) in &themes {
        native.capture(
            app.settings_view(),
            theme,
            &format!("on14-look-{}-{name}", size.width),
        );
    }
    click(&mut app, &mut native, "wizard-next");
    assert_eq!(step(&app), wizard::Step::Widgets);
    assert_eq!(app.wizard.as_ref().unwrap().look, None);
    let _ = app.update(Message::Wizard(wizard::Message::Show(wizard::Step::Ready)));
    native.text_bounds(app.settings_view(), "My current desktop");
    for (theme, name) in &themes {
        native.capture(
            app.settings_view(),
            theme,
            &format!("on14-review-{}-{name}", size.width),
        );
    }
}

#[test]
fn setup_explains_optional_content_and_links_to_clipboard_without_collecting() {
    if child("setup_explains_optional_content_and_links_to_clipboard_without_collecting") {
        return;
    }
    seed_desktop();
    let (mut app, mut native) = open(Size::new(820., 600.));
    click(&mut app, &mut native, "wizard-start");
    let _ = app.update(Message::Wizard(wizard::Message::Show(
        wizard::Step::Widgets,
    )));
    let selected = [
        Widget::Github,
        Widget::Countdown,
        Widget::Habits,
        Widget::Clipboard,
    ];
    for widget in wizard::widgets::CHOICES {
        if app.wizard.as_ref().unwrap().widgets.selected(widget) != selected.contains(&widget) {
            let _ = app.update(Message::Wizard(wizard::Message::Widget(widget)));
        }
    }
    click(&mut app, &mut native, "wizard-next");
    assert_eq!(step(&app), wizard::Step::Ready);
    // What is still optional is offered after Apply, where it can be opened.
    assert!(
        !native
            .all_text(app.settings_view())
            .iter()
            .any(|line| line.contains("Optional in Widgets"))
    );
    assert!(!app.config.clipboard.capture);
    assert!(
        !Config::load().clipboard.enabled,
        "a preview never enables widgets"
    );
    native.capture(
        app.settings_view(),
        &cosmic::Theme::light(),
        "setup-optional-review-820",
    );
    let draft = app.wizard.as_ref().unwrap();
    let plan = draft.widget_plan(&app.config);
    assert_eq!(plan.visible.len(), selected.len());
    for w in selected {
        assert!(plan.visible.contains(&w));
        let card = plan
            .snapshot
            .widgets
            .iter()
            .find(|g| g.key == w.key())
            .unwrap();
        for axis in 0..2 {
            assert!(card.size[axis] > 0. && card.position[axis] >= 0.);
            assert!(card.position[axis] + card.size[axis] <= plan.snapshot.screen[axis]);
        }
    }
    click(&mut app, &mut native, "inspect-desktop");
    native.capture(
        app.settings_view(),
        &cosmic::Theme::dark(),
        "setup-optional-full-820",
    );
    click(&mut app, &mut native, "inspect-back");
    click(&mut app, &mut native, "wizard-apply");
    assert_eq!(step(&app), wizard::Step::Done);
    assert!(Config::load().clipboard.enabled);
    assert!(!Config::load().clipboard.capture);
    let footer = native.bounds(app.settings_view(), "wizard-finish");
    for (key, page) in [
        ("github", Page::Github),
        ("countdown", Page::Countdown),
        ("habits", Page::Habits),
        ("clipboard", Page::Clipboard),
    ] {
        native.scroll(app.settings_view(), "wizard-body", 0.);
        let id = format!("wizard-done-{key}");
        let bounds = native.bounds(app.settings_view(), &id);
        let overflow = bounds.y + bounds.height - (footer.y - 46.);
        if overflow > 0. {
            native.scroll(app.settings_view(), "wizard-body", overflow);
        }
        let target = native.bounds(app.settings_view(), &id);
        assert!(target.y > 0. && target.y + target.height < footer.y);
        assert!(target.x > 0. && target.x + target.width <= native.size.width);
        if key == "clipboard" {
            native.capture(
                app.settings_view(),
                &cosmic::Theme::dark(),
                "setup-optional-done-820",
            );
            click(&mut app, &mut native, &id);
            assert!(app.wizard.is_none());
            assert_eq!(app.page, page);
            native.bounds(app.settings_view(), "clipboard-capture");
        } else {
            let point = target.center();
            let _ = native.event(
                app.settings_view(),
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
                point,
            );
            let messages = native
                .event(
                    app.settings_view(),
                    Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
                    point,
                )
                .0;
            assert!(
                matches!(messages.as_slice(), [Message::FinishSetupTo(p)] if *p == page),
                "{key}: {messages:?}"
            );
        }
    }
    assert!(!Config::load().clipboard.capture);
    assert!(Config::load().github.repository.is_none());
}

/// ON-04: Done says where the way back lives once it closes, and Show
/// Changes finishes setup there.
#[test]
fn workspace_setup_link_opens_workspaces_without_enabling_an_identity() {
    if child("workspace_setup_link_opens_workspaces_without_enabling_an_identity") {
        return;
    }
    seed_desktop();
    let (mut app, mut native) = open(Size::new(820., 600.));
    click(&mut app, &mut native, "wizard-start");
    reveal(&mut app, &mut native, "wizard-look-calm");
    click(&mut app, &mut native, "wizard-look-calm");
    let _ = app.update(Message::Wizard(wizard::Message::Show(wizard::Step::Ready)));
    click(&mut app, &mut native, "wizard-apply");
    assert_eq!(step(&app), wizard::Step::Done);
    native.scroll(app.settings_view(), "wizard-body", 0.);
    let footer = native.bounds(app.settings_view(), "wizard-finish");
    let link = native.bounds(app.settings_view(), "wizard-done-workspaces");
    let overflow = link.y + link.height - (footer.y - 46.);
    if overflow > 0. {
        native.scroll(app.settings_view(), "wizard-body", overflow);
    }
    native.capture(
        app.settings_view(),
        &cosmic::Theme::dark(),
        "workspace-setup-link",
    );
    click(&mut app, &mut native, "wizard-done-workspaces");
    assert!(app.wizard.is_none());
    assert_eq!(app.page, Page::DesktopWindows);
    assert_eq!(app.search_selected, Some(navigation::WORKSPACE_IDENTITIES));
    assert!(navigation::search("workspace identities").contains(&navigation::WORKSPACE_IDENTITIES));
    native.operate(
        app.settings_view(),
        Box::new(navigation::Reveal::target("workspace-identities")),
    );
    let identity = native.bounds(app.settings_view(), "workspace-identities");
    assert!(identity.height > 0. && identity.center_y() < native.size.height);
    native.capture(
        app.settings_view(),
        &cosmic::Theme::dark(),
        "workspace-setup-destination",
    );
    assert!(Config::load().onboarded);
    assert!(Config::load().workspace_identities.empty());
}

#[test]
fn on04_done_points_to_changes_at_820() {
    if child("on04_done_points_to_changes_at_820") {
        return;
    }
    on04_done_points_to_changes(Size::new(820., 600.));
}

#[test]
fn on04_done_points_to_changes_at_1280() {
    if child("on04_done_points_to_changes_at_1280") {
        return;
    }
    on04_done_points_to_changes(Size::new(1280., 800.));
}

fn on04_done_points_to_changes(size: Size) {
    seed_desktop();
    let themes = [
        (cosmic::Theme::light(), "light"),
        (cosmic::Theme::dark(), "dark"),
    ];
    let (mut app, mut native) = open(size);
    click(&mut app, &mut native, "wizard-start");
    reveal(&mut app, &mut native, "wizard-look-calm");
    click(&mut app, &mut native, "wizard-look-calm");
    let _ = app.update(Message::Wizard(wizard::Message::Show(wizard::Step::Ready)));
    click(&mut app, &mut native, "wizard-apply");
    assert_eq!(step(&app), wizard::Step::Done);
    native.text_bounds(app.settings_view(), "Changed your mind?");
    native.text_bounds(
        app.settings_view(),
        "You can undo setup at any time, in Settings under Changes.",
    );
    // Done has Finish where the other steps have Next.
    native.scroll(app.settings_view(), "wizard-body", 0.);
    let footer = native.bounds(app.settings_view(), "wizard-finish");
    let bounds = native.bounds(app.settings_view(), "wizard-done-changes");
    assert!(
        bounds.y + bounds.height < footer.y,
        "recovery is visible: {bounds:?} vs {footer:?}"
    );
    for (theme, name) in &themes {
        native.capture(
            app.settings_view(),
            theme,
            &format!("on04-done-{}-{name}", size.width),
        );
    }
    click(&mut app, &mut native, "wizard-done-changes");
    assert!(app.wizard.is_none());
    assert_eq!(app.page, Page::Changes);
    assert!(Config::load().onboarded);
    native.bounds(app.settings_view(), "changes-earlier");
    for (theme, name) in &themes {
        native.capture(
            app.settings_view(),
            theme,
            &format!("on04-changes-{}-{name}", size.width),
        );
    }
}

/// ON-15: widgets that don't fit say so once, beside a disabled Next, with
/// how to continue, instead of a Choose widgets button on that same step.
#[test]
fn on15_crowded_widgets_say_so_once_at_820() {
    if child("on15_crowded_widgets_say_so_once_at_820") {
        return;
    }
    on15_crowded_widgets_say_so_once(Size::new(820., 600.));
}

#[test]
fn on15_crowded_widgets_say_so_once_at_1280() {
    if child("on15_crowded_widgets_say_so_once_at_1280") {
        return;
    }
    on15_crowded_widgets_say_so_once(Size::new(1280., 800.));
}

fn on15_crowded_widgets_say_so_once(size: Size) {
    seed_desktop();
    let themes = [
        (cosmic::Theme::light(), "light"),
        (cosmic::Theme::dark(), "dark"),
    ];
    let (mut app, mut native) = open(size);
    click(&mut app, &mut native, "wizard-start");
    reveal(&mut app, &mut native, "wizard-look-calm");
    click(&mut app, &mut native, "wizard-look-calm");
    let _ = app.update(Message::Wizard(wizard::Message::Show(
        wizard::Step::Widgets,
    )));
    let wizard = app.wizard.as_mut().unwrap();
    wizard.shrink_display([400., 300.]);
    let error = wizard
        .widget_plan(&app.config)
        .error
        .expect("too many widgets");
    assert!(error.ends_with(" needs more room."), "{error}");
    let grouped = app.wizard.as_ref().unwrap().widgets.grouped;
    let fix = "Remove a widget to continue.";
    let note = format!("{error} {fix}");
    native.text_bounds(app.settings_view(), &note);
    assert!(native.text_all(app.settings_view(), &error).is_empty());
    assert!(
        native
            .text_all(app.settings_view(), "Choose widgets")
            .is_empty()
    );
    native.text_bounds(app.settings_view(), "Review setup");
    native.bounds(app.settings_view(), "wizard-step-error");
    for (theme, name) in &themes {
        native.capture(
            app.settings_view(),
            theme,
            &format!("on15-widgets-{}-{name}", size.width),
        );
    }
    // Next does nothing until the widgets fit.
    click(&mut app, &mut native, "wizard-next");
    assert_eq!(step(&app), wizard::Step::Widgets);
    // The same words whether or not the daily widgets share one card.
    let _ = app.update(Message::Wizard(wizard::Message::GroupWidgets(!grouped)));
    let wizard = app.wizard.as_mut().unwrap();
    wizard.shrink_display([400., 300.]);
    let error = wizard
        .widget_plan(&app.config)
        .error
        .expect("still too many");
    native.text_bounds(app.settings_view(), &format!("{error} {fix}"));
    assert!(
        native
            .text_all(app.settings_view(), "Choose widgets")
            .is_empty()
    );
}

fn draft_city(name: &str) -> City {
    City {
        name: name.into(),
        latitude: 45.8,
        longitude: 15.98,
        admin1: String::new(),
        country: "Croatia".into(),
        timezone: Some("Europe/Zagreb".into()),
    }
}

#[test]
fn matched_weather_city_can_be_changed_from_review_and_undone_with_the_layout() {
    if child("matched_weather_city_can_be_changed_from_review_and_undone_with_the_layout") {
        return;
    }
    seed_desktop();
    let (mut app, mut frame) = open(Size::new(820., 600.));
    for id in ["wizard-start", "wizard-look-racing-orange", "wizard-next"] {
        click(&mut app, &mut frame, id);
    }
    assert!(app.wizard.as_ref().unwrap().widgets.signature);
    reveal(&mut app, &mut frame, "wizard-city");
    let field = frame.bounds(app.settings_view(), "wizard-city");
    assert!(field.width >= 160. && field.y + field.height < frame.size.height);
    frame.capture(
        app.settings_view(),
        &cosmic::Theme::dark(),
        "setup-matched-weather-820",
    );
    // Leaving this optional field blank must still allow Review.
    click(&mut app, &mut frame, "wizard-next");
    assert_eq!(step(&app), wizard::Step::Ready);
    click(&mut app, &mut frame, "wizard-review-weather");
    assert_eq!(step(&app), wizard::Step::Widgets);
    assert!(app.city_editing);
    app.cities = vec![draft_city("Zagreb")];
    reveal(&mut app, &mut frame, "wizard-city-0");
    click(&mut app, &mut frame, "wizard-city-0");
    assert!(!app.city_editing);
    assert!(Config::load().location.is_none());
    reveal(&mut app, &mut frame, "wizard-edit-city");
    click(&mut app, &mut frame, "wizard-edit-city");
    let _ = app.update(Message::CityInput("stale".into()));
    let generation = app.city_search.generation;
    reveal(&mut app, &mut frame, "wizard-cancel-city");
    click(&mut app, &mut frame, "wizard-cancel-city");
    assert!(app.city_search.deadline.is_none());
    assert_ne!(app.city_search.generation, generation);
    click(&mut app, &mut frame, "wizard-next");
    frame.text_bounds(app.settings_view(), "Zagreb");
    click(&mut app, &mut frame, "wizard-review-weather");
    assert!(app.wizard.as_ref().unwrap().widgets.signature);
    app.cities = vec![draft_city("Rijeka")];
    let _ = app.update(Message::ChooseCity(0));
    click(&mut app, &mut frame, "wizard-next");
    frame.text_bounds(app.settings_view(), "Rijeka");
    assert!(Config::load().location.is_none());
    click(&mut app, &mut frame, "wizard-apply");
    assert_eq!(step(&app), wizard::Step::Done);
    assert_eq!(Config::load().location.unwrap().name, "Rijeka");
    click(&mut app, &mut frame, "wizard-undo");
    assert!(Config::load().location.is_none());
}

#[test]
fn removing_weather_cancels_search_and_keeps_the_saved_city() {
    if child("removing_weather_cancels_search_and_keeps_the_saved_city") {
        return;
    }
    use wizard::{Message as Edit, Step};
    seed_desktop();
    let city = draft_city("Zagreb").location();
    Config::save_changes(json!({
        "location": city, "enabled_widgets":["clock","weather"], "glance":{"enabled":false}
    }))
    .unwrap();
    let (mut app, mut frame) = open(Size::new(820., 600.));
    let _ = app.update(Message::Wizard(Edit::Show(Step::Widgets)));
    reveal(&mut app, &mut frame, "wizard-edit-city");
    click(&mut app, &mut frame, "wizard-edit-city");
    app.cities = vec![draft_city("Split")];
    let _ = app.update(Message::ChooseCity(0));
    let _ = app.update(Message::EditCity(true));
    let _ = app.update(Message::CityInput("old query".into()));
    let generation = app.city_search.generation;
    assert!(app.city_search.deadline.is_some());
    let _ = app.update(Message::Wizard(Edit::Widget(Widget::Weather)));
    assert!(app.city_search.deadline.is_none() && !app.city_editing);
    assert_ne!(app.city_search.generation, generation);
    let _ = app.update(Message::Cities(generation, Ok(vec![draft_city("Stale")])));
    assert!(app.cities.is_empty());
    click(&mut app, &mut frame, "wizard-next");
    assert!(
        frame
            .try_bounds(app.settings_view(), "wizard-review-weather")
            .is_none()
    );
    let wizard = app.wizard.as_ref().unwrap();
    assert_eq!(
        wizard.city.as_ref().unwrap().name,
        "Split",
        "preserve the draft"
    );
    assert!(
        !wizard
            .summary_lines(&app.config)
            .iter()
            .any(|s| s.contains("Split"))
    );
    click(&mut app, &mut frame, "wizard-apply");
    assert_eq!(step(&app), Step::Done);
    assert!(!Config::load().widget_selected(Widget::Weather));
    assert_eq!(Config::load().location, Some(city));
}

#[test]
fn the_weather_city_row_fits_a_narrow_window() {
    if child("the_weather_city_row_fits_a_narrow_window") {
        return;
    }
    Config::save_changes(json!({"enabled_widgets":["clock","weather"],"glance":{"enabled":false}}))
        .unwrap();
    for size in [Size::new(640., 600.), Size::new(820., 600.)] {
        let (mut app, mut native) = open(size);
        let _ = app.update(Message::Wizard(wizard::Message::Show(
            wizard::Step::Widgets,
        )));
        assert!(app.config.location.is_none());
        reveal(&mut app, &mut native, "wizard-city");
        if std::env::var_os("DESKTOP_CARDS_LAYOUT_EVIDENCE").is_some() {
            native.capture(
                app.settings_view(),
                &cosmic::Theme::light(),
                &format!("s10-wizard-city-{}", size.width),
            );
        }
        let title = native.text_bounds(app.settings_view(), "Weather city");
        let field = native.bounds(app.settings_view(), "wizard-city");
        assert!(
            title.height < 24.,
            "{size:?}: the city label wraps: {title:?}"
        );
        assert!(
            (title.center_y() - field.center_y()).abs() <= 2.,
            "{size:?}: city and its field should share one line"
        );
        assert!(
            field.width >= 160.,
            "{size:?}: room to type a city: {field:?}"
        );
        assert!(
            field.x + field.width <= size.width,
            "{size:?}: the field stays on screen: {field:?}"
        );
    }
}

/// H6: Apply requests startup and keeps the pre-setup state for Undo.
/// Apply starts the widgets with the systemctl steps Done used to run
/// (never in a preview), remembers how they ran for Undo setup, and closing
/// the window on the ending finishes setup the way Done does.
#[test]
fn h6_apply_starts_the_widgets_and_closing_the_ending_finishes_setup() {
    if child("h6_apply_starts_the_widgets_and_closing_the_ending_finishes_setup") {
        return;
    }
    let verbs = |steps: Vec<(Vec<&'static str>, &'static str)>| {
        steps.into_iter().map(|(args, _)| args).collect::<Vec<_>>()
    };
    assert_eq!(
        verbs(setup_start_steps(true)),
        vec![vec!["enable", "--now"]]
    );
    assert_eq!(
        verbs(setup_start_steps(false)),
        vec![vec!["disable"], vec!["start"]]
    );
    // Undo setup puts back a first run's stopped widgets.
    assert_eq!(
        verbs(setup_restore_steps(wizard::Service {
            running: false,
            startup: false,
        })),
        vec![vec!["disable"], vec!["stop"]]
    );
    assert_eq!(
        verbs(setup_restore_steps(wizard::Service {
            running: true,
            startup: true,
        })),
        vec![vec!["enable"], vec!["start"]]
    );
    seed_desktop();
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    let size = Size::new(1020., 760.);
    let first_run = wizard::Service {
        running: false,
        startup: false,
    };
    let apply = |app: &mut Settings, native: &mut Native, look: &str| {
        app.service_known = true;
        app.service = ServiceState {
            standalone: false,
            running: false,
            startup: false,
        };
        click(app, native, "wizard-start");
        reveal(app, native, &format!("wizard-look-{look}"));
        click(app, native, &format!("wizard-look-{look}"));
        for _ in 0..2 {
            click(app, native, "wizard-next");
        }
        click(app, native, "wizard-apply");
        assert_eq!(step(app), wizard::Step::Done);
    };
    let (mut app, mut native) = open(size);
    apply(&mut app, &mut native, "focus");
    let applied = app.wizard.as_ref().unwrap().applied.clone().unwrap();
    assert_eq!(applied.service_before, Some(first_run));
    // Kept with the progress, so Undo setup still knows after reopening.
    let resumed =
        wizard::Wizard::resume(&store, false, wizard::Bars::starter(false), true).unwrap();
    assert_eq!(resumed.applied.unwrap().service_before, Some(first_run));
    // Closing the window on the ending is Done: nothing to resume.
    assert!(app.on_app_exit().is_none());
    assert!(app.wizard.is_none());
    assert!(Config::load().onboarded);
    assert!(!wizard::Wizard::pending(&store));
    assert!(!app.needs_setup());

    // Closing after Undo setup keeps the choices and says it was undone.
    let (mut app, mut native) = open(size);
    apply(&mut app, &mut native, "calm");
    click(&mut app, &mut native, "wizard-undo");
    assert!(app.wizard.as_ref().unwrap().undone);
    assert!(app.wizard.as_ref().unwrap().applied.is_none());
    assert!(app.on_app_exit().is_none());
    assert!(wizard::Wizard::pending(&store));
    let (app, mut native) = open(size);
    let wizard = app.wizard.as_ref().unwrap();
    assert_eq!(wizard.step, wizard::Step::Done);
    assert!(wizard.undone);
    native.text_bounds(app.settings_view(), "Your desktop is back as it was");
    native.bounds(app.settings_view(), "wizard-restored-art");
    // A failure while saving the draft must remain readable and actionable.
    let mut app = app;
    app.wizard.as_mut().unwrap().error = Some("Could not save the setup choices".into());
    native.bounds(app.settings_view(), "wizard-step-error");
    native.bounds(app.settings_view(), "wizard-close");
    assert!(
        native
            .try_bounds(app.settings_view(), "wizard-restored-art")
            .is_none()
    );
}

/// A 600px window can have just 552px below the native title bar.
/// The setup actions and data choice cannot depend on scrolling to the end.
#[test]
fn switching_looks_replaces_only_automatic_widget_choices() {
    if child("switching_looks_replaces_only_automatic_widget_choices") {
        return;
    }
    seed_desktop();
    let (mut app, _) = open(Size::new(820., 552.));
    let widgets = |app: &Settings| app.wizard.as_ref().unwrap().widgets.clone();
    let choose = |app: &mut Settings, id| {
        let _ = app.update(Message::Wizard(wizard::Message::Look(id)));
        assert!(app.wizard.as_ref().unwrap().error.is_none());
    };
    let original = widgets(&app);
    choose(&mut app, "evening");
    assert!(widgets(&app).selected(Widget::Music));
    choose(&mut app, "calm");
    let calm = widgets(&app);
    assert!(calm.selected(Widget::Notes) && !calm.selected(Widget::Music));
    assert!(calm.pending && !calm.customized && !calm.can_undo());
    let _ = app.update(Message::Wizard(wizard::Message::KeepCurrent));
    assert_eq!(widgets(&app).active(), original.active());
    assert!(!widgets(&app).pending);

    choose(&mut app, "calm");
    // Keeping the own layout once holds for every look tried after it.
    let _ = app.update(Message::Wizard(wizard::Message::Start));
    choose(&mut app, "racing-orange");
    assert_eq!(widgets(&app).active(), [Widget::Weather]);
    let _ = app.update(Message::Wizard(wizard::Message::MatchTheme(false)));
    for (id, wallpaper) in [
        ("racing-orange", "racing-orange"),
        ("tidal-jade", "halcyon-calm"),
        ("halcyon-wing", "halcyon-wing"),
        ("blue-orbit", "blue-orbit"),
        ("rose-silk", "rose-silk"),
        ("inkstone", "inkstone"),
        ("lemon-coast", "lemon-coast"),
        ("dune-paper", "halcyon-paper"),
        ("violet-hour", "halcyon-evening"),
    ] {
        choose(&mut app, id);
        let shown = app.wizard_wallpaper(app.wizard.as_ref().unwrap()).unwrap();
        assert_eq!(
            shown.id(),
            view::profiles::bundled_handle(wallpaper).unwrap().id(),
            "{id}"
        );
        assert!(!widgets(&app).pending, "{id}");
    }
    assert_eq!(widgets(&app).active(), original.active());
    assert!(
        !widgets(&app).pending,
        "a color-only look must not rearrange widgets"
    );

    choose(&mut app, "calm");
    let _ = app.update(Message::Wizard(wizard::Message::Widget(Widget::Music)));
    let mine = widgets(&app);
    assert!(mine.customized && mine.selected(Widget::Music));
    choose(&mut app, "evening");
    assert_eq!(widgets(&app).active(), mine.active());
    let _ = app.update(Message::Wizard(wizard::Message::UseSetupWidgets));
    assert!(!widgets(&app).customized);
    choose(&mut app, "calm");
    assert_eq!(widgets(&app).active(), calm.active());
}

#[test]
fn edge_handle_is_a_previewed_first_run_choice_and_can_be_left_alone() {
    if child("edge_handle_is_a_previewed_first_run_choice_and_can_be_left_alone") {
        return;
    }
    seed_desktop();
    let (mut app, mut native) = open(Size::new(820., 552.));
    click(&mut app, &mut native, "wizard-start");
    click(&mut app, &mut native, "wizard-look-calm");
    click(&mut app, &mut native, "wizard-next");
    click(&mut app, &mut native, "wizard-customize-bars");
    click(&mut app, &mut native, "wizard-bars-custom");
    click(&mut app, &mut native, "wizard-next");
    assert_eq!(step(&app), wizard::Step::Ready);
    let handle = native.bounds(app.settings_view(), "preview-edge-handle");
    assert!(handle.width >= 2. && handle.height > 36., "{handle:?}");
    let toggle = native.bounds(app.settings_view(), "wizard-edge-handle");
    let apply = native.bounds(app.settings_view(), "wizard-apply");
    assert!(
        toggle.y + toggle.height < apply.y,
        "{toggle:?} vs {apply:?}"
    );
    click(&mut app, &mut native, "wizard-edge-handle");
    assert!(!app.wizard.as_ref().unwrap().show_edge_handle);
    assert!(
        native
            .try_bounds(app.settings_view(), "preview-edge-handle")
            .is_none()
    );
    let summary = app.wizard.as_ref().unwrap().summary_lines(&app.config);
    assert!(!summary.iter().any(|s| s.starts_with("Edge menu")));
    assert!(
        summary.iter().any(|s| s.starts_with("Panel")),
        "{summary:?}"
    );
    assert!(Config::load().edge_menu.is_default());
    click(&mut app, &mut native, "wizard-apply");
    assert_eq!(step(&app), wizard::Step::Done);
    assert!(Config::load().edge_menu.is_default());
}

#[test]
fn applying_setup_starts_islands_and_undo_returns_the_earlier_panel() {
    if child("applying_setup_starts_islands_and_undo_returns_the_earlier_panel") {
        return;
    }
    use crate::desktop::islands::{CompatibilityStatus, Installation, Provenance};
    use crate::settings::updates::{Identity, UpdateChannel, islands::Phase};
    use wizard::{Message as Edit, Step, service::Change};
    seed_desktop();
    crate::desktop::islands::fixture_installed(&desktop_root());
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    let package = |status: CompatibilityStatus| Installation::Installed {
        provenance: Provenance::Package,
        enabled: status != CompatibilityStatus::Disabled,
        compatible: (status == CompatibilityStatus::Ready).then_some(true),
        status: Some(status),
        diagnostics: String::new(),
    };
    let size = Size::new(820., 552.);
    // Nothing here runs a switch: the tasks are dropped, the phase shows
    // what was asked for.
    let apply = |status: CompatibilityStatus, match_bars: bool| {
        wizard::Wizard::forget(&store);
        let (mut app, mut native) = open(size);
        app.updates.identity = Some(Identity {
            channel: UpdateChannel::Apt,
            architecture: Some("amd64".into()),
            installed_version: Some(env!("CARGO_PKG_VERSION").into()),
            evidence: Some("verified".into()),
            islands_match: crate::installation::IslandsMatch::Ready,
            ..Identity::default()
        });
        app.installation_busy = false;
        app.desktop.islands.compatible = status == CompatibilityStatus::Ready;
        app.desktop.islands.installation = package(status);
        click(&mut app, &mut native, "wizard-start");
        click(&mut app, &mut native, "wizard-look-halcyon-wing");
        if !match_bars {
            click(&mut app, &mut native, "wizard-layout-keep");
        }
        assert_eq!(app.wizard.as_ref().unwrap().chose_islands(), match_bars);
        DRAW_REAL_SERVICE.with(|real| real.set(true));
        drop(app.update(Message::Wizard(Edit::ApplyAll)));
        DRAW_REAL_SERVICE.with(|real| real.set(false));
        let wizard = app.wizard.as_ref().unwrap();
        assert_eq!(wizard.step, Step::Done, "{:?}", wizard.error);
        // Undo waits until the widgets have started.
        let Change::Pending(request) = wizard.service_change else {
            panic!("setup did not start the widgets");
        };
        drop(app.update(Message::SetupServiceDone(request, Ok(()))));
        app
    };
    let undo = |app: &mut Settings| {
        DRAW_REAL_SERVICE.with(|real| real.set(true));
        drop(app.update(Message::Wizard(Edit::UndoSetup)));
        DRAW_REAL_SERVICE.with(|real| real.set(false));
        assert!(app.wizard.as_ref().unwrap().undone);
    };
    let started = |app: &Settings| {
        let wizard = app.wizard.as_ref().unwrap();
        wizard.applied.as_ref().unwrap().started_islands
    };

    // Keeping the bars leaves the panel alone.
    let mut app = apply(CompatibilityStatus::Disabled, false);
    assert!(!started(&app));
    assert_eq!(app.updates.islands.phase, Phase::Idle);
    undo(&mut app);
    drop(app);

    // Choosing floating groups starts the panel that draws them.
    let mut app = apply(CompatibilityStatus::Disabled, true);
    assert!(started(&app));
    assert_eq!(app.updates.islands.phase, Phase::Enabling);
    // Undo waits for the switch in progress, then goes back.
    undo(&mut app);
    assert_eq!(app.updates.islands.phase, Phase::Enabling);
    app.updates.islands.phase = Phase::Idle;
    app.desktop.islands.compatible = true;
    app.desktop.islands.installation = package(CompatibilityStatus::Ready);
    drop(crate::settings::updates::islands::follow(&mut app));
    assert_eq!(app.updates.islands.phase, Phase::Disabling);
    drop(app);

    // After a new COSMIC release only a sign-in starts it. The last page says
    // so first, above the list of what is done, and never offers a switch.
    let mut app = apply(CompatibilityStatus::Disabled, true);
    app.updates.islands.phase = Phase::Idle;
    app.desktop.islands.installation = package(CompatibilityStatus::ReleaseChanged);
    let mut native = Native::new(size);
    native.text_bounds(
        app.settings_view(),
        "Sign out and back in once to see Islands.",
    );
    let card = native.bounds(app.settings_view(), "islands-activation");
    let changes = native.text_bounds(app.settings_view(), "What changed");
    assert!(card.y + card.height <= changes.y, "{card:?} vs {changes:?}");
    native.bounds(app.settings_view(), "sign-out-islands");
    assert!(
        native
            .try_bounds(app.settings_view(), "switch-islands")
            .is_none()
    );
    undo(&mut app);
    assert_eq!(app.updates.islands.phase, Phase::Disabling);
    drop(app);

    // Islands from before setup stays when setup is undone.
    let mut app = apply(CompatibilityStatus::Ready, true);
    assert!(!started(&app));
    assert_eq!(app.updates.islands.phase, Phase::Idle);
    undo(&mut app);
    assert_eq!(app.updates.islands.phase, Phase::Idle);
}

#[test]
fn compact_setup_fits_the_last_dock_choice_and_explains_islands() {
    if child("compact_setup_fits_the_last_dock_choice_and_explains_islands") {
        return;
    }
    seed_desktop();
    let size = Size::new(820., 552.);
    let (mut app, mut native) = open(size);
    app.desktop.islands.installation = crate::desktop::islands::Installation::Absent;
    click(&mut app, &mut native, "wizard-start");
    click(&mut app, &mut native, "wizard-look-calm");
    click(&mut app, &mut native, "wizard-next");
    click(&mut app, &mut native, "wizard-customize-bars");
    click(&mut app, &mut native, "wizard-bars-custom");
    let last = native.bounds(app.settings_view(), "wizard-dock-hides");
    let next = native.bounds(app.settings_view(), "wizard-next");
    assert!(last.y + last.height + 12. <= next.y, "{last:?} vs {next:?}");
    native.text_bounds(
        app.settings_view(),
        crate::settings::desktop::islands::MISSING,
    );
}

#[test]
fn changing_gallery_columns_keeps_buttons_and_the_selected_look() {
    if child("changing_gallery_columns_keeps_buttons_and_the_selected_look") {
        return;
    }
    seed_desktop();
    let (mut app, mut native) = open(Size::new(820., 552.));
    click(&mut app, &mut native, "wizard-start");
    click(&mut app, &mut native, "wizard-look-calm");
    // Reuse one widget tree. Bounds alone do not draw a button's saved state.
    for (w, h) in [
        (820., 552.),
        (1280., 752.),
        (847., 592.),
        (1024., 652.),
        (820., 552.),
    ] {
        native.size = Size::new(w, h);
        let _ = app.update(Message::Resized(native.size));
        let _ = native.render(app.settings_view(), &cosmic::Theme::dark());
        native.text_bounds(app.settings_view(), "Selected · Slow morning");
    }
    click(&mut app, &mut native, "wizard-look-current");
    assert!(app.wizard.as_ref().unwrap().look.is_none());
}

#[test]
fn signature_setup_uses_each_assigned_screen_and_keeps_other_sizes() {
    if child("signature_setup_uses_each_assigned_screen_and_keeps_other_sizes") {
        return;
    }
    use crate::displays::{
        OutputEvent,
        test_support::{Wire, info},
    };
    seed_desktop();
    Config::save_changes(json!({
        "enabled_widgets":["clock"], "glance":{"enabled":false},
        "widget_display":"A",
        "widget_monitors":{"notes":{"display":"B"}, "music":{"display":"B"}},
        "monitor_layouts":{"notes":{"A":{"position":[0.12,0.7],"size":[318.,204.]}}},
        "widget_sizes":{"music":[360.,210.]}
    }))
    .unwrap();
    let before = wizard::widgets::raw().unwrap();
    let (mut app, _) = open(Size::new(820., 600.));
    let wire = Wire::new();
    for (id, output, size) in [(1, "A", (1920, 1080)), (2, "B", (720, 1280))] {
        let _ = app.update(Message::DisplayOutput(
            OutputEvent::Created(Some(info(Some(output), size))),
            wire.output(id),
        ));
    }
    for message in [
        wizard::Message::Look("halcyon-wing"),
        wizard::Message::Show(wizard::Step::Widgets),
        wizard::Message::WidgetDisplay(Some("B".into())),
    ] {
        let _ = app.update(Message::Wizard(message));
    }
    let plan = app.wizard.as_ref().unwrap().widget_plan(&app.config);
    assert!(plan.error.is_none(), "{:?}", plan.error);
    assert_eq!(plan.sizes.len(), 3);
    assert_eq!(plan.sizes["music"][0], plan.sizes["notes"][0]);
    assert_ne!(plan.sizes["music"][0], plan.sizes["devbox"][0]);
    assert!(plan.positions["music"][1] < plan.positions["notes"][1]);
    let _ = app.update(Message::Wizard(wizard::Message::ApplyAll));
    assert_eq!(step(&app), wizard::Step::Done);
    let applied = Config::load();
    for (key, display) in [("devbox", "A"), ("music", "B"), ("notes", "B")] {
        let record = &applied.monitor_layouts[key][display];
        assert_eq!(record.size, Some(plan.sizes[key]));
        assert_eq!(record.position, Some(plan.positions[key]));
    }
    assert_eq!(
        applied.monitor_layouts["notes"]["A"].size,
        Some([318., 204.])
    );
    assert_eq!(applied.widget_sizes["music"], [360., 210.]);
    let _ = app.update(Message::Wizard(wizard::Message::UndoSetup));
    assert_eq!(wizard::widgets::raw().unwrap(), before);
}

#[test]
fn theme_matching_leaves_vertical_bars_on_their_edges() {
    if child("theme_matching_leaves_vertical_bars_on_their_edges") {
        return;
    }
    use crate::desktop::panels::{Anchor, PanelKind};
    seed_desktop();
    crate::desktop::islands::fixture_installed(&desktop_root());
    for (name, edge) in [(DOCK, "Left"), (PANEL, "Right")] {
        let dir = desktop_root().join("system/cosmic").join(name).join("v1");
        for (key, value) in [
            ("anchor", edge),
            ("anchor_gap", "false"),
            ("margin", "1"),
            ("keep_style_on_maximize", "false"),
        ] {
            std::fs::write(dir.join(key), value).unwrap();
        }
    }
    let (mut app, mut frame) = open(Size::new(1100., 760.));
    for id in ["wizard-start", "wizard-look-violet-hour", "wizard-next"] {
        click(&mut app, &mut frame, id);
    }
    let setup = app.wizard.as_ref().unwrap();
    assert!(setup.uses_cover_bars() && setup.widgets.signature);
    assert!(!setup.bars.islands && !setup.bars.floating);
    let drafts = app.wizard_bar_drafts(setup);
    assert_eq!(drafts.len(), 2);
    for bar in drafts {
        let edge = match bar.kind() {
            PanelKind::Dock => Anchor::Left,
            PanelKind::Panel => Anchor::Right,
        };
        assert_eq!(bar.anchor().known(), Some(&edge));
        assert_eq!(bar.keep_style().known(), Some(&false));
        assert_eq!(bar.floating().known(), Some(&false));
    }
    click(&mut app, &mut frame, "wizard-next");
    let _ = app.update(Message::Wizard(wizard::Message::ApplyAll));
    assert_eq!(
        step(&app),
        wizard::Step::Done,
        "{:?}",
        app.wizard.as_ref().unwrap().error
    );
    for name in [PANEL, DOCK] {
        for key in ["anchor", "margin", "anchor_gap", "keep_style_on_maximize"] {
            assert_eq!(user(name, key), None, "{name} · {key}");
        }
    }
}

#[test]
fn theme_picker_stages_resumes_and_undoes_bars_and_widgets_together() {
    if child("theme_picker_stages_resumes_and_undoes_bars_and_widgets_together") {
        return;
    }
    use crate::desktop::panels::{PanelDraft, PanelKind};
    use wizard::{Message as Edit, Step};
    seed_desktop();
    crate::desktop::islands::fixture_installed(&desktop_root());
    Config::save_changes(json!({
        "enabled_widgets":["clock"], "glance":{"enabled":false},
        "widget_positions":{"clock":[0.06,0.92]}, "private_setting":{"keep":true}
    }))
    .unwrap();
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    let before = wizard::widgets::raw().unwrap();
    let keys = [
        "expand_to_edges",
        "anchor_gap",
        "margin",
        "keep_style_on_maximize",
        "plugins_center",
        "plugins_wings",
    ];
    let originals = || [PANEL, DOCK].map(|name| keys.map(|key| user(name, key)));
    let bars = originals();
    let size = Size::new(820., 552.);
    let (mut app, mut frame) = open(size);
    click(&mut app, &mut frame, "wizard-start");
    assert_eq!(step(&app), Step::Look);
    let theme = window_style::current(&app.config);
    let own = app.wizard.as_ref().unwrap().widgets.active();
    for id in crate::desktop::profiles::STARTER_THEMES {
        // One click gives everything the picture shows.
        click(&mut app, &mut frame, &format!("wizard-look-{id}"));
        let setup = app.wizard.as_ref().unwrap();
        assert!(setup.uses_cover_bars() && setup.widgets.signature, "{id}");
        assert_eq!(
            setup.widgets.active(),
            setup.arrangement().unwrap().widgets()
        );
        assert!(
            frame.overflowing_text(app.settings_view()).is_empty(),
            "{id}"
        );
        assert_eq!(originals(), bars);
        assert_eq!(wizard::widgets::raw().unwrap(), before, "{id}");
        if id == "halcyon-wing" {
            frame.capture(app.settings_view(), &theme, "themes-match-820");
        }
        click(&mut app, &mut frame, "wizard-layout-keep");
        let setup = app.wizard.as_ref().unwrap();
        assert!(setup.keep_bars && !setup.uses_cover_bars() && !setup.widgets.signature);
        assert_eq!(setup.widgets.active(), own);
        // The same box gives the look its own layout back.
        click(&mut app, &mut frame, "wizard-layout-keep");
        assert!(app.wizard.as_ref().unwrap().uses_cover_bars(), "{id}");
    }
    click(&mut app, &mut frame, "wizard-look-halcyon-wing");
    click(&mut app, &mut frame, "wizard-next");
    click(&mut app, &mut frame, "wizard-customize-bars");
    assert_eq!(step(&app), Step::Bars);
    drop(app);
    let (mut app, mut frame) = open(size);
    assert_eq!(step(&app), Step::Bars);
    assert!(app.wizard.as_ref().unwrap().uses_cover_bars());
    click(&mut app, &mut frame, "wizard-bars-keep");
    assert!(app.wizard.as_ref().unwrap().keep_bars);
    frame.text_bounds(app.settings_view(), "Match look bars");
    click(&mut app, &mut frame, "wizard-bars-custom");
    let setup = app.wizard.as_mut().unwrap();
    assert!(setup.uses_cover_bars() && setup.widgets.signature);
    setup.installation_changed(false);
    assert!(!setup.bars.islands);
    setup.installation_changed(true);
    assert!(setup.bars.islands);
    let setup = app.wizard.as_ref().unwrap();
    assert_eq!(setup.widgets.active(), profiles::signature::WIDGETS);
    assert!(setup.islands_available);
    let preview = app.wizard_bar_drafts(setup);
    assert_eq!(preview.len(), 2);
    for bar in &preview {
        assert_eq!(bar.keep_style().known(), Some(&true));
        assert_eq!(bar.floating().known(), Some(&true));
        if bar.kind() == PanelKind::Dock {
            assert_eq!(bar.extend().known(), Some(&false));
        } else {
            assert!(bar.islands().known().unwrap().enabled);
        }
    }
    frame.capture(app.settings_view(), &theme, "themes-bars-820");
    for (action, page) in [("wizard-back", Step::Widgets), ("wizard-next", Step::Ready)] {
        click(&mut app, &mut frame, action);
        assert_eq!(step(&app), page);
        frame.capture(app.settings_view(), &theme, &format!("themes-{page:?}-820"));
    }
    assert_eq!(originals(), bars);
    assert_eq!(wizard::widgets::raw().unwrap(), before);
    let _ = app.update(Message::Wizard(Edit::ApplyAll));
    assert_eq!(
        step(&app),
        Step::Done,
        "{:?}",
        app.wizard.as_ref().unwrap().error
    );
    for bar in preview {
        let applied = PanelDraft::load(&store, bar.kind()).unwrap();
        assert_eq!(bar.keep_style(), applied.keep_style());
        assert_eq!(bar.extend(), applied.extend());
        assert_eq!(bar.floating(), applied.floating());
        assert_eq!(bar.margin(), applied.margin());
        assert_eq!(bar.islands(), applied.islands());
    }
    let _ = app.update(Message::Wizard(Edit::UndoSetup));
    assert_eq!(originals(), bars);
    assert_eq!(wizard::widgets::raw().unwrap(), before);
}

#[test]
fn signature_setup_preserves_my_choices_and_applies_the_preview_as_one_change() {
    if child("signature_setup_preserves_my_choices_and_applies_the_preview_as_one_change") {
        return;
    }
    seed_desktop();
    Config::save_changes(json!({
        "enabled_widgets":["clock"], "glance":{"enabled":false},
        "widget_sizes":{"clock":[240.,150.],"notes":[360.,210.]},
        "widget_positions":{"clock":[0.03,0.9]}, "unknown":{"preserved":true}
    }))
    .unwrap();
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    let before = wizard::widgets::raw().unwrap();
    let (mut app, mut native) = open(Size::new(1280., 800.));
    let switch = "wizard-layout-keep";
    for id in ["wizard-start", "wizard-look-halcyon-wing", switch] {
        click(&mut app, &mut native, id);
    }
    assert_eq!(step(&app), wizard::Step::Look);
    assert!(!app.wizard.as_ref().unwrap().widgets.signature);
    let _ = app.update(Message::Wizard(wizard::Message::Widget(Widget::Focus)));
    let choices = app.wizard.as_ref().unwrap().widgets.active();
    assert!(choices.contains(&Widget::Focus));
    click(&mut app, &mut native, switch);
    assert!(app.wizard.as_ref().unwrap().widgets.signature);
    assert_eq!(
        app.wizard.as_ref().unwrap().widgets.active(),
        profiles::signature::WIDGETS
    );
    let restored =
        wizard::Wizard::resume(&store, false, wizard::Bars::starter(false), true).unwrap();
    assert!(restored.widgets.signature);
    click(&mut app, &mut native, switch);
    assert_eq!(app.wizard.as_ref().unwrap().widgets.active(), choices);
    for (w, h) in [(820., 552.), (1280., 800.)] {
        native.size = Size::new(w, h);
        let _ = app.update(Message::Resized(native.size));
        let control = native.bounds(app.settings_view(), switch);
        assert!(control.y + control.height <= h, "{control:?}");
        assert!(native.overflowing_text(app.settings_view()).is_empty());
        click(&mut app, &mut native, switch);
        assert!(native.overflowing_text(app.settings_view()).is_empty());
        native.capture(
            app.settings_view(),
            &cosmic::Theme::dark(),
            &format!("signature-setup-{w}"),
        );
        if w < 1000. {
            click(&mut app, &mut native, switch);
        }
    }
    let plan = app.wizard.as_ref().unwrap().widget_plan(&app.config);
    assert_eq!(plan.error, None);
    assert_eq!(plan.sizes.len(), 3);
    assert_eq!(plan.positions.len(), 3);
    assert_eq!(before, wizard::widgets::raw().unwrap());
    for page in [wizard::Step::Widgets, wizard::Step::Ready] {
        click(&mut app, &mut native, "wizard-next");
        assert_eq!(step(&app), page);
    }
    let _ = app.update(Message::Wizard(wizard::Message::ApplyAll));
    let wizard = app.wizard.as_ref().unwrap();
    assert!(wizard.error.is_none(), "{:?}", wizard.error);
    assert_eq!(step(&app), wizard::Step::Done);
    let applied = Config::load();
    assert_eq!(applied.enabled_widgets, ["devbox"]);
    assert!(applied.widgets_visible && applied.notes.enabled && applied.music.enabled);
    assert_eq!(applied.widget_sizes["clock"], [240., 150.]);
    assert_eq!(applied.widget_positions["clock"], [0.03, 0.9]);
    for widget in profiles::signature::WIDGETS {
        let key = widget.key();
        assert_eq!(applied.widget_sizes[key], plan.sizes[key]);
        assert_eq!(applied.widget_positions[key], plan.positions[key]);
    }
    let _ = app.update(Message::Wizard(wizard::Message::UndoSetup));
    assert_eq!(wizard::widgets::raw().unwrap(), before);
    let _ = app.update(Message::Wizard(wizard::Message::Show(wizard::Step::Look)));
    assert!(app.wizard.as_ref().unwrap().widgets.signature);
    let _ = app.update(Message::Wizard(wizard::Message::Look("blue-orbit")));
    let wizard = app.wizard.as_ref().unwrap();
    assert!(wizard.uses_cover_bars() && wizard.widgets.signature);
    assert_eq!(wizard.widgets.active(), [Widget::Music]);
    let _ = app.update(Message::Wizard(wizard::Message::MatchTheme(false)));
    assert_eq!(
        app.wizard.as_ref().unwrap().widgets.active(),
        choices,
        "the own widgets wait behind every look"
    );
}

#[test]
fn side_layout_wizard_respects_keep_bars_and_undoes_the_centered_group() {
    if child("side_layout_wizard_respects_keep_bars_and_undoes_the_centered_group") {
        return;
    }
    use crate::desktop::panels::{PanelDraft, PanelKind};
    use dock_islands_core::{Placement, Settings as Islands};
    use wizard::{Message as Edit, Step};
    seed_desktop();
    crate::desktop::islands::fixture_installed(&desktop_root());
    let key = crate::desktop::islands::key(PanelKind::Panel);
    let path = desktop_root()
        .join("config/cosmic")
        .join(key.namespace())
        .join("v1")
        .join(key.key());
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut original = Islands {
        enabled: true,
        placement: Placement::Separate,
        gap: 21,
        ..Default::default()
    };
    original.default_layout.together.position = 3200;
    let mut centered = original.clone();
    centered.placement = Placement::Together;
    centered.default_layout.together.position = dock_islands_core::BASIS / 2;
    std::fs::write(&path, ron::to_string(&original).unwrap()).unwrap();
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    let panel = || PanelDraft::load(&store, PanelKind::Panel).unwrap();
    let before = wizard::widgets::raw().unwrap();
    let size = Size::new(820., 552.);
    let (mut app, mut frame) = open(size);
    let _ = app.update(Message::Wizard(Edit::Show(Step::Look)));
    click(&mut app, &mut frame, "wizard-look-folio");
    let _ = app.update(Message::Wizard(Edit::Show(Step::Widgets)));
    let preset = crate::desktop::profiles::preset("folio");
    for keep in [true, false, true, false] {
        let _ = app.update(Message::Wizard(Edit::KeepBars(keep)));
        let setup = app.wizard.as_ref().unwrap();
        let preview = setup.preview_bar(panel(), preset.as_ref());
        assert_eq!(
            preview.islands().known(),
            Some(if keep { &original } else { &centered })
        );
        assert!(frame.overflowing_text(app.settings_view()).is_empty());
        assert_eq!(panel().islands().known(), Some(&original));
        assert_eq!(wizard::widgets::raw().unwrap(), before);
    }
    drop(app);
    let (mut app, _) = open(size);
    let _ = app.update(Message::Wizard(Edit::Show(Step::Ready)));
    let summary = app.wizard.as_ref().unwrap().summary_lines(&app.config);
    assert!(summary.iter().any(|line| line.contains("centered Islands")));
    let _ = app.update(Message::Wizard(Edit::ApplyAll));
    assert_eq!(step(&app), Step::Done);
    assert_eq!(panel().islands().known(), Some(&centered));
    assert_ne!(wizard::widgets::raw().unwrap(), before);
    let _ = app.update(Message::Wizard(Edit::UndoSetup));
    assert_eq!(panel().islands().known(), Some(&original));
    assert_eq!(wizard::widgets::raw().unwrap(), before);
}

#[test]
fn starter_reviews_follow_the_chosen_widgets_and_the_observed_desktop() {
    if child("starter_reviews_follow_the_chosen_widgets_and_the_observed_desktop") {
        return;
    }
    use crate::desktop::islands::{CompatibilityStatus, Installation, Provenance};
    use crate::layout_state::{self, Presence};
    use wizard::{Message as Edit, Step};
    seed_desktop();
    let original = wizard::widgets::raw().unwrap();
    // On a 1280 × 800 display, COSMIC can tile Settings at 852 × 532
    // including its title bar, even when the app requested more space.
    let (mut app, mut frame) = open(Size::new(852., 532.));
    frame.size = Size::new(852., 484.);
    let mut saw_islands = false;
    for ready in [false, true] {
        app.desktop.islands.compatible = ready;
        app.desktop.islands.installation = Installation::Installed {
            provenance: Provenance::Package,
            enabled: ready,
            compatible: Some(true),
            status: Some(if ready {
                CompatibilityStatus::Ready
            } else {
                CompatibilityStatus::Disabled
            }),
            diagnostics: String::new(),
        };
        app.wizard.as_mut().unwrap().installation_changed(true);
        app.config.location = ready.then(|| draft_city("Zagreb").location());
        let mut snapshot = layout_state::public_preview(&app.config);
        let music = snapshot
            .widgets
            .iter_mut()
            .find(|card| card.key == "music")
            .unwrap();
        music.presence = Some(if ready {
            Presence::Shown
        } else {
            Presence::WaitingForMusic
        });
        layout_state::publish(&snapshot, layout_state::next_generation());
        app.placement.refresh(&app.config);
        for id in crate::desktop::profiles::STARTER_THEMES {
            let expected = profiles::signature::Arrangement::for_theme(id).unwrap();
            for edit in [
                Edit::Show(Step::Look),
                Edit::Look(id),
                Edit::MatchTheme(true),
                Edit::Show(Step::Ready),
            ] {
                let _ = app.update(Message::Wizard(edit));
            }
            let draft = app.wizard.as_ref().unwrap();
            assert_eq!(draft.widgets.active(), expected.widgets(), "{id}");
            assert!(draft.uses_cover_bars(), "{id}");
            let has =
                |frame: &mut Native, key| frame.try_bounds(app.settings_view(), key).is_some();
            assert_eq!(
                has(&mut frame, "wizard-review-weather"),
                expected.widgets().contains(&Widget::Weather),
                "{id}"
            );
            if expected.widgets().contains(&Widget::Weather) {
                frame.text_bounds(
                    app.settings_view(),
                    if ready {
                        "Zagreb"
                    } else {
                        "No city selected · Sample forecast"
                    },
                );
            }
            assert_eq!(
                has(&mut frame, "wizard-review-music"),
                expected.widgets().contains(&Widget::Music) && !ready,
                "{id} ready={ready}"
            );
            saw_islands |= draft.bars.islands;
            assert_eq!(
                has(&mut frame, "wizard-review-host"),
                draft.bars.islands && !ready,
                "{id} ready={ready}"
            );
            assert!(
                frame.overflowing_text(app.settings_view()).is_empty(),
                "{id}"
            );
            let body = frame.bounds(app.settings_view(), "wizard-body");
            let disclosure = frame.text_bounds(app.settings_view(), "Share usage data");
            assert!(
                disclosure.y + disclosure.height <= body.y + body.height,
                "{id} disclosure {disclosure:?} outside {body:?}"
            );
            if matches!(id, "halcyon-wing" | "racing-orange") {
                for control in [
                    "wizard-review-weather",
                    "wizard-review-host",
                    "wizard-review-music",
                ] {
                    if let Some(bounds) = frame.try_bounds(app.settings_view(), control) {
                        assert!(
                            bounds.y + bounds.height <= body.y + body.height,
                            "{id} {control} {bounds:?} outside {body:?}"
                        );
                    }
                }
                frame.capture(
                    app.settings_view(),
                    &cosmic::Theme::dark(),
                    &format!("setup-review-{id}-ready-{ready}"),
                );
            }
        }
    }
    assert!(saw_islands);
    assert_eq!(wizard::widgets::raw().unwrap(), original);
}

#[test]
fn optional_layouts_resume_by_theme_then_apply_and_undo_as_one_change() {
    if child("optional_layouts_resume_by_theme_then_apply_and_undo_as_one_change") {
        return;
    }
    use crate::config::ClockAlignment;
    use wizard::{Message as Edit, Step};
    seed_desktop();
    Config::save_changes(json!({
        "enabled_widgets":["clock","calendar","weather"],
        "glance":{"enabled":true,"initialized":true,"show_clock":true,"show_calendar":true},
        "clock":{"alignment":"right","format_24h":false},
        "widget_positions":{"weather":[0.2,0.4]},
        "widget_sizes":{"weather":[350.,240.]},
        "project_roots":["/private/projects"]
    }))
    .unwrap();
    let before = wizard::widgets::raw().unwrap();
    let size = Size::new(820., 552.);
    let (mut app, mut frame) = open(size);
    for id in crate::desktop::profiles::STARTER_THEMES {
        let layout = profiles::signature::Arrangement::for_theme(id).unwrap();
        let expected = layout.widgets();
        let _ = app.update(Message::Wizard(Edit::Show(Step::Look)));
        click(&mut app, &mut frame, &format!("wizard-look-{id}"));
        click(&mut app, &mut frame, "wizard-layout-keep");
        let draft = &app.wizard.as_ref().unwrap().widgets;
        let previous = draft.active();
        assert!(!draft.signature && draft.grouped);
        click(&mut app, &mut frame, "wizard-layout-keep");
        let draft = &app.wizard.as_ref().unwrap().widgets;
        assert_eq!(draft.active(), expected, "{id}");
        assert_eq!(draft.names(draft.active()).len(), expected.len());
        assert!(
            frame.overflowing_text(app.settings_view()).is_empty(),
            "{id}"
        );
        frame.capture(
            app.settings_view(),
            &cosmic::Theme::dark(),
            &format!("setup-layout-{id}"),
        );
        if id == "halcyon-wing" {
            // A draft saved before the bar option existed only chose widgets.
            let store = crate::desktop::DesktopStore::from_env().unwrap();
            let path = store.state_file("setup-wizard.json").unwrap();
            let mut saved: serde_json::Value =
                serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
            saved.as_object_mut().unwrap().remove("keep_before_cover");
            std::fs::write(&path, serde_json::to_vec(&saved).unwrap()).unwrap();
        }
        drop(app);
        (app, frame) = open(size);
        assert_eq!(
            app.wizard.as_ref().unwrap().offers_cover_bars(),
            id != "halcyon-wing"
        );
        assert_eq!(step(&app), Step::Look);
        assert_eq!(
            app.wizard.as_ref().unwrap().widgets.active(),
            expected,
            "{id}"
        );
        click(&mut app, &mut frame, "wizard-layout-keep");
        assert_eq!(
            app.wizard.as_ref().unwrap().widgets.active(),
            previous,
            "{id}"
        );
        click(&mut app, &mut frame, "wizard-layout-keep");
        let plan = app.wizard.as_ref().unwrap().widget_plan(&app.config);
        assert_eq!(plan.error, None, "{id}");
        assert_eq!(plan.sizes.len(), expected.len(), "{id}");
        assert_eq!(wizard::widgets::raw().unwrap(), before);
        let _ = app.update(Message::Wizard(Edit::Show(Step::Ready)));
        let _ = app.update(Message::Wizard(Edit::ApplyAll));
        assert_eq!(
            step(&app),
            Step::Done,
            "{id} {:?}",
            app.wizard.as_ref().unwrap().error
        );
        let saved = Config::load();
        assert!(saved.widgets_visible && !saved.glance.enabled);
        for widget in Widget::ALL {
            assert_eq!(
                saved.widget_selected(widget),
                expected.contains(&widget),
                "{id} {widget:?}"
            );
        }
        for w in expected {
            assert_eq!(saved.widget_sizes[w.key()], plan.sizes[w.key()]);
            assert_eq!(saved.widget_positions[w.key()], plan.positions[w.key()]);
        }
        assert_eq!(
            saved.clock.alignment,
            match id {
                "sunwake" | "eclipse" => ClockAlignment::Left,
                "inkstone" | "tidal-jade" => ClockAlignment::Center,
                _ => ClockAlignment::Right,
            }
        );
        assert!(!saved.clock.format_24h);
        if !expected.contains(&Widget::Weather) {
            assert_eq!(saved.widget_sizes["weather"], [350., 240.]);
        }
        assert_eq!(saved.project_roots, ["/private/projects"]);
        let _ = app.update(Message::Wizard(Edit::UndoSetup));
        assert_eq!(wizard::widgets::raw().unwrap(), before, "{id}");
    }
}

#[test]
fn theme_gallery_fits_short_native_windows() {
    if child("theme_gallery_fits_short_native_windows") {
        return;
    }
    seed_desktop();
    // COSMIC 1.12 gave a 1280 × 800 desktop this 852 × 480 first window.
    // The title bar leaves 432 logical pixels for the actual setup sheet.
    let (mut app, mut frame) = open(Size::new(852., 432.));
    let theme = window_style::current(&app.config);
    for w in [640., 852.] {
        frame.size = Size::new(w, 432.);
        let _ = app.update(Message::Resized(Size::new(w, 480.)));
        frame.capture(app.settings_view(), &theme, &format!("welcome-{w}"));
        assert!(
            frame.overflowing_text(app.settings_view()).is_empty(),
            "welcome at {w}"
        );
    }
    click(&mut app, &mut frame, "wizard-start");
    click(&mut app, &mut frame, "wizard-look-halcyon-wing");
    for (w, h) in [
        (640., 480.),
        (700., 528.),
        (740., 480.),
        (820., 552.),
        (852., 480.),
        (1280., 685.),
        (1920., 1032.),
    ] {
        frame.size = Size::new(w, h - 48.);
        let _ = app.update(Message::Resized(Size::new(w, h)));
        frame.capture(app.settings_view(), &theme, &format!("gallery-{w}"));
        let body = frame.bounds(app.settings_view(), "wizard-body");
        let overflow = frame.overflowing_text(app.settings_view());
        assert!(overflow.is_empty(), "gallery at {w} × {h}: {overflow:?}");
        let stops = frame.focus_stops(app.settings_view());
        for id in ["wizard-layout-keep", "wizard-next", "wizard-leave-ask"] {
            let b = frame.bounds(app.settings_view(), id);
            assert!(
                stops.iter().any(|stop| b.contains(stop.center())),
                "Tab reaches {id} at {w} × {h}"
            );
            assert!(
                b.y >= body.y + body.height
                    && b.y + b.height <= frame.size.height
                    && b.x >= 0.
                    && b.x + b.width <= w,
                "{id} at {w} × {h}: {b:?} and {body:?}"
            );
        }
        if w >= 740. {
            let last = frame.bounds(app.settings_view(), "wizard-look-violet-hour");
            assert!(
                last.y + last.height <= body.y + body.height,
                "at {w} × {h}: {last:?} in {body:?}"
            );
        }
    }
}

#[test]
fn first_use_surfaces_themes_that_preserve_layout_and_names_the_bar_source() {
    if child("first_use_surfaces_themes_that_preserve_layout_and_names_the_bar_source") {
        return;
    }
    seed_desktop();
    let (mut app, mut native) = open(Size::new(820., 552.));
    click(&mut app, &mut native, "wizard-start");
    let before = wizard::widgets::raw().unwrap();
    let active = app.wizard.as_ref().unwrap().widgets.active();
    for (w, h) in [
        (820., 552.),
        (1920., 1080.),
        (1280., 800.),
        (1366., 768.),
        (1280., 720.),
        (820., 600.),
        (820., 552.),
    ] {
        // The real window's title bar occupies the first 48 logical pixels.
        native.size = Size::new(w, h - 48.);
        let _ = app.update(Message::Resized(Size::new(w, h)));
        let body = native.bounds(app.settings_view(), "wizard-body");
        for &id in &crate::desktop::profiles::STARTER_THEMES {
            let card = native.bounds(app.settings_view(), &format!("wizard-look-{id}"));
            assert!(
                card.height >= 56.
                    && card.y >= body.y
                    && card.y + card.height <= body.y + body.height,
                "{id} at {w} × {h}: {card:?} in {body:?}"
            );
        }
        assert!(native.overflowing_text(app.settings_view()).is_empty());
    }
    click(&mut app, &mut native, "wizard-look-violet-hour");
    native.text_bounds(app.settings_view(), "Violet Hour");
    click(&mut app, &mut native, "wizard-layout-keep");
    assert_eq!(app.wizard.as_ref().unwrap().widgets.active(), active);
    click(&mut app, &mut native, "wizard-next");
    click(&mut app, &mut native, "wizard-customize-bars");
    assert!(app.wizard.as_ref().unwrap().keep_bars);
    native.text_bounds(app.settings_view(), "Match look colors");
    click(&mut app, &mut native, "wizard-bars-custom");
    native.text_bounds(
        app.settings_view(),
        "Violet Hour · Preview with your choices",
    );
    assert!(!app.wizard.as_ref().unwrap().keep_bars);
    let drafts = app.wizard_bar_drafts(app.wizard.as_ref().unwrap());
    assert_eq!(drafts.len(), 2);
    for bar in drafts {
        let Some(crate::desktop::panels::Background::Color(rgb)) =
            bar.background().known().cloned()
        else {
            panic!("the preview did not use Violet Hour");
        };
        assert_eq!(rgb.map(|v| (v * 255.).round() as u8), [0x1B, 0x18, 0x25]);
    }
    assert_eq!(wizard::widgets::raw().unwrap(), before);
    assert_eq!(user(DOCK, "opacity"), None);
    native.capture(app.settings_view(), &cosmic::Theme::dark(), "violet-bars");
    click(&mut app, &mut native, "wizard-bars-keep");
    assert!(app.wizard.as_ref().unwrap().keep_bars);
}

#[test]
fn maximized_setup_centers_the_preview_and_keeps_the_actions_together() {
    if child("maximized_setup_centers_the_preview_and_keeps_the_actions_together") {
        return;
    }
    seed_desktop();
    let full = Size::new(1920., 1032.);
    let (mut app, mut native) = open(full);
    click(&mut app, &mut native, "wizard-start");
    let sheet = native.bounds(app.settings_view(), "wizard-sheet");
    assert!((sheet.center().y - full.height / 2.).abs() < 1.);
    assert!((sheet.center().x - full.width / 2.).abs() < 1.);
    assert!(sheet.height <= 840. && sheet.width >= 1200., "{sheet:?}");
    let first = native.bounds(app.settings_view(), "wizard-look-current");
    let fifth = native.bounds(app.settings_view(), "wizard-look-b-side");
    let theme = native.bounds(app.settings_view(), "wizard-look-blue-orbit");
    assert_eq!(first.y, fifth.y, "large gallery lost a column");
    assert!(fifth.x + fifth.width > sheet.x + sheet.width - 60.);
    assert!(
        theme.y > fifth.y + fifth.height,
        "the second row should clear the first"
    );
    assert!(sheet.contains(theme.center()));
    click(&mut app, &mut native, "wizard-look-evening");
    let next = native.bounds(app.settings_view(), "wizard-next");
    for name in ["looks", "widgets", "bars", "review"] {
        let id = if name == "review" {
            "wizard-apply"
        } else {
            "wizard-next"
        };
        let action = native.bounds(app.settings_view(), id);
        assert!(
            (action.center().y - next.center().y).abs() < 2.,
            "{name}: {action:?}"
        );
        assert!(sheet.contains(action.center()));
        if name == "bars" {
            let picture = native.bounds(app.settings_view(), "wizard-bars-preview");
            assert!(picture.height >= 390., "{picture:?}");
        }
        native.capture(
            app.settings_view(),
            &cosmic::Theme::dark(),
            &format!("wide-{name}"),
        );
        if name == "review" {
            let text = native.text_bounds(app.settings_view(), "Share usage data");
            assert!(text.y + text.height < action.y);
            native.capture(
                app.settings_view(),
                &cosmic::Theme::light(),
                "wide-review-light",
            );
        } else {
            let forward = if name == "widgets" {
                "wizard-customize-bars"
            } else {
                id
            };
            click(&mut app, &mut native, forward);
        }
    }
    for size in [Size::new(820., 552.), Size::new(980., 1400.), full] {
        native.size = size;
        let _ = app.update(Message::Resized(size));
        let apply = native.bounds(app.settings_view(), "wizard-apply");
        let frame = native.bounds(app.settings_view(), "wizard-sheet");
        assert!((frame.center().y - size.height / 2.).abs() < 1.);
        assert!(frame.contains(apply.center()) && apply.y + apply.height < size.height);
        assert_eq!(step(&app), wizard::Step::Ready);
    }
    assert!(Config::load().appearance.family.is_none());
}

#[test]
fn first_run_review_fits_the_disclosure_below_the_title_bar() {
    if child("first_run_review_fits_the_disclosure_below_the_title_bar") {
        return;
    }
    seed_desktop();
    let (mut app, mut native) = open(Size::new(1280., 800.));
    click(&mut app, &mut native, "wizard-start");
    click(&mut app, &mut native, "wizard-look-calm");
    for _ in 0..2 {
        click(&mut app, &mut native, "wizard-next");
    }
    assert_eq!(step(&app), wizard::Step::Ready);
    // Exercise both sides of the column, heading and sheet-padding changes.
    // COSMIC reports the whole window including its 48 px title bar.
    for (width, height) in [
        (640., 480.),
        (765., 532.),
        (766., 532.),
        (768., 480.),
        (800., 600.),
        (820., 552.),
        (820., 599.),
        (820., 600.),
        (820., 611.),
        (820., 612.),
        (820., 679.),
        (820., 680.),
        (852., 532.),
        (1024., 720.),
        (1280., 720.),
        (1280., 800.),
        (1366., 768.),
        (1920., 1080.),
    ] {
        let _ = app.update(Message::Resized(Size::new(width, height)));
        let mut native = Native::new(Size::new(width, height - 48.));
        let body = native.bounds(app.settings_view(), "wizard-body");
        let preview = native.bounds(app.settings_view(), "inspect-desktop");
        assert!(preview.y >= 0. && preview.y + preview.height <= body.y);
        let info = native.bounds(app.settings_view(), "usage-details");
        for text in ["Share usage data", view::USAGE_SHARED] {
            let bounds = native.text_bounds(app.settings_view(), text);
            assert!(
                bounds.y >= body.y && bounds.y + bounds.height <= body.y + body.height,
                "{width}×{height}: {bounds:?} outside {body:?}"
            );
            let _ = app.update(Message::ToggleHelp("usage-details"));
            assert_eq!(info, native.bounds(app.settings_view(), "usage-details"));
        }
    }
}

#[test]
fn first_launch_shows_the_plain_wing_wallpaper() {
    if child("first_launch_shows_the_plain_wing_wallpaper") {
        return;
    }
    // Match the embedded wallpaper's display size so the clear side of the
    // welcome card can be compared directly, outside the text and its veil.
    let (mut app, mut native) = open(Size::new(948., 573.));
    let _ = app.update(Message::Resized(Size::new(948., 621.)));
    let art = native.bounds(app.settings_view(), "wizard-welcome-art");
    let wallpaper = image::load_from_memory(include_bytes!(
        "../../assets/previews/halcyon-wing-welcome.jpg"
    ))
    .unwrap()
    .thumbnail(art.width.round() as u32, art.height.round() as u32)
    .into_rgba8();
    let pixels = native.render(app.settings_view(), &cosmic::Theme::dark());
    let mut changed = 0;
    let mut samples = 0;
    for y in (24..wallpaper.height() - 24).step_by(8) {
        for x in (wallpaper.width() * 2 / 3..wallpaper.width() - 24).step_by(8) {
            let row = art.y.round() as usize + y as usize;
            let col = art.x.round() as usize + x as usize;
            let offset = (row * native.size.width as usize + col) * 4;
            let expected = wallpaper.get_pixel(x, y);
            if (0..3).any(|i| pixels[offset + i].abs_diff(expected[i]) > 8) {
                changed += 1;
            }
            samples += 1;
        }
    }
    assert!(
        changed * 100 < samples,
        "expected bare wallpaper, {changed} of {samples} samples differ"
    );
}

#[test]
fn first_run_uses_the_full_gallery_and_keeps_both_switches_above_apply() {
    if child("first_run_uses_the_full_gallery_and_keeps_both_switches_above_apply") {
        return;
    }
    seed_desktop();
    for (width, height) in [(820., 552.), (1024., 674.), (1280., 752.)] {
        let (mut app, mut native) = open(Size::new(width, height));
        let art = native.bounds(app.settings_view(), "wizard-welcome-art");
        for id in ["wizard-start", "wizard-leave"] {
            let b = native.bounds(app.settings_view(), id);
            assert!(
                art.contains(b.center()) && b.y + b.height < height,
                "{id}: {b:?}"
            );
        }
        native.capture(
            app.settings_view(),
            &cosmic::Theme::light(),
            &format!("welcome-light-{width}"),
        );
        click(&mut app, &mut native, "wizard-start");
        let first = native.bounds(app.settings_view(), "wizard-look-current");
        let last = native.bounds(app.settings_view(), "wizard-look-b-side");
        assert_eq!(first.y, last.y, "gallery lost a column at {width}");
        assert!(
            last.x + last.width > width - 147.,
            "gallery left a blank gutter at {width}"
        );
        click(&mut app, &mut native, "wizard-look-calm");
        native.text_bounds(app.settings_view(), "Selected · Slow morning");
        for _ in 0..2 {
            click(&mut app, &mut native, "wizard-next");
        }
        assert_eq!(step(&app), wizard::Step::Ready);
        let apply = native.bounds(app.settings_view(), "wizard-apply");
        for id in ["wizard-startup", "share-usage-data"] {
            let b = native.bounds(app.settings_view(), id);
            assert!(
                b.y > 0. && b.y + b.height < apply.y,
                "{id}: {b:?} / {apply:?}"
            );
        }
        let choice = native.text_bounds(app.settings_view(), "Help improve Halcyon");
        let disclosure = native.text_bounds(app.settings_view(), "Share usage data");
        assert!(
            choice.y > 0. && choice.y + choice.height <= disclosure.y + 1.,
            "the reporting choice must stay with its disclosure at {width}: {choice:?} / {disclosure:?}"
        );
        assert!(
            disclosure.y + disclosure.height < apply.y - 12.,
            "truncated disclosure at {width}: {disclosure:?} / {apply:?}"
        );
        native.capture(
            app.settings_view(),
            &cosmic::Theme::dark(),
            &format!("setup-review-{width}"),
        );
        native.capture(
            app.settings_view(),
            &cosmic::Theme::light(),
            &format!("setup-review-light-{width}"),
        );
        assert!(
            native
                .text_all(app.settings_view(), view::USAGE_SHARED)
                .is_empty()
        );
        let enabled = app.usage_enabled;
        let info = native.bounds(app.settings_view(), "usage-details");
        click(&mut app, &mut native, "usage-details");
        assert_eq!(info, native.bounds(app.settings_view(), "usage-details"));
        native.text_bounds(app.settings_view(), view::USAGE_CHOICE);
        let details = native.text_bounds(app.settings_view(), view::USAGE_SHARED);
        assert!(details.y + details.height < apply.y, "{width}: {details:?}");
        click(&mut app, &mut native, "usage-details");
        assert!(
            native
                .text_all(app.settings_view(), view::USAGE_SHARED)
                .is_empty()
        );
        assert_eq!(app.usage_enabled, enabled);
        click(&mut app, &mut native, "usage-details");
        click(&mut app, &mut native, "wizard-review-widgets");
        assert_eq!(step(&app), wizard::Step::Widgets);
        click(&mut app, &mut native, "wizard-next");
        assert_eq!(step(&app), wizard::Step::Ready);
        assert!(
            native
                .text_all(app.settings_view(), view::USAGE_SHARED)
                .is_empty()
        );
        assert!(Config::load().appearance.family.is_none());
        let _ = app.update(Message::Wizard(wizard::Message::Cancel));
    }
}

#[test]
fn expanded_preview_tracks_setup_and_compares_without_committing() {
    if child("expanded_preview_tracks_setup_and_compares_without_committing") {
        return;
    }
    seed_desktop();
    let (mut app, mut frame) = open(Size::new(820., 552.));
    for id in ["wizard-start", "wizard-look-racing-orange"] {
        click(&mut app, &mut frame, id);
    }
    let theme = cosmic::Theme::dark();
    let baseline = wizard::widgets::raw().unwrap();
    for screen in [
        wizard::Step::Look,
        wizard::Step::Widgets,
        wizard::Step::Bars,
        wizard::Step::Ready,
    ] {
        assert_eq!(step(&app), screen);
        let before = app.wizard.as_ref().unwrap().summary_lines(&app.config);
        let revision = crate::desktop::store::revision();
        click(&mut app, &mut frame, "inspect-desktop");
        assert!(app.inspection_active());
        assert!(
            frame
                .try_bounds(app.settings_view(), "wizard-apply")
                .is_none()
        );
        assert!(
            frame
                .try_bounds(app.settings_view(), "wizard-next")
                .is_none()
        );
        let area = frame.bounds(app.settings_view(), "inspect-picture");
        assert!(area.width >= 760. && area.height >= 420., "{area:?}");
        assert!(frame.overflowing_text(app.settings_view()).is_empty());
        if screen == wizard::Step::Ready {
            let proposed = frame.render(app.settings_view(), &theme);
            click(&mut app, &mut frame, "inspect-current");
            let current = frame.render(app.settings_view(), &theme);
            click(&mut app, &mut frame, "inspect-compare");
            let split = frame.render(app.settings_view(), &theme);
            // Compare the same interior pixels across all three views. A
            // nested stack must never paint past its half of the divider.
            let center = area.center();
            for sign in [-1., 1.] {
                let mut different = 0;
                let mut incorrect = 0;
                for dx in 24..180 {
                    for dy in -85..85 {
                        let x = (center.x + sign * dx as f32) as usize;
                        let y = (center.y + dy as f32) as usize;
                        let i = (y * frame.size.width as usize + x) * 4;
                        let a = &current[i..i + 4];
                        let b = &proposed[i..i + 4];
                        different += usize::from(a != b);
                        incorrect += usize::from(&split[i..i + 4] != if sign < 0. { a } else { b });
                    }
                }
                assert!(different > 1000, "the theme changes this side");
                // A clock or a font rasterization can vary slightly between frames.
                assert!(
                    incorrect < 400,
                    "side {sign} has {incorrect} mismatched pixels"
                );
            }
            for (position, event) in [
                (center, mouse::Event::ButtonPressed(mouse::Button::Left)),
                (center, mouse::Event::CursorMoved { position: center }),
                (center, mouse::Event::ButtonReleased(mouse::Button::Left)),
            ] {
                let (messages, status) =
                    frame.event(app.settings_view(), Event::Mouse(event), position);
                assert!(messages.is_empty(), "dragging changes only the clip");
                assert_eq!(status, cosmic::iced::event::Status::Captured);
            }
            click(&mut app, &mut frame, "inspect-preview");
            click(&mut app, &mut frame, "inspect-back");
        } else {
            super::tests::send_settings(&mut app, Message::Escape);
        }
        assert!(!app.inspection_active());
        assert_eq!(step(&app), screen);
        assert_eq!(
            app.wizard.as_ref().unwrap().summary_lines(&app.config),
            before
        );
        assert_eq!(crate::desktop::store::revision(), revision);
        assert_eq!(wizard::widgets::raw().unwrap(), baseline);
        match screen {
            wizard::Step::Ready => {}
            wizard::Step::Widgets => click(&mut app, &mut frame, "wizard-customize-bars"),
            _ => click(&mut app, &mut frame, "wizard-next"),
        }
    }
    frame.bounds(app.settings_view(), "wizard-apply");
}

#[test]
fn expanded_preview_drops_results_from_a_previous_theme() {
    if child("expanded_preview_drops_results_from_a_previous_theme") {
        return;
    }
    use cosmic::widget::image::Handle;
    use view::inspect::Action;
    seed_desktop();
    let (mut app, mut frame) = open(Size::new(820., 552.));
    click(&mut app, &mut frame, "wizard-start");
    click(&mut app, &mut frame, "wizard-look-halcyon-wing");
    let old_job = app.update(Message::Inspect(Action::Open));
    assert!(app.inspection_active());
    super::tests::send_settings(&mut app, Message::Escape);
    click(&mut app, &mut frame, "wizard-look-racing-orange");
    let picture = |app: &Settings| app.wizard_wallpaper(app.wizard.as_ref().unwrap()).unwrap();
    let thumbnail = picture(&app);
    click(&mut app, &mut frame, "inspect-desktop");
    let detailed = picture(&app);
    let Handle::Rgba { width, height, .. } = &detailed else {
        panic!("the installed picture was never decoded");
    };
    assert!(*width > 640 && *height > 360);
    assert_ne!(detailed.id(), thumbnail.id());
    // Complete the first task after the second one. Its cancellation must
    // neither reset the new image nor change the current theme.
    super::tests::settle_settings(&mut app, old_job);
    assert_eq!(picture(&app).id(), detailed.id());
    assert_eq!(app.wizard.as_ref().unwrap().look, Some("racing-orange"));
    super::tests::send_settings(&mut app, Message::Escape);
    assert_eq!(picture(&app).id(), thumbnail.id());
}

#[test]
fn ending_retries_only_widget_service_and_keeps_the_original_undo() {
    use wizard::service::{Change, Failure, Goal, Request};
    if child("ending_retries_only_widget_service_and_keeps_the_original_undo") {
        return;
    }
    seed_desktop();
    let store = crate::desktop::DesktopStore::from_env().unwrap();
    let (mut app, mut native) = open(Size::new(820., 600.));
    app.service_known = true;
    app.service = ServiceState {
        running: false,
        startup: true,
        standalone: false,
    };
    click(&mut app, &mut native, "wizard-start");
    click(&mut app, &mut native, "wizard-look-focus");
    for _ in 0..2 {
        click(&mut app, &mut native, "wizard-next");
    }
    click(&mut app, &mut native, "wizard-apply");
    assert_eq!(step(&app), wizard::Step::Done);
    let before = wizard::Service {
        running: false,
        startup: true,
    };
    let applied = app.wizard.as_ref().unwrap().applied.clone().unwrap();
    assert_eq!(applied.service_before, Some(before));
    let snapshot = || {
        (
            std::fs::read(std::env::var_os("DESKTOP_CARDS_CONFIG").unwrap()).unwrap(),
            std::fs::read(store.state_file("setup-wizard.json").unwrap()).unwrap(),
            store.latest_change().unwrap().map(|change| change.id),
        )
    };
    let after = snapshot();
    let pending = |app: &Settings| match app.wizard.as_ref().unwrap().service_change {
        Change::Pending(request) => request,
        _ => panic!("service request missing"),
    };
    let fail = |app: &mut Settings, request: Request| {
        let _ = app.update(Message::SetupServiceDone(
            request,
            Err(Failure {
                shown: "The widget service needs attention.",
                details: "Test bus unavailable".into(),
            }),
        ));
    };
    // Capture the real retry button message, without polling any systemctl task.
    let retry = |app: &mut Settings, native: &mut Native, request: Request| {
        let bounds = native.bounds(app.settings_view(), "wizard-retry-service");
        assert!(bounds.y >= 0. && bounds.y + bounds.height <= native.size.height);
        let point = bounds.center();
        let mut messages = vec![];
        for event in [
            mouse::Event::CursorMoved { position: point },
            mouse::Event::ButtonPressed(mouse::Button::Left),
            mouse::Event::ButtonReleased(mouse::Button::Left),
        ] {
            messages.extend(
                native
                    .event(app.settings_view(), Event::Mouse(event), point)
                    .0,
            );
        }
        assert!(
            messages
                .iter()
                .any(|m| matches!(m, Message::RetrySetupService(id) if *id == request.id))
        );
        DRAW_REAL_SERVICE.with(|flag| {
            flag.set(true);
            let _ = app.update(Message::RetrySetupService(request.id + 99));
            assert!(
                app.wizard
                    .as_ref()
                    .unwrap()
                    .service_change
                    .failure()
                    .is_some()
            );
            let _ = app.update(Message::RetrySetupService(request.id));
            let next = pending(app);
            let _ = app.update(Message::RetrySetupService(request.id));
            assert_eq!(pending(app), next);
            flag.set(false);
        });
        let next = pending(app);
        assert_ne!(next.id, request.id);
        assert_eq!(next.goal, request.goal);
        assert!(app.error_details.is_none());
        fail(app, request);
        assert_eq!(
            pending(app),
            next,
            "late failure cannot replace a pending retry"
        );
        next
    };
    app.wizard.as_mut().unwrap().bars.islands = true;
    native.text_bounds(app.settings_view(), "Your layout is saved");
    app.wizard.as_mut().unwrap().bars.islands = false;
    let _ = app
        .wizard
        .as_mut()
        .unwrap()
        .service_change
        .begin(Goal::Start(false));
    let initial = pending(&app);
    native.text_bounds(app.settings_view(), "Starting your widgets…");
    let _ = app.update(Message::Wizard(wizard::Message::UndoSetup));
    assert_eq!(pending(&app), initial);
    fail(&mut app, initial);
    native.text_bounds(app.settings_view(), "Your layout is saved");
    native.text_bounds(app.settings_view(), "Sample content");
    assert!(
        native
            .text_all(app.settings_view(), "Your desktop is ready")
            .is_empty()
    );
    let target = native.bounds(app.settings_view(), "wizard-retry-service");
    {
        use cosmic::iced::advanced::widget::operation::focusable;
        use cosmic::iced::futures::{FutureExt, StreamExt};
        use cosmic::iced::runtime::{Action, task};

        let restore_focus = |frame: &mut Native| {
            let mut stream = task::into_stream(wizard::service::focus_retry()).unwrap();
            while let Some(Some(Action::Widget(operation))) = stream.next().now_or_never() {
                frame.operate(app.settings_view(), operation);
            }
        };
        native.operate(app.settings_view(), Box::new(focusable::unfocus()));
        restore_focus(&mut native);
        assert_eq!(native.focused(app.settings_view()), Some(target));
        let other = native.bounds(app.settings_view(), "wizard-undo");
        native.operate(
            app.settings_view(),
            Box::new(focusable::focus("wizard-undo".into())),
        );
        restore_focus(&mut native);
        assert_eq!(native.focused(app.settings_view()), Some(other));
    }
    click(&mut app, &mut native, "wizard-error-details");
    assert_eq!(app.error_details.as_deref(), Some("Test bus unavailable"));
    assert_eq!(target, native.bounds(app.settings_view(), "wizard-retry-service"));
    let second = retry(&mut app, &mut native, initial);
    let _ = app.update(Message::SetupServiceDone(second, Ok(())));
    assert!(app.service.running && !app.service.startup);
    assert!(
        native
            .try_bounds(app.settings_view(), "wizard-retry-service")
            .is_none()
    );
    native.text_bounds(app.settings_view(), "Your desktop is ready");
    assert_eq!(
        app.wizard.as_ref().unwrap().applied.as_ref(),
        Some(&applied)
    );
    assert_eq!(after, snapshot());
    click(&mut app, &mut native, "wizard-undo");
    assert!(app.wizard.as_ref().unwrap().undone);
    let after_undo = snapshot();
    let _ = app
        .wizard
        .as_mut()
        .unwrap()
        .service_change
        .begin(Goal::Restore(before));
    let restore = pending(&app);
    fail(&mut app, restore);
    native.text_bounds(app.settings_view(), "Your previous layout is back");
    assert!(
        native
            .text_all(app.settings_view(), "Your desktop is back as it was")
            .is_empty()
    );
    let again = retry(&mut app, &mut native, restore);
    let _ = app.update(Message::SetupServiceDone(again, Ok(())));
    assert!(!app.service.running && app.service.startup);
    native.text_bounds(app.settings_view(), "Your desktop is back as it was");
    assert_eq!(after_undo, snapshot());
}

#[test]
fn keep_desktop_opens_widgets_without_applying_any_setup_choices() {
    if child("keep_desktop_opens_widgets_without_applying_any_setup_choices") {
        return;
    }
    seed_desktop();
    Config::save_changes(serde_json::json!({
        "enabled_widgets":["clock"], "widget_positions":{"clock":[0.25,0.75]},
        "widgets_visible":false, "future_option": 42,
    }))
    .unwrap();
    let before = Config::load();
    let (mut app, mut native) = open(Size::new(644., 484.));
    // Opening Widgets observes the service. Compare it with a real initial
    // observation instead of the uninitialized state from the welcome sheet.
    super::tests::settle_settings(&mut app, service_task());
    let service = app.service.clone();
    check_setup_actions(
        &app,
        &mut native,
        &["Only add widgets", "Choose a look", "Set up later"],
    );
    click(&mut app, &mut native, "wizard-keep-desktop");
    assert!(app.wizard.is_none() && app.config.onboarded && !app.needs_setup());
    assert_eq!(app.page, Page::Overview);
    native.bounds(app.settings_view(), "widget-library");
    let after = Config::load();
    assert_eq!(before.enabled_widgets, after.enabled_widgets);
    assert_eq!(before.widget_positions, after.widget_positions);
    assert_eq!(before.appearance, after.appearance);
    assert_eq!(before.widgets_visible, after.widgets_visible);
    assert_eq!(app.service.startup, service.startup);
    assert_eq!(app.service.running, service.running);
    assert!(user(DOCK, "plugins_center").is_none());
    assert!(user(PANEL, "plugins_wings").is_none());
    assert!(user("com.system76.CosmicBackground", "all").is_none());
}

#[test]
fn every_step_keeps_back_in_one_place_and_forgets_the_question_it_asked() {
    if child("every_step_keeps_back_in_one_place_and_forgets_the_question_it_asked") {
        return;
    }
    use wizard::Step;
    seed_desktop();
    let (mut app, mut native) = open(Size::new(1020., 760.));
    click(&mut app, &mut native, "wizard-start");
    let back = native.bounds(app.settings_view(), "wizard-back");
    let ways = [
        ("wizard-next", Step::Widgets),
        ("wizard-customize-bars", Step::Bars),
        ("wizard-next", Step::Ready),
    ];
    for (forward, page) in ways {
        // Asked here, and answered by simply going on.
        click(&mut app, &mut native, "wizard-leave-ask");
        native.bounds(app.settings_view(), "wizard-keep");
        click(&mut app, &mut native, forward);
        assert_eq!(step(&app), page);
        assert!(
            native
                .try_bounds(app.settings_view(), "wizard-keep")
                .is_none(),
            "{page:?} still asks how to leave the step before it"
        );
        let here = native.bounds(app.settings_view(), "wizard-back");
        assert!(
            (here.x - back.x).abs() < 1. && (here.y - back.y).abs() < 1.,
            "Back moved on {page:?}: {here:?} vs {back:?}"
        );
    }
    for page in [Step::Bars, Step::Widgets, Step::Look, Step::Welcome] {
        click(&mut app, &mut native, "wizard-leave-ask");
        click(&mut app, &mut native, "wizard-back");
        assert_eq!(step(&app), page);
        assert!(
            native
                .try_bounds(app.settings_view(), "wizard-keep")
                .is_none(),
            "{page:?} still asks how to leave the step after it"
        );
    }
}

/// Most people decide what is on this page without moving it.
#[test]
fn the_widgets_and_bars_steps_need_no_scrolling_on_a_small_laptop() {
    if child("the_widgets_and_bars_steps_need_no_scrolling_on_a_small_laptop") {
        return;
    }
    use wizard::Step;
    seed_desktop();
    // COSMIC tiles the first window of a 1280 × 800 desktop to 852 × 532,
    // and its title bar takes 48 of that.
    let (mut app, _) = open(Size::new(852., 532.));
    let mut native = Native::new(Size::new(852., 484.));
    click(&mut app, &mut native, "wizard-start");
    click(&mut app, &mut native, "wizard-look-halcyon-wing");
    for (forward, page) in [
        ("wizard-next", Step::Widgets),
        ("wizard-customize-bars", Step::Bars),
    ] {
        click(&mut app, &mut native, forward);
        assert_eq!(step(&app), page);
        let body = native.bounds(app.settings_view(), "wizard-body");
        let (_, content) = native
            .scrollables(app.settings_view())
            .into_iter()
            .find(|(bounds, _)| (bounds.y - body.y).abs() < 1. && bounds.width >= body.width - 1.)
            .expect("the step has a body");
        assert!(
            content.height <= body.height + 1.,
            "{page:?} needs {} of {}",
            content.height,
            body.height
        );
    }
    // The rest is one row away, not gone.
    click(&mut app, &mut native, "wizard-back");
    click(&mut app, &mut native, "wizard-widget-habits");
    assert!(
        app.wizard
            .as_ref()
            .unwrap()
            .widgets
            .selected(Widget::Habits)
    );
}

/// The clock draws layers of its own. They have to end where the scrolled
/// page ends, not where the clock does.
#[test]
fn a_scrolled_preview_never_paints_over_the_heading() {
    if child("a_scrolled_preview_never_paints_over_the_heading") {
        return;
    }
    seed_desktop();
    Config::save_changes(json!({
        "enabled_widgets":["clock"], "glance":{"enabled":false},
        "widget_positions":{"clock":[0.05,0.1]}
    }))
    .unwrap();
    let size = Size::new(820., 552.);
    let (mut app, mut native) = open(size);
    let _ = app.update(Message::Wizard(wizard::Message::Show(
        wizard::Step::Widgets,
    )));
    more_widgets(&mut app, &mut native);
    native.scroll(app.settings_view(), "wizard-body", 0.);
    let body = native.bounds(app.settings_view(), "wizard-body");
    let theme = cosmic::Theme::dark();
    let heading = (body.y.floor() as usize) * size.width as usize * 4;
    let still = native.render(app.settings_view(), &theme);
    for y in (20..=220).step_by(20) {
        native.scroll(app.settings_view(), "wizard-body", y as f32);
        let moved = native.render(app.settings_view(), &theme);
        let painted = still[..heading]
            .chunks(4)
            .zip(moved[..heading].chunks(4))
            .filter(|(a, b)| a != b)
            .count();
        assert_eq!(painted, 0, "scrolled by {y}, the preview left its page");
    }
}
