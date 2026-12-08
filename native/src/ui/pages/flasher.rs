use crate::{
    jobs::{Command, Kind},
    state::AppState,
    ui::{
        components::{bytes, card, field},
        theme::Palette,
    },
};
use eframe::egui;
use std::collections::BTreeSet;

#[derive(Default)]
pub struct FlasherView {
    tab: usize,
    folder: String,
    serial: Option<String>,
    selected: BTreeSet<String>,
    partition: String,
    image: String,
    zip: String,
}

impl FlasherView {
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        state: &mut AppState,
        p: Palette,
        commands: &mut Vec<Command>,
    ) {
        if self.serial.as_ref().is_some_and(|serial| {
            !state
                .fastboot_devices
                .iter()
                .any(|device| device.serial.as_ref() == Some(serial))
        }) {
            self.serial = None;
            state.invalidate(Kind::FastbootVars);
            state.fastboot_vars = None;
        }
        card(ui, p, |ui| {
            ui.heading("Flasher Studio");
            ui.label("Read-only migration stage: USB discovery, Fastboot variables, and ROM plan inspection are available. Writing partitions, erasing, changing slots, OEM commands, and sideload are not wired. No flash is simulated.");
            if ui
                .add_enabled(
                    !state.busy(Kind::FastbootDevices),
                    egui::Button::new("Discover Fastboot devices"),
                )
                .clicked()
            {
                state.invalidate(Kind::FastbootVars);
                state.fastboot_vars = None;
                commands.push(Command::FastbootDevices);
            }
            if state.busy(Kind::FastbootDevices) {
                ui.label("Inspecting Fastboot USB devices...");
            }
            if state.fastboot_devices.is_empty() {
                ui.label("No Fastboot devices discovered. Connect a device in Fastboot mode and rescan; USB access may require OS permissions.");
            }
            let previous = self.serial.clone();
            egui::ComboBox::from_label("Fastboot target (separate from ADB picker)")
                .selected_text(self.serial.as_deref().unwrap_or("Select Fastboot device"))
                .truncate()
                .show_ui(ui, |ui| {
                    for device in &state.fastboot_devices {
                        if let Some(serial) = &device.serial {
                            ui.selectable_value(&mut self.serial, Some(serial.clone()), serial);
                        } else {
                            ui.label(format!(
                                "USB {} {:04x}:{:04x}: serial unavailable; check access",
                                device.bus_info, device.vendor_id, device.product_id
                            ));
                        }
                    }
                });
            if previous != self.serial {
                state.invalidate(Kind::FastbootVars);
                state.fastboot_vars = None;
            }
            if ui
                .add_enabled(
                    self.serial.is_some() && !state.busy(Kind::FastbootVars),
                    egui::Button::new("Read Fastboot variables"),
                )
                .clicked()
            {
                commands.push(Command::FastbootVars(
                    self.serial.clone().unwrap_or_default(),
                ));
            }
            if state.busy(Kind::FastbootVars) {
                ui.label("Reading Fastboot variables...");
            }
        });
        card(ui, p, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (index, label) in [
                    "ROM Planner",
                    "Manual Flasher",
                    "ADB Sideload",
                    "Fastboot Console",
                ]
                .iter()
                .enumerate()
                {
                    ui.selectable_value(&mut self.tab, index, *label);
                }
            });
            match self.tab {
                0 => {
                    field(ui, "Local ROM folder", &mut self.folder);
                    if ui
                        .add_enabled(
                            !self.folder.trim().is_empty() && !state.busy(Kind::FlashPlan),
                            egui::Button::new("Scan ROM folder"),
                        )
                        .clicked()
                    {
                        state.flash_plan = None;
                        self.selected.clear();
                        commands.push(Command::ScanFlashPlan(self.folder.clone()));
                    }
                    if state.busy(Kind::FlashPlan) {
                        ui.label("Scanning image files in the local ROM folder...");
                    }
                    if let Some(plan) = &state.flash_plan {
                        ui.label(format!(
                            "{}: {} recognized images, {}",
                            plan.folder,
                            plan.entries.len(),
                            bytes(plan.total_size)
                        ));
                        for entry in &plan.entries {
                            let mut selected = self.selected.contains(&entry.partition);
                            if ui
                                .checkbox(
                                    &mut selected,
                                    format!(
                                        "{}: {} ({})",
                                        entry.partition,
                                        entry.file_name,
                                        bytes(entry.size)
                                    ),
                                )
                                .changed()
                            {
                                if selected {
                                    self.selected.insert(entry.partition.clone());
                                } else {
                                    self.selected.remove(&entry.partition);
                                }
                            }
                        }
                        if plan.entries.is_empty() {
                            ui.label("No known partition image names found. Only recognized .img regular files are listed; unknown files are ignored.");
                        }
                    }
                    ui.label("Plan execution is not available yet. A recognized filename is not proof that an image is compatible with the target device.");
                }
                1 => {
                    field(ui, "Partition", &mut self.partition);
                    field(ui, "Local image path", &mut self.image);
                    ui.label("Manual flash/erase is not available. The reused Rust transport exists, but the old UI handler was unwired; this migration does not pretend those writes are verified.");
                }
                2 => {
                    field(ui, "Local sideload ZIP path", &mut self.zip);
                    ui.label("ADB sideload is not implemented in the migrated backend. No upload or reboot is performed from this tab.");
                }
                _ => {
                    ui.label("Read-only getvar results are shown below. Arbitrary Fastboot/OEM commands, bootloader lock/unlock, and active-slot changes are unavailable.");
                }
            }
        });
        card(ui, p, |ui| {
            ui.strong("Fastboot variables");
            if let Some((serial, vars)) = &state.fastboot_vars
                && self.serial.as_ref() == Some(serial)
            {
                for (name, value) in vars {
                    ui.label(format!("{name}: {value}"));
                }
                if ui.button("Copy Fastboot variables").clicked() {
                    ui.ctx()
                        .copy_text(vars.iter().map(|(k, v)| format!("{k}: {v}\n")).collect());
                }
            } else {
                ui.label("Select a Fastboot target and read its variables. Active slot is unknown until reported by the device.");
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::{Harness, kittest::Queryable};

    #[test]
    fn flasher_tabs_only_emit_readonly_and_scan_commands() {
        let mut state = AppState::default();
        state
            .fastboot_devices
            .push(crate::fastboot::flasher::FastbootDevice {
                serial: Some("fixture".into()),
                vendor_id: 1,
                product_id: 2,
                bus_info: "fixture".into(),
            });
        let view = FlasherView {
            folder: "/fixture/rom".into(),
            serial: Some("fixture".into()),
            ..Default::default()
        };
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1100.0, 1100.0))
            .build_ui_state(
                |ui, (view, state, commands): &mut (FlasherView, AppState, Vec<Command>)| {
                    view.show(ui, state, Palette::new(false), commands);
                },
                (view, state, Vec::new()),
            );
        harness.get_by_label("Discover Fastboot devices").click();
        harness.run();
        assert!(matches!(
            harness.state().2.last(),
            Some(Command::FastbootDevices)
        ));
        harness.get_by_label("Read Fastboot variables").click();
        harness.run();
        assert!(
            matches!(harness.state().2.last(), Some(Command::FastbootVars(serial)) if serial == "fixture")
        );
        harness.get_by_label("Scan ROM folder").click();
        harness.run();
        assert!(matches!(
            harness.state().2.last(),
            Some(Command::ScanFlashPlan(_))
        ));
        for (index, tab) in [
            "ROM Planner",
            "Manual Flasher",
            "ADB Sideload",
            "Fastboot Console",
        ]
        .iter()
        .enumerate()
        {
            harness.get_by_label(tab).click();
            harness.run();
            assert_eq!(harness.state().0.tab, index);
        }
        harness.check_accessibility();
    }
}
