use crate::{
    jobs::{Command, Kind},
    state::AppState,
    ui::{
        components::{Confirmation, card, field},
        theme::Palette,
    },
};
use eframe::egui;

#[derive(Default)]
pub struct ProcessView {
    search: String,
    category: usize,
    active: Option<u32>,
}

impl ProcessView {
    pub fn reset_device(&mut self) {
        self.active = None;
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        state: &AppState,
        p: Palette,
        commands: &mut Vec<Command>,
        pending: &mut Option<Confirmation>,
    ) {
        card(ui, p, |ui| {
            ui.heading("Process Manager");
            field(ui, "Search process name, PID, or user", &mut self.search);
            ui.horizontal_wrapped(|ui| {
                for (index, label) in ["All Processes", "User Apps", "System Daemons"]
                    .iter()
                    .enumerate()
                {
                    ui.selectable_value(&mut self.category, index, *label);
                }
                if ui
                    .add_enabled(
                        state.selected.is_some() && !state.busy(Kind::Processes),
                        egui::Button::new("Refresh processes"),
                    )
                    .clicked()
                {
                    commands.push(Command::Processes);
                }
            });
            if state.selected.is_none() {
                ui.label("Select an authorized device to inspect processes.");
            }
            if state.busy(Kind::Processes) {
                ui.label("Reading the device process table...");
            }
        });
        let query = self.search.to_lowercase();
        let processes: Vec<_> = state
            .processes
            .iter()
            .filter(|process| {
                let user_app =
                    process.user.starts_with("u0_a") || process.user.starts_with("u10_a");
                (self.category == 0
                    || (self.category == 1 && user_app)
                    || (self.category == 2 && !user_app))
                    && format!("{} {} {}", process.pid, process.name, process.user)
                        .to_lowercase()
                        .contains(&query)
            })
            .collect();
        card(ui, p, |ui| {
            if processes.is_empty() {
                ui.label("No processes match this view. Refresh the list or change the filter.");
            }
            ui.label("PID / Process / Owner / Memory");
            egui::ScrollArea::vertical()
                .id_salt("process-table")
                .max_height(400.0)
                .show_rows(ui, 44.0, processes.len(), |ui, rows| {
                    for index in rows {
                        let process = processes[index];
                        let label = format!(
                            "{}  {}  {}  {}",
                            process.pid, process.name, process.user, process.mem
                        );
                        if ui
                            .add(
                                egui::Button::selectable(self.active == Some(process.pid), label)
                                    .wrap(),
                            )
                            .clicked()
                        {
                            self.active = Some(process.pid);
                        }
                    }
                });
            ui.label(format!(
                "Showing {} of {} processes",
                processes.len(),
                state.processes.len()
            ));
        });
        if let Some(process) = state
            .processes
            .iter()
            .find(|process| self.active == Some(process.pid))
        {
            card(ui, p, |ui| {
                ui.strong(&process.name);
                ui.label(format!(
                    "PID: {}; owner: {}; memory: {}",
                    process.pid, process.user, process.mem
                ));
                ui.label("CPU is not displayed: the fallback ps format does not always provide it. Thread count and running state are unavailable from the reused backend.");
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Copy process details").clicked() { ui.ctx().copy_text(format!("Name: {}\nPID: {}\nUser: {}\nMemory: {}", process.name, process.pid, process.user, process.mem)); }
                    if ui.add_enabled(process.pid > 1 && !state.busy(Kind::ProcessWork), egui::Button::new("Terminate process")).clicked() {
                        *pending = Some(Confirmation { description: format!("Send SIGTERM to {} (PID {})? Android may deny this or restart the process; unsaved data may be lost.", process.name, process.pid), serial: state.selected.clone().unwrap_or_default(), command: Command::TerminateProcess { pid: process.pid, name: process.name.clone() } });
                    }
                });
            });
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/ui/pages/process.rs"]
mod tests;
