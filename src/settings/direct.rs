//! Completion boundaries for ordinary controls. Builders stage only the
//! current gesture or form; every completed action finishes in its inspector.
use super::*;

/// Old routes and a color picker opened before navigation obey the same
/// preview contract as the Colors screen's own controls.
pub(super) fn theme_preview(message: &Message) -> Option<profiles::Message> {
    use profiles::{Message as Preview, colors::Edit};
    use wallpaper::Message as Paper;
    Some(match message {
        Message::SystemAppearance(system_appearance::Message::Mode(mode)) => {
            Preview::Color(Edit::Mode(*mode))
        }
        Message::Theme(key) => Preview::Color(Edit::Palette(key.clone())),
        Message::Wallpaper(Paper::Palette(key)) => Preview::Color(Edit::Palette(key.clone())),
        Message::Wallpaper(Paper::Accent(rgb)) => Preview::ThemeAccent(*rgb),
        Message::Wallpaper(Paper::AccentText(text)) => Preview::ThemeCustom(Some(text.clone())),
        Message::Wallpaper(Paper::AutomaticColors(on)) => Preview::ThemeColors(*on),
        Message::Wallpaper(Paper::SyncColors(on)) => Preview::ThemeScope(*on),
        Message::Wallpaper(Paper::ThemeColor | Paper::ClearAccent) => Preview::ThemeColors(false),
        Message::Wallpaper(Paper::LinkOutline(on)) => Preview::Color(Edit::Outline(*on)),
        Message::Wallpaper(Paper::SuggestAccent) => Preview::Color(Edit::Recommended),
        Message::Wallpaper(Paper::AccentSubmit | Paper::ApplyColors) => Preview::Color(Edit::Noop),
        _ => return None,
    })
}

/// Completed controls apply at once. Item edits (Add, Remove, the arrows,
/// Move to and drops) are held instead and apply together after a pause, or
/// when the row or page is left (`desktop::ITEMS_HOLD`).
pub(super) fn completion(message: &Message) -> Option<Message> {
    use desktop::Message as Dock;
    use system_appearance::Message as Appearance;
    use wallpaper::Message as Wallpaper;
    use windows::Message as Windows;
    match message {
        Message::DesktopEditor(edit)
            if matches!(
                edit.plain(),
                Dock::RadiusChoice(_)
                    | Dock::FollowTheme(_)
                    | Dock::Anchor(_)
                    | Dock::Size(_)
                    | Dock::AutoHide(_)
                    | Dock::Floating(_)
                    | Dock::Penumbra(_)
                    | Dock::Extend(_)
                    | Dock::Output(_)
                    | Dock::Background(_)
                    | Dock::KeepStyle(_)
                    | Dock::UseStarter
                    | Dock::PanelStyle(_)
                    | Dock::Islands(
                        desktop::islands::Edit::Enabled(_)
                            | desktop::islands::Edit::Placement(_)
                            | desktop::islands::Edit::CenterGroup
                            | desktop::islands::Edit::Done
                            | desktop::islands::Edit::End(_)
                            | desktop::islands::Edit::Move(_)
                            | desktop::islands::Edit::GapFinished
                            | desktop::islands::Edit::ResetOrder
                    )
            ) =>
        {
            Some(Message::DesktopEditor(match edit.bar() {
                Some(kind) => Dock::Apply.on(kind),
                None => Dock::Apply,
            }))
        }
        Message::SystemAppearance(edit)
            if matches!(
                edit,
                Appearance::Mode(_)
                    | Appearance::Color(..)
                    | Appearance::HexSubmit(_)
                    | Appearance::Roundness(_)
                    | Appearance::Density(_)
                    | Appearance::Frosted(..)
                    | Appearance::Window(..)
                    | Appearance::FontFamily(..)
                    | Appearance::FontWeight(..)
                    | Appearance::FontStyle(..)
                    | Appearance::IconTheme(_)
            ) =>
        {
            Some(Message::SystemAppearance(Appearance::Apply))
        }
        Message::Windows(edit)
            if matches!(
                edit,
                Windows::Autotile(_) | Windows::Scope(_) | Windows::Flag(..) | Windows::EdgeSnap(_)
            ) =>
        {
            Some(Message::Windows(Windows::Apply))
        }
        Message::Workspaces(edit)
            if matches!(
                edit,
                workspaces::Message::Mode(_)
                    | workspaces::Message::Layout(_)
                    | workspaces::Message::Typing(_)
                    | workspaces::Message::Wraparound(_)
            ) =>
        {
            Some(Message::Workspaces(workspaces::Message::Apply))
        }
        Message::DesktopIcons(desktop_icons::Message::Show(..)) => {
            Some(Message::DesktopIcons(desktop_icons::Message::Apply))
        }
        Message::WindowRules(edit)
            if matches!(
                edit,
                window_rules::Message::Save
                    | window_rules::Message::Toggle(..)
                    | window_rules::Message::Remove(..)
            ) =>
        {
            Some(Message::WindowRules(window_rules::Message::Apply))
        }
        Message::Shortcuts(edit)
            if matches!(
                edit,
                shortcuts::Message::Save
                    | shortcuts::Message::Answer(_)
                    | shortcuts::Message::Running(..)
                    | shortcuts::Message::Default(..)
                    | shortcuts::Message::Remove(_)
                    | shortcuts::Message::RemoveCopy(_)
                    | shortcuts::Message::Restore(_)
            ) =>
        {
            Some(Message::Shortcuts(shortcuts::Message::Apply))
        }
        Message::Wallpaper(edit)
            if matches!(
                edit,
                Wallpaper::ThemeColor
                    | Wallpaper::Accent(_)
                    | Wallpaper::AccentSubmit
                    | Wallpaper::Palette(_)
                    | Wallpaper::SyncColors(_)
                    | Wallpaper::AutomaticColors(_)
                    | Wallpaper::LinkOutline(_)
                    | Wallpaper::SuggestAccent
                    | Wallpaper::KeepColors
            ) =>
        {
            Some(Message::Wallpaper(Wallpaper::ApplyColors))
        }
        Message::Theme(_) => Some(Message::Wallpaper(Wallpaper::ApplyColors)),
        Message::Placement(edit)
            if matches!(
                edit,
                placement::Message::Release
                    | placement::Message::Stack(_)
                    | placement::Message::Nudge(..)
                    | placement::Message::Resize(..)
                    | placement::Message::Automatic
                    | placement::Message::Center(_)
                    | placement::Message::Snap(_)
                    | placement::Message::Reset
            ) =>
        {
            Some(Message::Placement(placement::Message::Save))
        }
        _ => None,
    }
}
pub(super) fn label(message: &Message) -> String {
    match message {
        Message::ActivityProfile(_) => "Activity Island sources",
        Message::Identity(_) => "Widgets for each workspace",
        Message::HomeEdit(super::home_edit::Input::Release(_)) => "Move widget",
        Message::Rain(_) => "Wallpaper effect",
        Message::EdgeMenu(_) => "Edge menu",
        Message::Moment(_) => "Time of day",
        Message::WidgetDisplay(_) | Message::WidgetMonitor(..) | Message::WidgetMonitorHide(..) => {
            "Widget display"
        }
        Message::DesktopEditor(edit) => match edit.plain() {
            desktop::Message::Opacity(_) => "Dock opacity",
            desktop::Message::Penumbra(_)
            | desktop::Message::PenumbraHeight(_)
            | desktop::Message::PenumbraMaximizedOpacity(_) => "Blend into wallpaper",
            desktop::Message::Anchor(_) => "Dock position",
            // The control's own name; a change of one key says more (see
            // `actions::action_label`).
            desktop::Message::Floating(_) => "Floating",
            desktop::Message::Size(_) | desktop::Message::Resize(_) => "Size",
            // A switch of its own where both bars show side by side.
            desktop::Message::PanelStyle(_) if edit.bar().is_some() => "Islands",
            desktop::Message::PanelStyle(_) | desktop::Message::Extend(_) => "Shape",
            desktop::Message::AutoHide(_) => "Visibility",
            desktop::Message::Timing(..) => "Hide timing",
            desktop::Message::Margin(_) => "Edge gap",
            desktop::Message::Radius(_) | desktop::Message::RadiusChoice(_) => "Corners",
            desktop::Message::Spacing(_) => "Between items",
            desktop::Message::Padding(_) => "Inner padding",
            desktop::Message::FollowTheme(crate::desktop::panels::Dimension::Corners) => {
                "Use theme corners"
            }
            desktop::Message::FollowTheme(crate::desktop::panels::Dimension::Padding) => {
                "Use theme padding"
            }
            desktop::Message::Background(_) => "Background",
            desktop::Message::KeepStyle(_) => "Keep style when maximized",
            desktop::Message::Output(_) => "Show on display",
            _ => "Dock and panel",
        },
        Message::SystemAppearance(edit) => match edit {
            system_appearance::Message::Mode(_) => "Mode",
            system_appearance::Message::FontFamily(..)
            | system_appearance::Message::FontWeight(..)
            | system_appearance::Message::FontStyle(..) => "Font",
            system_appearance::Message::IconTheme(_) => "Icon theme",
            system_appearance::Message::OutlineWidth(_) => "Outline width",
            system_appearance::Message::Roundness(_) => "Window corners",
            system_appearance::Message::Blur(_) => "Blur strength",
            system_appearance::Message::Glass(_) => "Glass opacity",
            _ => "Appearance",
        },
        Message::MaterialChoose(_) | Message::MaterialSave => "Background",
        Message::MaterialMotion(_) => "Liquid widget motion",
        Message::LivingTheme(effect, _) => effect.label(),
        // Only when turning it off also brings back the clock and weather;
        // turning it off alone is named by its one field.
        Message::Widget(Widget::Glance, false) => "Daily overview off, clock and weather shown",
        Message::Widget(_, _) => "Widget visibility",
        Message::Placement(_) | Message::ClockStage(_) => "Widget arrangement",
        Message::ChooseCity(_) => "Weather city",
        Message::AppearanceValue(_, _) | Message::SaveAppearance => "Widget style",
        Message::ClockScale(_)
        | Message::ClockScaleCommit
        | Message::ClockScaleReset
        | Message::ClockAlignment(_)
        | Message::ClockFormat(_)
        | Message::ClockDate(_)
        | Message::ClockClickThrough(_)
        | Message::ClockVertical(_)
        | Message::ClockDepth(_)
        | Message::ClockLighting(_)
        | Message::ClockFollowStyle(_) => "Clock",
        edit if moments::clock_style_edit(edit).is_some() => "Clock",
        Message::GlanceOpacity(_)
        | Message::GlanceStyle(_)
        | Message::GlanceDensity(_)
        | Message::GlanceFollowStyle(_) => "Daily overview",
        Message::Desktop(_) => "Show widgets",
        _ => "Settings",
    }
    .into()
}

impl Settings {
    pub(super) fn completed_control(&mut self, message: Option<Message>) -> Task<Message> {
        let Some(message) = message else {
            return Task::none();
        };
        let saved = self.handle(message);
        Task::batch([saved, self.start_chosen_islands()])
    }

    /// Choosing the Islands shape is asking for the panel that draws it
    /// (ADR 0060).
    pub(super) fn start_chosen_islands(&mut self) -> Task<Message> {
        match self.desktop.take_chosen_islands() {
            Some(Ok(())) if !preview() => return updates::islands::want(self, true),
            // The bars' own pages show the layout's notice themselves.
            Some(Err(error))
                if !matches!(
                    self.page,
                    Page::Bars | Page::DesktopDock | Page::DesktopPanel | Page::ActivityIsland
                ) =>
            {
                self.failed(error)
            }
            _ => {}
        }
        Task::none()
    }
}

/// Explicit equal-valued choices still customize that property. The mask is
/// committed with the value; a no-op choice records only its intent metadata.
pub(super) fn property(app: &Settings, message: &Message) -> u64 {
    match message {
        Message::DesktopEditor(edit)
            if matches!(
                edit.plain(),
                desktop::Message::Apply
                    | desktop::Message::RadiusChoice(_)
                    | desktop::Message::FollowTheme(_)
            ) =>
        {
            app.native_property
        }
        Message::DesktopEditor(edit)
            if matches!(edit.plain(), desktop::Message::Background(_)) =>
        {
            native_bar_property(edit.bar().unwrap_or(app.desktop.selected), "background")
        }
        Message::SystemAppearance(system_appearance::Message::Color(role, Some(_))) => {
            crate::desktop::actions::override_for_native(
                &role.config_key(app.system_appearance.variant),
            )
        }
        Message::SystemAppearance(system_appearance::Message::HexSubmit(role))
            if app
                .system_appearance
                .hex_text(*role)
                .and_then(|text| crate::desktop::appearance::parse_hex(text, role.alpha()))
                .is_some() =>
        {
            crate::desktop::actions::override_for_native(
                &role.config_key(app.system_appearance.variant),
            )
        }
        Message::SaveAppearance | Message::FlushEdits | Message::Page(_) => app
            .appearance_pending
            .iter()
            .map(|control| match control {
                AppearanceControl::Opacity => widget_property("opacity"),
                // Built-in styles never replace a user's tint setting.
                AppearanceControl::Tint => 0,
                AppearanceControl::Corners => widget_property("corner_radius"),
                AppearanceControl::Border => widget_property("border_opacity"),
            })
            .fold(0, |a, b| a | b),
        Message::WidgetSurface(Some(_)) => widget_property("surface"),
        Message::ContrastAssist(_) => widget_property("contrast_assist"),
        Message::AppearancePreset(..) => ["opacity", "corner_radius", "border_opacity"]
            .into_iter()
            .map(widget_property)
            .fold(0, |a, b| a | b),
        _ => 0,
    }
}
fn widget_property(name: &str) -> u64 {
    crate::desktop::actions::override_for_widget(&format!("/appearance/{name}"))
}
fn native_bar_property(kind: crate::desktop::panels::PanelKind, name: &str) -> u64 {
    let key =
        crate::desktop::ConfigKey::new(kind.namespace(), crate::desktop::panels::VERSION, name)
            .expect("known panel property");
    crate::desktop::actions::override_for_native(&key)
}
/// Shared by synchronous and worker admission; completion still owns the commit.
pub(super) fn bar_property(
    selected: crate::desktop::panels::PanelKind,
    edit: &desktop::Message,
) -> u64 {
    let kind = edit.bar().unwrap_or(selected);
    let name = match edit.plain() {
        desktop::Message::Opacity(_) => "opacity",
        desktop::Message::Radius(_) | desktop::Message::RadiusChoice(_) => "border_radius",
        desktop::Message::Padding(_) => "padding",
        desktop::Message::FollowTheme(metric) => metric.name(),
        desktop::Message::Spacing(_) => "spacing",
        _ => return 0,
    };
    native_bar_property(kind, name)
}
