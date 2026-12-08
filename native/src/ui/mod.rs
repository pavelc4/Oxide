pub mod components;
pub mod pages;
pub mod theme;

use crate::{jobs::Command, state::AppState};
use eframe::egui::{self, RichText};
use theme::Palette;

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    #[default]
    Devices,
    Apps,
    Files,
    Process,
    Shell,
    Flasher,
    Logcat,
    Audit,
    Settings,
}

impl Page {
    pub const ALL: [Self; 9] = [
        Self::Devices,
        Self::Apps,
        Self::Files,
        Self::Process,
        Self::Shell,
        Self::Flasher,
        Self::Logcat,
        Self::Audit,
        Self::Settings,
    ];
    pub fn title(self) -> &'static str {
        match self {
            Self::Devices => "Devices",
            Self::Apps => "Apps",
            Self::Files => "Files",
            Self::Process => "Process",
            Self::Shell => "Shell",
            Self::Flasher => "Flasher",
            Self::Logcat => "Logcat",
            Self::Audit => "Audit",
            Self::Settings => "Settings",
        }
    }
    pub fn glyph(self) -> char {
        match self {
            Self::Devices => '\u{e1b1}',
            Self::Apps => '\u{e5c3}',
            Self::Files => '\u{e2c8}',
            Self::Process => '\u{e322}',
            Self::Shell => '\u{eb8e}',
            Self::Flasher => '\u{ea0b}',
            Self::Logcat => '\u{e048}',
            Self::Audit => '\u{e889}',
            Self::Settings => '\u{e8b8}',
        }
    }
}

#[derive(Default)]
pub struct View {
    pub page: Page,
    pub light: bool,
    pub devices: pages::devices::DevicesView,
    pub shell: pages::shell::ShellView,
    pub apps: pages::apps::AppsView,
    pub files: pages::files::FilesView,
    pub process: pages::process::ProcessView,
    pub logcat: pages::logcat::LogcatView,
    pub settings: pages::settings::SettingsView,
    pub audit: pages::audit::AuditView,
    pub flasher: pages::flasher::FlasherView,
    pub confirmation: Option<components::Confirmation>,
}

impl View {
    pub fn palette(&self) -> Palette {
        Palette::new(self.light).with_preferences(self.light, &self.settings.draft.appearance)
    }

    pub fn show(&mut self, root: &mut egui::Ui, state: &mut AppState) -> Vec<Command> {
        self.settings.sync(state, &mut self.light);
        if self.settings.draft.theme.as_deref() == Some("system") {
            self.light = root.ctx().system_theme() == Some(egui::Theme::Light);
        }
        let p = self.palette();
        let mut commands = Vec::new();
        egui::Panel::left("navigation")
            .exact_size(68.0)
            .resizable(false)
            .frame(egui::Frame::new().fill(p.background).inner_margin(10))
            .show(root, |ui| {
                ui.add_space(10.0);
                ui.label(theme::icon('\u{ea4b}').size(30.0).color(p.primary));
                ui.add_space(18.0);
                for page in Page::ALL {
                    let selected = self.page == page;
                    let button = egui::Button::new(theme::icon(page.glyph()).color(if selected {
                        p.on_primary
                    } else {
                        p.muted
                    }))
                    .min_size(egui::vec2(44.0, 44.0))
                    .fill(if selected { p.primary } else { p.background });
                    let response = ui
                        .add(button)
                        .on_hover_text(page.title())
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    response.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::Role::Button, true, page.title())
                    });
                    if response.clicked() {
                        self.page = page;
                    }
                }
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(p.background).inner_margin(24))
            .show(root, |ui| {
                let narrow = ui.available_width() < 850.0;
                ui.horizontal_wrapped(|ui| {
                    ui.vertical(|ui| {
                        ui.heading(if self.page == Page::Devices {
                            "OXIDE"
                        } else {
                            self.page.title()
                        });
                        ui.label(
                            RichText::new("Android device manager")
                                .color(p.muted)
                                .size(12.0),
                        );
                    });
                    if narrow {
                        ui.end_row();
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Refresh devices").clicked() {
                            commands.push(Command::Devices);
                        }
                        let previous = state.selected.clone();
                        let mut selected = previous.clone();
                        egui::ComboBox::from_id_salt("device-picker")
                            .width(220.0)
                            .truncate()
                            .selected_text(selected.as_deref().unwrap_or("Select device"))
                            .show_ui(ui, |ui| {
                                for device in &state.devices {
                                    ui.selectable_value(
                                        &mut selected,
                                        Some(device.serial.clone()),
                                        &device.serial,
                                    );
                                }
                            })
                            .response
                            .on_hover_text("Selected device");
                        state.select(selected);
                        if previous != state.selected {
                            self.apps.reset_device();
                            self.files.reset_device();
                            self.process.reset_device();
                            self.confirmation = None;
                        }
                    });
                });
                ui.add_space(18.0);
                if let Some(error) = state.error.clone() {
                    components::card(ui, p, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.colored_label(p.error, error);
                            if ui.button("Dismiss error").clicked() {
                                state.error = None;
                            }
                        });
                    });
                }
                if let Some(message) = state.message.clone() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(message);
                        if ui.button("Dismiss message").clicked() {
                            state.message = None;
                        }
                    });
                }
                egui::ScrollArea::vertical()
                    .id_salt(("page", self.page.title()))
                    .show(ui, |ui| match self.page {
                        Page::Devices => {
                            self.devices
                                .show(ui, state, p, &mut self.page, &mut commands);
                        }
                        Page::Settings => {
                            self.settings
                                .show(ui, state, &mut self.light, p, &mut commands);
                        }
                        Page::Shell => self.shell.show(ui, state, p, &mut commands),
                        Page::Apps => {
                            self.apps
                                .show(ui, state, p, &mut commands, &mut self.confirmation)
                        }
                        Page::Files => {
                            self.files
                                .show(ui, state, p, &mut commands, &mut self.confirmation)
                        }
                        Page::Process => {
                            self.process
                                .show(ui, state, p, &mut commands, &mut self.confirmation)
                        }
                        Page::Logcat => self.logcat.show(ui, state, p, &mut commands),
                        Page::Audit => self.audit.show(ui, state, p, &mut commands),
                        Page::Flasher => self.flasher.show(ui, state, p, &mut commands),
                    });
            });
        if let Some(command) = components::confirm(
            root.ctx(),
            &mut self.confirmation,
            state.selected.as_deref(),
        ) {
            commands.push(command);
        }
        commands
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::{Harness, kittest::Queryable};

    #[test]
    fn navigation_activates_real_destinations_in_both_themes() {
        for light in [false, true] {
            let mut harness = Harness::builder()
                .with_size(egui::vec2(1180.0, 800.0))
                .build_ui_state(
                    |ui, (view, state): &mut (View, AppState)| {
                        if !ui.ctx().data(|data| {
                            data.get_temp::<bool>(egui::Id::unique("fonts-ready"))
                                .unwrap_or(false)
                        }) {
                            theme::install(ui.ctx());
                            ui.ctx().data_mut(|data| {
                                data.insert_temp(egui::Id::unique("fonts-ready"), true)
                            });
                        }
                        Palette::new(view.light).apply(ui.ctx(), view.light);
                        view.show(ui, state);
                    },
                    (
                        View {
                            light,
                            ..View::default()
                        },
                        AppState::default(),
                    ),
                );
            harness.run();
            for page in Page::ALL {
                harness
                    .get_by_role_and_label(egui::Role::Button, page.title())
                    .click();
                harness.run();
                assert_eq!(harness.state().0.page, page);
            }
            harness.check_accessibility();
        }
    }
}
