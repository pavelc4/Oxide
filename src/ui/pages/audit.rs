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
pub struct AuditView {
    search: String,
    outcome: usize,
    clear_pending: bool,
    export_path: String,
}

impl AuditView {
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        state: &AppState,
        p: Palette,
        commands: &mut Vec<Command>,
    ) {
        card(ui, p, |ui| {
            ui.heading("Operation Audit");
            ui.label(if state.config.as_ref().is_some_and(|config| config.audit_enabled) { "Recording operation outcomes. Last 1000 entries are retained." } else { "Recording is disabled. Enable operation history in Settings and save to opt in. Existing history remains until explicitly cleared." });
            field(
                ui,
                "Search audit operation, device, or details",
                &mut self.search,
            );
            ui.horizontal_wrapped(|ui| {
                for (index, label) in ["All outcomes", "Succeeded", "Failed"].iter().enumerate() {
                    ui.selectable_value(&mut self.outcome, index, *label);
                }
                if ui
                    .add_enabled(
                        !state.busy(Kind::Audit),
                        egui::Button::new("Refresh audit history"),
                    )
                    .clicked()
                {
                    commands.push(Command::Audit);
                }
                if ui
                    .add_enabled(
                        !state.busy(Kind::Audit),
                        egui::Button::new("Clear audit history"),
                    )
                    .clicked()
                {
                    self.clear_pending = true;
                }
            });
            if state.busy(Kind::Audit) {
                ui.label("Reading or clearing the local audit file...");
            }
        });
        let query = self.search.to_lowercase();
        let entries: Vec<_> = state
            .audit
            .iter()
            .rev()
            .filter(|entry| {
                (self.outcome == 0 || entry.details == ["", "Succeeded", "Failed"][self.outcome])
                    && format!(
                        "{} {} {}",
                        entry.operation,
                        entry.serial.as_deref().unwrap_or_default(),
                        entry.details
                    )
                    .to_lowercase()
                    .contains(&query)
            })
            .collect();
        card(ui, p, |ui| {
            if entries.is_empty() {
                ui.label(
                    "No matching audit entries. Refresh history or enable recording in Settings.",
                );
            }
            egui::ScrollArea::vertical()
                .id_salt("audit-entries")
                .max_height(420.0)
                .show(ui, |ui| {
                    for (index, entry) in entries.iter().enumerate() {
                        ui.push_id(index, |ui| {
                            ui.collapsing(
                                format!(
                                    "{}: {} ({})",
                                    entry.timestamp, entry.operation, entry.details
                                ),
                                |ui| {
                                    ui.label(format!(
                                        "Device: {}",
                                        entry
                                            .serial
                                            .as_deref()
                                            .unwrap_or("Local or wireless operation")
                                    ));
                                    ui.label(&entry.details);
                                },
                            );
                        });
                    }
                });
            ui.label("New native timestamps are Unix seconds; existing legacy timestamp strings are preserved.");
            field(
                ui,
                "Export audit to new local JSONL file",
                &mut self.export_path,
            );
            if ui
                .add_enabled(
                    !entries.is_empty()
                        && !self.export_path.trim().is_empty()
                        && !state.busy(Kind::Export),
                    egui::Button::new("Export audit entries"),
                )
                .clicked()
            {
                let contents = entries
                    .iter()
                    .filter_map(|entry| serde_json::to_string(entry).ok())
                    .map(|line| format!("{line}\n"))
                    .collect();
                commands.push(Command::ExportText {
                    path: self.export_path.clone(),
                    contents,
                });
            }
        });
        if self.clear_pending {
            let mut clear = false;
            let mut cancel = false;
            let response = egui::Modal::new(egui::Id::unique("clear-local-audit")).show(ui.ctx(), |ui| {
                ui.heading("Clear local audit history?");
                ui.label("Permanently remove the stored operation history on this computer. This does not change any device or disable future recording.");
                ui.horizontal(|ui| { clear = ui.button("Confirm clear history").clicked(); cancel = ui.button("Keep audit history").clicked(); });
            });
            if clear {
                commands.push(Command::ClearAudit);
            }
            if clear || cancel || response.should_close() {
                self.clear_pending = false;
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/ui/pages/audit.rs"]
mod tests;
