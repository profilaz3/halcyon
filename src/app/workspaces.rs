//! Select the workspace presentation without writing preferences or
//! generating history entries. Editing keeps its original assignment.
use super::*;
use crate::config::workspaces::Scope;

impl Cards {
    pub(super) fn wanted_workspace(&self, config: &Config) -> Option<Scope> {
        if !config.workspace_identities.enabled {
            return None;
        }
        if self.layout_editor.active {
            return self.layout_editor.workspace;
        }
        let number = self.workspace_frame.current(config, &self.displays)?;
        config.workspace_identities.scope(number)
    }

    pub(super) fn reconcile_workspace(&mut self) -> Task<Message> {
        if self.layout_editor.active || self.paused_layout.is_some() {
            return Task::none();
        }
        let scope = self.wanted_workspace(&self.config);
        if scope == self.config.workspace_scope() {
            return Task::none();
        }
        let close = self.close_widget_menu();
        let highlight = self.clear_pin_highlight();
        let apply = self.apply_config(self.config.clone().for_workspace(scope));
        Task::batch([close, highlight, apply])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        config::workspaces::{Edit, Role},
        displays::test_support::isolated,
        workspace_feed::Frame,
    };
    use cosmic::{Application, iced::keyboard};

    fn snapshot() -> serde_json::Value {
        serde_json::from_slice(&std::fs::read(Config::path().unwrap()).unwrap()).unwrap()
    }

    fn configured() -> Config {
        let cfg = Config::save_changes(serde_json::json!({
            "enabled_widgets":["weather","calendar"],"glance":{"enabled":false},
            "music":{"enabled":false},"settings_animations":false,"future_marker":73,
            "widget_positions":{"calendar":[0.93,0.1],"weather":[0.06,0.4]},
            "widget_sizes":{"calendar":[320.,280.],"weather":[340.,210.]},
            "placement":{"snap":false}
        }))
        .unwrap();
        cfg.save_workspace_edit(Edit::Enabled(true), &Default::default())
            .unwrap()
    }

    fn switch(cards: &mut Cards, number: u8) {
        let _ = cards.update(Message::WorkspaceFrame(Frame::single(
            "test-output",
            number,
        )));
    }

    #[test]
    fn workspace_switch_reconnect_and_disable_leave_the_default_desktop_intact() {
        if isolated(
            "app::workspaces::tests::workspace_switch_reconnect_and_disable_leave_the_default_desktop_intact",
        ) {
            return;
        }
        let cfg = configured();
        let original = snapshot();
        let (mut cards, _) = Cards::init(Core::default(), cfg.clone());
        let _wire = cards.test_output_ready();
        cards.screen_size = [1280., 720.];
        let _ = cards.sync_widget_surfaces();
        for (number, role) in [
            (1, Role::Work),
            (2, Role::Personal),
            (3, Role::Gaming),
            (1, Role::Work),
        ] {
            switch(&mut cards, number);
            assert_eq!(cards.config.workspace_scope().unwrap().role, role);
            assert_eq!(
                cards.config.workspace_family(),
                cfg.workspace_identities.entries[&role].family
            );
            assert_eq!(
                cards.card_surface_needed(Widget::Weather),
                role != Role::Gaming
            );
            assert_eq!(
                cards.card_surface_needed(Widget::Calendar),
                role != Role::Gaming
            );
            assert_eq!(snapshot(), original);
        }
        let _ = cards.update(Message::WorkspaceFrame(Frame::default()));
        assert!(cards.config.workspace_scope().is_none());
        assert_eq!(cards.config.widget_positions, cfg.widget_positions);
        switch(&mut cards, 3);
        assert!(!cards.config.widget_visible(Widget::Weather));
        let disabled = cfg
            .save_workspace_edit(Edit::Enabled(false), &Default::default())
            .unwrap();
        let _ = cards.apply_config(disabled);
        assert!(cards.config.workspace_scope().is_none());
        assert!(cards.config.widget_visible(Widget::Weather));
        assert_eq!(snapshot()["widget_positions"], original["widget_positions"]);
        assert_eq!(snapshot()["future_marker"], 73);
    }

    #[test]
    fn queued_arrange_and_visibility_changes_cannot_cross_assignments() {
        if isolated(
            "app::workspaces::tests::queued_arrange_and_visibility_changes_cannot_cross_assignments",
        ) {
            return;
        }
        let cfg = configured();
        let (mut cards, _) = Cards::init(Core::default(), cfg.clone());
        let _wire = cards.test_output_ready();
        cards.screen_size = [1280., 720.];
        switch(&mut cards, 1);
        let scope = cards.config.workspace_scope().unwrap();
        let request = serde_json::json!({"action":"arrange-workspace", "workspace":scope});
        let mut work = cards.config.clone();
        work.save_widget(Widget::Weather, false).unwrap();
        assert!(!work.widget_visible(Widget::Weather));
        assert!(work.widget_enabled(Widget::Weather));
        assert!(work.save_widget(Widget::Clipboard, true).is_err());
        let _ = cards.apply_config(work.clone());
        switch(&mut cards, 2);
        assert!(cards.config.widget_visible(Widget::Weather));
        let _ = cards.update(Cards::command(&request).unwrap());
        assert!(!cards.layout_editor.active);
        switch(&mut cards, 1);
        let _ = cards.update(Cards::command(&request).unwrap());
        assert!(cards.layout_editor.active);
        let _ = cards.update(Message::LayoutFinish(true));
        let _ = Config::load()
            .save_workspace_edit(Edit::Assign(Role::Work, 2), &Default::default())
            .unwrap();
        let saved = snapshot();
        assert!(work.save_widget(Widget::Weather, true).is_err());
        assert!(scope.reset_layout().is_err());
        assert_eq!(snapshot(), saved);
    }

    #[test]
    fn workspace_arrange_and_stacks_stay_with_the_workspace_that_opened_the_editor() {
        if isolated(
            "app::workspaces::tests::workspace_arrange_and_stacks_stay_with_the_workspace_that_opened_the_editor",
        ) {
            return;
        }
        let cfg = configured();
        let original = snapshot();
        let (mut cards, _) = Cards::init(Core::default(), cfg.clone());
        let _wire = cards.test_output_ready();
        cards.screen_size = [1280., 720.];
        switch(&mut cards, 1);
        let _ = cards.update(Message::Arrange);
        let _ = cards.update(Message::LayoutSelect(Widget::Weather));
        switch(&mut cards, 2);
        assert_eq!(cards.config.workspace_scope().unwrap().role, Role::Work);
        let _ = cards.update(Message::LayoutKey(
            keyboard::Key::Named(keyboard::key::Named::ArrowRight),
            false,
        ));
        let work = cards.config.widget_positions.clone();
        assert_ne!(work, cfg.widget_positions);
        let _ = cards.update(Message::LayoutFinish(true));
        assert_eq!(cards.config.workspace_scope().unwrap().role, Role::Personal);
        assert_eq!(cards.config.widget_positions, cfg.widget_positions);
        assert_eq!(snapshot()["widget_positions"], original["widget_positions"]);
        switch(&mut cards, 1);
        assert_eq!(cards.config.widget_positions, work);
        let mut groups = Vec::new();
        crate::config::stacks::join(
            &mut groups,
            Widget::Calendar,
            Widget::Weather,
            [0.5, 0.5],
            [340., 300.],
        );
        let saved = cards.config.save_stacks(&groups).unwrap();
        let _ = cards.apply_config(saved);
        assert_eq!(cards.config.widget_stacks, groups);
        switch(&mut cards, 2);
        assert!(cards.config.widget_stacks.is_empty());
        assert!(Config::load().widget_stacks.is_empty());
        assert_eq!(snapshot()["future_marker"], 73);
    }
}
