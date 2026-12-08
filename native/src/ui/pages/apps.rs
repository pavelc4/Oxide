use crate::{
    jobs::{Command, Kind, PackageAction, PackageFilter},
    state::AppState,
    ui::{
        components::{Confirmation, card, field},
        theme::Palette,
    },
};
use eframe::egui;
use std::collections::BTreeSet;

#[derive(Default)]
pub struct AppsView {
    search: String,
    filter: PackageFilter,
    selected: BTreeSet<String>,
    active: Option<String>,
    apk_path: String,
    export_dir: String,
}

impl AppsView {
    pub fn reset_device(&mut self) {
        self.selected.clear();
        self.active = None;
    }

    pub fn refresh_command(&self) -> Command {
        Command::Packages(self.filter)
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        state: &mut AppState,
        p: Palette,
        commands: &mut Vec<Command>,
        confirm: &mut Option<Confirmation>,
    ) {
        self.selected.retain(|name| state.packages.contains(name));
        if self
            .active
            .as_ref()
            .is_some_and(|name| !state.packages.contains(name))
        {
            self.active = None;
        }
        if let Some(path) = ui.input(|input| {
            input
                .raw
                .dropped_files
                .first()
                .map(|file| file.path().to_path_buf())
        }) {
            self.apk_path = path.to_string_lossy().into_owned();
        }
        card(ui, p, |ui| {
            ui.heading("App Manager");
            field(ui, "Search packages", &mut self.search);
            ui.horizontal_wrapped(|ui| {
                for (label, filter) in [
                    ("All", PackageFilter::All),
                    ("User", PackageFilter::User),
                    ("System", PackageFilter::System),
                    ("Enabled", PackageFilter::Enabled),
                    ("Disabled", PackageFilter::Disabled),
                ] {
                    if ui
                        .selectable_value(&mut self.filter, filter, label)
                        .changed()
                    {
                        state.invalidate(Kind::Packages);
                        state.invalidate(Kind::PackageInfo);
                        state.packages.clear();
                        state.package_info = None;
                        self.reset_device();
                        if state.selected.is_some() {
                            commands.push(self.refresh_command());
                        }
                    }
                }
                if ui
                    .add_enabled(
                        state.selected.is_some() && !state.busy(Kind::Packages),
                        egui::Button::new("Refresh packages"),
                    )
                    .clicked()
                {
                    commands.push(self.refresh_command());
                }
            });
            if state.busy(Kind::Packages) {
                ui.label("Loading packages from the device...");
            }
            if state.selected.is_none() {
                ui.label("Select an authorized device to manage apps.");
            }
        });
        if ui.available_width() >= 850.0 {
            ui.columns(2, |columns| {
                self.list(&mut columns[0], state, p, commands, confirm);
                self.details(&mut columns[1], state, p, commands, confirm);
            });
        } else {
            self.list(ui, state, p, commands, confirm);
            self.details(ui, state, p, commands, confirm);
        }
    }

    fn list(
        &mut self,
        ui: &mut egui::Ui,
        state: &mut AppState,
        p: Palette,
        commands: &mut Vec<Command>,
        confirm: &mut Option<Confirmation>,
    ) {
        card(ui, p, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Select visible packages").clicked() {
                    self.selected.extend(
                        state
                            .packages
                            .iter()
                            .filter(|name| {
                                name.to_lowercase().contains(&self.search.to_lowercase())
                            })
                            .cloned(),
                    );
                }
                if ui.button("Clear selection").clicked() {
                    self.selected.clear();
                }
                ui.label(format!("{} selected", self.selected.len()));
            });
            let query = self.search.to_lowercase();
            let packages: Vec<String> = state
                .packages
                .iter()
                .filter(|name| name.to_lowercase().contains(&query))
                .cloned()
                .collect();
            if packages.is_empty() {
                ui.label("No matching packages. Refresh the list or change the filter.");
            }
            egui::ScrollArea::vertical()
                .id_salt("package-list")
                .max_height(300.0)
                .show_rows(ui, 42.0, packages.len(), |ui, rows| {
                    for index in rows {
                        let name = &packages[index];
                        ui.push_id(name, |ui| {
                            ui.horizontal(|ui| {
                                let mut checked = self.selected.contains(name);
                                let selection = ui
                                    .checkbox(&mut checked, "Select")
                                    .on_hover_text(format!("Select {name}"));
                                selection.widget_info(|| {
                                    egui::WidgetInfo::labeled(
                                        egui::Role::CheckBox,
                                        true,
                                        format!("Select {name}"),
                                    )
                                });
                                if selection.changed() {
                                    if checked {
                                        self.selected.insert(name.clone());
                                    } else {
                                        self.selected.remove(name);
                                    }
                                }
                                if ui
                                    .selectable_label(self.active.as_ref() == Some(name), name)
                                    .clicked()
                                {
                                    self.active = Some(name.clone());
                                    state.package_info = None;
                                    state.invalidate(Kind::PackageInfo);
                                    commands.push(Command::PackageInfo(name.clone()));
                                }
                            });
                        });
                    }
                });
            ui.horizontal_wrapped(|ui| {
                for (label, action) in [("Launch", PackageAction::Launch), ("Force stop", PackageAction::Stop), ("Enable", PackageAction::Enable), ("Disable", PackageAction::Disable), ("Clear data", PackageAction::Clear), ("Uninstall", PackageAction::Uninstall)] {
                    let packages = if self.selected.is_empty() { self.active.iter().cloned().collect() } else { self.selected.iter().cloned().collect::<Vec<_>>() };
                    if ui.add_enabled(state.selected.is_some() && !packages.is_empty() && !state.busy(Kind::PackageWork), egui::Button::new(label)).clicked() {
                        *confirm = Some(Confirmation { description: format!("{label} {} package(s): {}. Clearing data and uninstalling can permanently remove application data.", packages.len(), packages.join(", ")), serial: state.selected.clone().unwrap_or_default(), command: Command::PackageWork { action, packages } });
                    }
                }
            });
        });
    }

    fn details(
        &mut self,
        ui: &mut egui::Ui,
        state: &AppState,
        p: Palette,
        commands: &mut Vec<Command>,
        confirm: &mut Option<Confirmation>,
    ) {
        if state.busy(Kind::PackageInfo) {
            ui.label("Reading package details...");
        }
        if let Some(info) = &state.package_info
            && self.active.as_ref() == Some(&info.package_name)
        {
            card(ui, p, |ui| {
                ui.strong(&info.package_name);
                for (label, value) in [
                    ("Version", info.version_name.as_deref()),
                    ("APK", info.apk_path.as_deref()),
                    ("Data", info.data_dir.as_deref()),
                    ("Installed", info.first_install_time.as_deref()),
                ] {
                    ui.label(format!("{label}: {}", value.unwrap_or("Unavailable")));
                }
                if ui.button("Copy package details").clicked() {
                    ui.ctx().copy_text(format!("{info:#?}"));
                }
            });
        } else {
            card(ui, p, |ui| {
                ui.strong("Package details");
                ui.label("Choose a package from the list to inspect it.");
            });
        }
        card(ui, p, |ui| {
            ui.strong("Install / Export APK");
            ui.label("Drop an APK or split-APK folder onto this page, or enter its path. Installation requires confirmation.");
            field(ui, "Local APK file or split-APK folder", &mut self.apk_path);
            if ui
                .add_enabled(
                    state.selected.is_some()
                        && !state.busy(Kind::Transfer)
                        && !self.apk_path.trim().is_empty(),
                    egui::Button::new("Install APK"),
                )
                .clicked()
            {
                *confirm = Some(Confirmation {
                    description: format!(
                        "Install APK from {} on the selected device?",
                        self.apk_path
                    ),
                    serial: state.selected.clone().unwrap_or_default(),
                    command: Command::InstallApk(self.apk_path.trim().into()),
                });
            }
            field(
                ui,
                "Local export directory (existing APK files will not be overwritten)",
                &mut self.export_dir,
            );
            if ui
                .add_enabled(
                    self.active.is_some()
                        && state.selected.is_some()
                        && !state.busy(Kind::Transfer)
                        && !self.export_dir.trim().is_empty(),
                    egui::Button::new("Export selected APK"),
                )
                .clicked()
            {
                commands.push(Command::ExportApk {
                    package: self.active.clone().unwrap_or_default(),
                    destination: self.export_dir.trim().into(),
                });
            }
            if state.busy(Kind::Transfer) {
                ui.label("Transferring APK files. Wait for the result before disconnecting.");
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::{Harness, kittest::Queryable};

    #[test]
    fn filter_changes_emit_typed_package_requests() {
        let mut state = fixture();
        state.packages = vec!["com.example.fixture".into()];
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1000.0, 1100.0))
            .build_ui_state(
                |ui, (view, state, commands): &mut (AppsView, AppState, Vec<Command>)| {
                    view.show(ui, state, Palette::new(false), commands, &mut None);
                },
                (AppsView::default(), state, Vec::new()),
            );
        harness.get_by_label("System").click();
        harness.run();
        assert!(matches!(
            harness.state().2.last(),
            Some(Command::Packages(PackageFilter::System))
        ));
        harness.check_accessibility();
    }

    fn fixture() -> AppState {
        use crate::device::types::*;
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
        state
    }

    #[test]
    fn details_batch_and_transfer_controls_emit_only_typed_commands() {
        for light in [false, true] {
            let mut state = fixture();
            state.packages = vec!["com.example.one".into(), "com.example.two".into()];
            let mut harness = Harness::builder()
                .with_size(egui::vec2(1180.0, 1000.0))
                .with_context_setup(move |ctx| Palette::new(light).apply(ctx, light))
                .build_ui_state(
                    |ui,
                     (view, state, commands, pending): &mut (
                        AppsView,
                        AppState,
                        Vec<Command>,
                        Option<Confirmation>,
                    )| {
                        view.show(ui, state, Palette::new(light), commands, pending);
                    },
                    (
                        AppsView {
                            apk_path: "/fixture/base.apk".into(),
                            export_dir: "/fixture/export".into(),
                            ..Default::default()
                        },
                        state,
                        Vec::new(),
                        None,
                    ),
                );
            harness.get_by_label("com.example.one").click();
            harness.run();
            assert!(
                matches!(harness.state().2.last(), Some(Command::PackageInfo(name)) if name == "com.example.one")
            );
            harness.get_by_label("Select visible packages").click();
            harness.run();
            for action in [
                "Launch",
                "Force stop",
                "Enable",
                "Disable",
                "Clear data",
                "Uninstall",
            ] {
                harness.get_by_label(action).click();
                harness.run();
                assert!(
                    matches!(&harness.state().3.as_ref().unwrap().command, Command::PackageWork { packages, .. } if packages.len() == 2)
                );
            }
            harness.get_by_label("Install APK").click();
            harness.run();
            assert!(matches!(
                &harness.state().3.as_ref().unwrap().command,
                Command::InstallApk(_)
            ));
            harness.get_by_label("Export selected APK").click();
            harness.run();
            assert!(
                matches!(harness.state().2.last(), Some(Command::ExportApk { package, .. }) if package == "com.example.one")
            );
            harness.get_by_label("Clear selection").click();
            harness.run();
            assert!(harness.state().0.selected.is_empty());
            harness.get_by_label("Refresh packages").click();
            harness.run();
            assert!(matches!(
                harness.state().2.last(),
                Some(Command::Packages(PackageFilter::All))
            ));
            harness.check_accessibility();
        }
    }

    #[test]
    fn refresh_retains_active_filter_and_device_change_clears_selection() {
        let mut view = AppsView {
            filter: PackageFilter::System,
            active: Some("com.fixture".into()),
            selected: BTreeSet::from(["com.fixture".into()]),
            ..Default::default()
        };
        view.reset_device();
        assert!(view.active.is_none());
        assert!(view.selected.is_empty());
        assert!(matches!(
            view.refresh_command(),
            Command::Packages(PackageFilter::System)
        ));
    }
}
