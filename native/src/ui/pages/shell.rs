use crate::{
    jobs::{Command, Kind},
    state::AppState,
    ui::{
        components::{card, field},
        theme::Palette,
    },
};
use eframe::egui;

#[derive(Default)]
pub struct ShellView {
    input: String,
    export_path: String,
    history_index: Option<usize>,
}

impl ShellView {
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        state: &mut AppState,
        p: Palette,
        commands: &mut Vec<Command>,
    ) {
        card(ui, p, |ui| {
            ui.heading("ADB Shell Studio");
            ui.label("Commands execute on the selected device. Use finite commands; destructive commands are not sandboxed.");
            let response = field(ui, "Shell command", &mut self.input);
            if response.has_focus() {
                let previous = ui.input(|i| i.key_pressed(egui::Key::ArrowUp));
                let next = ui.input(|i| i.key_pressed(egui::Key::ArrowDown));
                if previous && !state.shell_history.is_empty() {
                    let index = self
                        .history_index
                        .unwrap_or(state.shell_history.len())
                        .saturating_sub(1);
                    self.input.clone_from(&state.shell_history[index].0);
                    self.history_index = Some(index);
                } else if next && let Some(index) = self.history_index {
                    self.history_index =
                        (index + 1 < state.shell_history.len()).then_some(index + 1);
                    self.input = self
                        .history_index
                        .map(|i| state.shell_history[i].0.clone())
                        .unwrap_or_default();
                }
            }
            let ready = state.selected.is_some()
                && !state.busy(Kind::Shell)
                && !self.input.trim().is_empty();
            let enter = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(ready, egui::Button::new("Run command"))
                    .clicked()
                    || (ready && enter)
                {
                    commands.push(Command::Shell(std::mem::take(&mut self.input)));
                    self.history_index = None;
                    response.request_focus();
                }
                if ui.button("Clear output").clicked() {
                    state.shell_history.clear();
                }
                if ui
                    .add_enabled(
                        !state.shell_history.is_empty(),
                        egui::Button::new("Copy output"),
                    )
                    .clicked()
                {
                    ui.ctx().copy_text(transcript(state));
                }
            });
            if state.selected.is_none() {
                ui.label("Select an authorized device to run commands.");
            }
            if state.busy(Kind::Shell) {
                ui.label("Waiting for the device command to finish...");
            }
        });
        card(ui, p, |ui| {
            ui.strong("Command output");
            if state.shell_history.is_empty() {
                ui.label("No commands have completed for this device.");
            }
            egui::ScrollArea::vertical()
                .id_salt("shell-output")
                .max_height(380.0)
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    for (command, output) in &state.shell_history {
                        ui.colored_label(p.primary, format!("$ {command}"));
                        ui.add(
                            egui::Label::new(egui::RichText::new(output).monospace())
                                .wrap()
                                .selectable(true),
                        );
                        ui.separator();
                    }
                });
        });
        card(ui, p, |ui| {
            field(ui, "Export to new local file", &mut self.export_path);
            if ui
                .add_enabled(
                    !self.export_path.trim().is_empty()
                        && !state.shell_history.is_empty()
                        && !state.busy(Kind::Export),
                    egui::Button::new("Export shell log"),
                )
                .clicked()
            {
                commands.push(Command::ExportText {
                    path: self.export_path.trim().into(),
                    contents: transcript(state),
                });
            }
        });
    }
}

fn transcript(state: &AppState) -> String {
    state
        .shell_history
        .iter()
        .map(|(command, output)| format!("$ {command}\n{output}\n"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::types::*;
    use egui_kittest::{Harness, kittest::Queryable};

    #[test]
    fn shell_submit_emits_a_command_without_running_it_in_render() {
        let mut state = AppState::default();
        state.devices.push(DeviceSummary {
            serial: "fixture".into(),
            mode: DeviceMode::Adb,
            state: DeviceState::Device,
            model: None,
            sdk: None,
            battery: None,
        });
        state.select(Some("fixture".into()));
        let mut harness = Harness::builder()
            .with_size(egui::vec2(900.0, 800.0))
            .build_ui_state(
                |ui, (view, state, commands): &mut (ShellView, AppState, Vec<Command>)| {
                    view.show(ui, state, Palette::new(false), commands);
                },
                (
                    ShellView {
                        input: "getprop ro.product.model".into(),
                        ..Default::default()
                    },
                    state,
                    Vec::new(),
                ),
            );
        harness.get_by_label("Run command").click();
        harness.run();
        assert!(
            matches!(harness.state().2.last(), Some(Command::Shell(command)) if command == "getprop ro.product.model")
        );
        assert!(harness.state().0.input.is_empty());
        harness.check_accessibility();
    }

    #[test]
    fn transcript_preserves_command_and_output() {
        let mut state = AppState::default();
        state
            .shell_history
            .push_back(("id".into(), "uid=2000(shell)".into()));
        assert_eq!(transcript(&state), "$ id\nuid=2000(shell)\n");
    }
}
