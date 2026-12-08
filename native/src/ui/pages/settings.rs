use crate::{
    core::config::{AppConfig, Corners},
    jobs::{Command, Kind},
    state::AppState,
    ui::{
        components::{card, field},
        theme::Palette,
    },
};
use eframe::egui;

#[derive(Default)]
pub struct SettingsView {
    pub draft: AppConfig,
    revision: u64,
}

impl SettingsView {
    pub fn sync(&mut self, state: &AppState, light: &mut bool) {
        if self.revision != state.config_revision
            && let Some(config) = &state.config
        {
            self.draft = config.clone();
            self.revision = state.config_revision;
            *light = config.theme.as_deref() == Some("light");
        }
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        state: &AppState,
        light: &mut bool,
        p: Palette,
        commands: &mut Vec<Command>,
    ) {
        card(ui, p, |ui| {
            ui.heading("Settings");
            ui.label(
                "Appearance previews immediately. Save settings to keep changes after restart.",
            );
            if state.busy(Kind::Config) {
                ui.label("Loading or saving configuration...");
            }
            if ui
                .add_enabled(
                    !state.busy(Kind::Config),
                    egui::Button::new("Reload settings"),
                )
                .clicked()
            {
                commands.push(Command::LoadConfig);
            }
        });
        card(ui, p, |ui| {
            ui.strong("Appearance");
            if ui.checkbox(light, "Light theme").changed() {
                self.draft.theme = Some(if *light { "light" } else { "dark" }.into());
            }
            ui.checkbox(
                &mut self.draft.appearance.oled,
                "OLED true black (dark theme only)",
            );
            ui.horizontal_wrapped(|ui| {
                for (label, corner) in [
                    ("Expressive corners", Corners::Expressive),
                    ("Medium corners", Corners::Medium),
                    ("Compact corners", Corners::Compact),
                ] {
                    ui.selectable_value(&mut self.draft.appearance.corners, corner, label);
                }
            });
            field(
                ui,
                "Accent color (#RRGGBB)",
                &mut self.draft.appearance.seed,
            );
            ui.horizontal_wrapped(|ui| {
                for (label, seed) in [
                    ("Peach Amber", "#ffb784"),
                    ("Rose Coral", "#f43f5e"),
                    ("Emerald", "#34d399"),
                    ("Cyan", "#38bdf8"),
                    ("Violet", "#c084fc"),
                ] {
                    if ui.button(label).clicked() {
                        self.draft.appearance.seed = seed.into();
                    }
                }
            });
            egui::ComboBox::from_label("Terminal font size")
                .selected_text(self.draft.appearance.terminal_font_size.to_string())
                .show_ui(ui, |ui| {
                    for size in [12, 14, 16] {
                        ui.selectable_value(
                            &mut self.draft.appearance.terminal_font_size,
                            size,
                            size.to_string(),
                        );
                    }
                });
            egui::ComboBox::from_label("Performance refresh interval")
                .selected_text(format!(
                    "{} seconds",
                    self.draft.appearance.performance_interval_secs
                ))
                .show_ui(ui, |ui| {
                    for seconds in [1, 2, 5] {
                        ui.selectable_value(
                            &mut self.draft.appearance.performance_interval_secs,
                            seconds,
                            format!("{seconds} seconds"),
                        );
                    }
                });
        });
        card(ui, p, |ui| {
            ui.strong("Storage and device transport");
            ui.checkbox(
                &mut self.draft.audit_enabled,
                "Record operation history (opt-in)",
            );
            ui.label("Save to apply. Audit stores operation type, device serial, timestamp and outcome, not shell commands, output, or file contents. Clear history explicitly from Audit.");
            ui.label("Uses the existing platform data directory: oxide/config.json. Existing ADB/Fastboot path values and setup status are preserved when saving.");
            ui.label("ADB connects to the local server at 127.0.0.1:5037. Saved binary paths do not currently select a different transport. Browser localStorage preferences are not imported automatically.");
            ui.label("Dangerous actions always require confirmation. Automatic wireless connection, sound effects, cursor shapes, and automatic permission grants are not implemented in the native app.");
            if ui
                .add_enabled(
                    state.config.is_some() && !state.busy(Kind::Config),
                    egui::Button::new("Save settings"),
                )
                .clicked()
            {
                commands.push(Command::SaveConfig(self.draft.clone()));
            }
            if state.config.is_none() {
                ui.label("Load configuration successfully before saving. A malformed file is never silently replaced.");
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::{Harness, kittest::Queryable};

    #[test]
    fn settings_preview_and_save_keep_existing_transport_values() {
        let mut state = AppState::default();
        state.config = Some(AppConfig {
            adb_path: Some("/custom/adb".into()),
            setup_completed: true,
            ..Default::default()
        });
        state.config_revision = 1;
        let mut view = SettingsView::default();
        let mut light = false;
        view.sync(&state, &mut light);
        let mut harness =
            Harness::builder()
                .with_size(egui::vec2(1000.0, 1300.0))
                .build_ui_state(
                    |ui,
                     (view, state, light, commands): &mut (
                        SettingsView,
                        AppState,
                        bool,
                        Vec<Command>,
                    )| {
                        view.show(ui, state, light, Palette::new(*light), commands);
                    },
                    (view, state, light, Vec::new()),
                );
        harness.get_by_label("Light theme").click();
        harness.run();
        assert!(harness.state().2);
        harness.get_by_label("Compact corners").click();
        harness.run();
        harness.get_by_label("Cyan").click();
        harness.run();
        harness.get_by_label("Save settings").click();
        harness.run();
        assert!(
            matches!(harness.state().3.last(), Some(Command::SaveConfig(config)) if config.adb_path.as_deref() == Some("/custom/adb") && config.appearance.corners == Corners::Compact && config.setup_completed)
        );
        harness.get_by_label("Reload settings").click();
        harness.run();
        assert!(matches!(
            harness.state().3.last(),
            Some(Command::LoadConfig)
        ));
        harness.check_accessibility();
    }
}
