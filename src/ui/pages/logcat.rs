use crate::{
    jobs::{Command, Kind},
    state::AppState,
    ui::{
        components::{card, field},
        theme::Palette,
    },
};
use eframe::egui;

pub struct LogcatView {
    pub paused: bool,
    search: String,
    priority: String,
    auto_scroll: bool,
    export_path: String,
}

impl Default for LogcatView {
    fn default() -> Self {
        Self {
            paused: false,
            search: String::new(),
            priority: "ALL".into(),
            auto_scroll: true,
            export_path: String::new(),
        }
    }
}

impl LogcatView {
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        state: &mut AppState,
        p: Palette,
        commands: &mut Vec<Command>,
    ) {
        card(ui, p, |ui| {
            ui.heading("Logcat Viewer");
            ui.label("Latest 500 device log entries, polled every two seconds while this page is visible. Each snapshot replaces the previous tail; it is not a lossless recording.");
            field(ui, "Search log message, tag, or PID", &mut self.search);
            ui.horizontal_wrapped(|ui| {
                for priority in ["ALL", "V", "D", "I", "W", "E", "F"] {
                    ui.selectable_value(&mut self.priority, priority.into(), priority);
                }
            });
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button(if self.paused {
                        "Resume log polling"
                    } else {
                        "Pause log polling"
                    })
                    .clicked()
                {
                    self.paused = !self.paused;
                    if self.paused {
                        state.invalidate(Kind::Logs);
                    }
                }
                if ui
                    .add_enabled(
                        state.selected.is_some() && !state.busy(Kind::Logs),
                        egui::Button::new("Refresh logs"),
                    )
                    .clicked()
                {
                    commands.push(Command::Logs);
                }
                if ui.button("Clear displayed logs").clicked() {
                    self.paused = true;
                    state.invalidate(Kind::Logs);
                    state.logs.clear();
                }
                ui.checkbox(&mut self.auto_scroll, "Auto-scroll logs");
            });
            if state.selected.is_none() {
                ui.label("Select an authorized device to read logcat.");
            }
            if state.busy(Kind::Logs) {
                ui.label("Reading device logcat...");
            }
            if self.paused {
                ui.label("Log polling is paused. Clear affects this view only, not the device log buffers.");
            }
        });
        let query = self.search.to_lowercase();
        let logs: Vec<_> = state
            .logs
            .iter()
            .filter(|entry| {
                (self.priority == "ALL" || entry.priority == self.priority)
                    && format!("{} {} {}", entry.pid, entry.tag, entry.message)
                        .to_lowercase()
                        .contains(&query)
            })
            .collect();
        card(ui, p, |ui| {
            if logs.is_empty() {
                ui.label("No logs match this view. Refresh logcat or change the filters.");
            }
            egui::ScrollArea::vertical()
                .id_salt("logcat-entries")
                .max_height(420.0)
                .stick_to_bottom(self.auto_scroll)
                .show(ui, |ui| {
                    for entry in &logs {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(format!(
                                    "{} {}:{} {} {}: {}",
                                    entry.timestamp,
                                    entry.pid,
                                    entry.tid,
                                    entry.priority,
                                    entry.tag,
                                    entry.message
                                ))
                                .monospace(),
                            )
                            .wrap()
                            .selectable(true),
                        );
                    }
                });
            ui.label(format!("{} matching entries", logs.len()));
        });
        card(ui, p, |ui| {
            field(ui, "Export logs to new local file", &mut self.export_path);
            let text = || {
                logs.iter()
                    .map(|entry| {
                        format!(
                            "{} {} {} {} {}: {}\n",
                            entry.timestamp,
                            entry.pid,
                            entry.tid,
                            entry.priority,
                            entry.tag,
                            entry.message
                        )
                    })
                    .collect::<String>()
            };
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(!logs.is_empty(), egui::Button::new("Copy filtered logs"))
                    .clicked()
                {
                    ui.ctx().copy_text(text());
                }
                if ui
                    .add_enabled(
                        !logs.is_empty()
                            && !self.export_path.trim().is_empty()
                            && !state.busy(Kind::Export),
                        egui::Button::new("Export filtered logs"),
                    )
                    .clicked()
                {
                    commands.push(Command::ExportText {
                        path: self.export_path.clone(),
                        contents: text(),
                    });
                }
            });
        });
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/ui/pages/logcat.rs"]
mod tests;
