/// Every section is in view at once, and each row opens its own page.
#[test]
fn settings_shows_every_section_without_scrolling() {
    if desktop_test_child(
        "settings_shows_every_section_without_scrolling",
        DesktopEnv {
            app_config: true,
            fixture: true,
            icons: Icons::Shown,
            ..Default::default()
        },
    ) {
        return;
    }
    let mut app = looks_page();
    let pages = [
        Page::DesktopWindows,
        Page::DesktopShortcuts,
        Page::DesktopMotion,
        Page::Changes,
    ];
    let row = |key: &str| format!("app-settings-{key}");
    // The note an update leaves takes no room from the sections either.
    let updated = LOOKS_SIZES.map(|size| (size, None));
    let current = LOOKS_SIZES.map(|size| (size, Some(env!("CARGO_PKG_VERSION"))));
    for (size, seen) in updated.into_iter().chain(current) {
        app.notes_recorded = seen.map(Into::into);
        send_settings(&mut app, Message::Resized(size));
        send_settings(&mut app, Message::OpenRoot(Page::General));
        // The page asked this computer; the picture shows Halcyon running.
        let running = ServiceState::observed(true, true);
        send_settings(&mut app, Message::Service(Ok(running)));
        let mut native = crate::native_test::Native::new(Size::new(size.width, size.height - 48.));
        DRAW_REAL_SERVICE.with(|real| real.set(true));
        for (style, theme) in both_styles() {
            native.capture(
                app.settings_view(),
                &theme,
                &format!(
                    "settings-page-{style}-{}{}",
                    size_name(size),
                    if seen.is_none() { "-updated" } else { "" }
                ),
            );
        }
        let _ = native.render(app.settings_view(), &cosmic::Theme::dark());
        let view = || app.settings_view();
        native.text_bounds(view(), "Running");
        assert_eq!(
            native.try_bounds(view(), "updated-whats-new").is_some(),
            seen.is_none()
        );
        let room = native.bounds(view(), "settings-viewport");
        // Nothing to say at the foot of the page, so no line is drawn there.
        assert_eq!(room.y + room.height, size.height - 48., "{size:?}");
        let ids = AppSettingsPage::ALL
            .map(|section| row(section.key()))
            .into_iter()
            .chain(pages.map(|page| row(page.key())))
            .chain([row("setup")])
            .chain(["service-startup".into(), "service-running".into()]);
        for id in ids {
            let at = native.bounds(view(), &id);
            assert!(
                at.y >= room.y && at.y + at.height <= room.y + room.height,
                "{id} {size:?}: {at:?} in {room:?}"
            );
        }
        assert!(native.duplicate_ids(view()).is_empty());
        let cut = native.overflowing_text(view());
        assert!(cut.is_empty(), "{size:?}: {cut:?}");
        DRAW_REAL_SERVICE.with(|real| real.set(false));

        for section in AppSettingsPage::ALL {
            native_click(&mut app, &mut native, &row(section.key()));
            assert_eq!(app.app_settings_page, section);
            assert!(
                !native
                    .text_all(app.settings_view(), section.title())
                    .is_empty()
            );
            native_click(&mut app, &mut native, "settings-back");
            assert_eq!(app.app_settings_page, AppSettingsPage::Home);
        }
        for page in pages {
            native_click(&mut app, &mut native, &row(page.key()));
            assert_eq!(app.page, page);
            assert!(app.nav_model.active_data::<Page>() == Some(&Page::General));
            native_click(&mut app, &mut native, "settings-back");
            assert_eq!(app.page, Page::General);
        }
        // Changes also has the desktop from before Halcyon.
        native_click(&mut app, &mut native, &row(Page::Changes.key()));
        native.text_bounds(app.settings_view(), "Desktop from before Halcyon");
    }
}

/// Every page has its title in the row of Back, clear of its actions and of
/// Undo, down to the smallest window.
#[test]
fn every_page_has_its_title_beside_back() {
    if desktop_test_child(
        "every_page_has_its_title_beside_back",
        DesktopEnv {
            app_config: true,
            fixture: true,
            icons: Icons::Shown,
            ..Default::default()
        },
    ) {
        return;
    }
    let mut app = looks_page();
    let mut problems = Vec::new();
    for size in [Size::new(MIN_WIDTH, 480.), LOOKS_SIZES[0], LOOKS_SIZES[1]] {
        send_settings(&mut app, Message::Resized(size));
        let mut native = crate::native_test::Native::new(Size::new(size.width, size.height - 48.));
        for page in Page::ALL {
            send_settings(&mut app, Message::Page(page));
            if app.canvas_visible() {
                continue;
            }
            let title = match app.page {
                Page::Home => "Pick a look",
                Page::PendingChanges => "Unfinished changes",
                Page::DesktopProfiles => "All looks",
                Page::Builder => "Widget builder",
                page => page.title(),
            };
            native.capture(
                app.settings_view(),
                &both_styles()[0].1,
                &format!("title-{}-{}", page.key(), size.width),
            );
            let room = native.bounds(app.settings_view(), "settings-viewport");
            let titles = native.text_all(app.settings_view(), title);
            let beside = titles
                .iter()
                .filter(|at| {
                    at.x >= room.x
                        && at.y >= 0.
                        && at.height < 40.
                        && at.y + at.height <= room.y + 1.
                })
                .count();
            if beside != 1 {
                problems.push(format!("{page:?} {}: {title} at {titles:?}", size.width));
            }
            let cut = native.overflowing_text(app.settings_view());
            if !cut.is_empty() {
                problems.push(format!("{page:?} {}: cut {cut:?}", size.width));
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
