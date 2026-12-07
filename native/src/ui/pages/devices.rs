use crate::{
    jobs::{Command, Kind},
    state::AppState,
    ui::{
        Page,
        components::{bytes, card, field},
        theme::Palette,
    },
};
use eframe::egui::{self, RichText};

#[derive(Default)]
pub struct DevicesView {
    host: String,
    port: String,
}

impl DevicesView {
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        state: &mut AppState,
        p: Palette,
        page: &mut Page,
        commands: &mut Vec<Command>,
    ) {
        if state.busy(Kind::Devices) && state.devices.is_empty() {
            ui.label("Looking for connected ADB devices...");
        }
        if state.selected.is_none() {
            card(ui, p, |ui| {
                ui.heading("No Devices Connected");
                ui.label("Connect an Android device by USB or Wi-Fi. Enable USB debugging and authorize this computer on the device.");
                for device in &state.devices {
                    ui.label(format!("{}: {:?}", device.serial, device.state));
                }
                if ui.button("Rescan ADB Devices").clicked() {
                    commands.push(Command::Devices);
                }
            });
        } else {
            if ui.available_width() >= 800.0 {
                let width = ui.available_width();
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(
                        egui::vec2(width * 0.27, 340.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| device_art(ui, state, p),
                    );
                    ui.allocate_ui_with_layout(
                        egui::vec2(width * 0.71, 340.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| specifications(ui, state, p, page),
                    );
                });
            } else {
                device_art(ui, state, p);
                specifications(ui, state, p, page);
            }
            card(ui, p, |ui| {
                ui.strong("Live Performance Dashboard");
                if let Some(perf) = &state.performance {
                    let ram = if perf.ram.total == 0 {
                        0.0
                    } else {
                        100.0 * perf.ram.used as f32 / perf.ram.total as f32
                    };
                    ui.columns(2, |cols| {
                        cols[0].label(format!("CPU time share: {:.1}%", perf.cpu.user + perf.cpu.system)).on_hover_text("Share of cumulative CPU counters from /proc/stat, not an interval sample.");
                        sparkline(&mut cols[0], state.history.iter().map(|(cpu, _)| *cpu), p.primary);
                        cols[1].label(format!("RAM: {} / {} ({ram:.0}%)", bytes(perf.ram.used), bytes(perf.ram.total)));
                        sparkline(&mut cols[1], state.history.iter().map(|(_, ram)| *ram), p.primary);
                    });
                } else {
                    ui.label("Waiting for a performance sample from the device.");
                }
            });
        }
        card(ui, p, |ui| {
            ui.strong("Connect via IP Address");
            ui.label("Connect over Wi-Fi using the device's IPv4 address and ADB port.");
            field(ui, "Device address (IPv4:port)", &mut self.host);
            let busy = state.busy(Kind::Wireless);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        !busy && !self.host.trim().is_empty(),
                        egui::Button::new("Connect Device"),
                    )
                    .clicked()
                {
                    commands.push(Command::WirelessConnect(self.host.trim().into()));
                }
                if ui
                    .add_enabled(
                        !busy && !self.host.trim().is_empty(),
                        egui::Button::new("Disconnect Device"),
                    )
                    .clicked()
                {
                    commands.push(Command::WirelessDisconnect(self.host.trim().into()));
                }
                if busy {
                    ui.label("Updating wireless connection...");
                }
            });
        });
        card(ui, p, |ui| {
            ui.strong("Enable ADB over TCP/IP");
            ui.label("Requires an authorized USB device. This exposes ADB on the selected device's network; use a trusted network.");
            if self.port.is_empty() {
                self.port = "5555".into();
            }
            field(ui, "TCP/IP port", &mut self.port);
            if ui
                .add_enabled(
                    state.selected.is_some() && !state.busy(Kind::Wireless),
                    egui::Button::new("Enable TCP/IP"),
                )
                .clicked()
            {
                match self.port.parse::<u16>() {
                    Ok(port) if port != 0 => commands.push(Command::WirelessTcpip(port)),
                    _ => state.error = Some("TCP/IP port must be between 1 and 65535.".into()),
                }
            }
        });
    }
}

fn device_art(ui: &mut egui::Ui, state: &AppState, p: Palette) {
    card(ui, p, |ui| {
        ui.vertical_centered(|ui| {
            ui.add(
                egui::Image::new(egui::include_image!("../../../../static/device.svg"))
                    .fit_to_exact_size(egui::vec2(137.0, 290.0))
                    .alt_text("Connected device mockup"),
            );
            ui.label(
                RichText::new(
                    state
                        .info
                        .as_ref()
                        .and_then(|info| info.model.as_deref())
                        .unwrap_or("Connected device"),
                )
                .strong(),
            );
            ui.label(state.selected.as_deref().unwrap_or_default());
        });
    });
}

fn specifications(ui: &mut egui::Ui, state: &AppState, p: Palette, page: &mut Page) {
    card(ui, p, |ui| {
        ui.heading(
            state
                .info
                .as_ref()
                .and_then(|info| info.model.as_deref())
                .unwrap_or("Device information"),
        );
        ui.monospace(state.selected.as_deref().unwrap_or_default());
        if let Some(info) = &state.info {
            egui::Grid::new("device-specs")
                .num_columns(2)
                .spacing([24.0, 16.0])
                .show(ui, |ui| {
                    for (key, value) in [
                        (
                            "Android SDK",
                            info.sdk_version
                                .clone()
                                .unwrap_or_else(|| "Unavailable".into()),
                        ),
                        (
                            "Battery",
                            info.battery_level
                                .map(|level| format!("{level}%"))
                                .unwrap_or_else(|| "Unavailable".into()),
                        ),
                        (
                            "Codename",
                            info.device.clone().unwrap_or_else(|| "Unavailable".into()),
                        ),
                        (
                            "Product",
                            info.product.clone().unwrap_or_else(|| "Unavailable".into()),
                        ),
                    ] {
                        ui.colored_label(p.muted, key);
                        ui.label(value);
                        ui.end_row();
                    }
                });
            ui.add_space(12.0);
            if let (Some(used), Some(total)) = (info.storage_used, info.storage_total) {
                ui.label(format!(
                    "Internal Storage: {} / {}",
                    bytes(used),
                    bytes(total)
                ));
                let fraction = if total == 0 {
                    0.0
                } else {
                    used as f32 / total as f32
                };
                ui.add(egui::ProgressBar::new(fraction.clamp(0.0, 1.0)).fill(p.primary));
            }
        } else {
            ui.label("Reading device information...");
        }
    });
    card(ui, p, |ui| {
        ui.horizontal_wrapped(|ui| {
            for (label, target) in [
                ("File Explorer", Page::Files),
                ("App Manager", Page::Apps),
                ("ADB Shell", Page::Shell),
                ("Flasher Studio", Page::Flasher),
            ] {
                if ui.button(label).clicked() {
                    *page = target;
                }
            }
        });
    });
}

fn sparkline(ui: &mut egui::Ui, values: impl Iterator<Item = f32>, color: egui::Color32) {
    let values: Vec<_> = values.collect();
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 65.0), egui::Sense::hover());
    if values.len() < 2 {
        return;
    }
    let points = values
        .iter()
        .enumerate()
        .map(|(i, value)| {
            egui::pos2(
                rect.left() + rect.width() * i as f32 / (values.len() - 1) as f32,
                rect.bottom() - rect.height() * value.clamp(0.0, 100.0) / 100.0,
            )
        })
        .collect();
    ui.painter()
        .add(egui::Shape::line(points, egui::Stroke::new(2.0, color)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::{Harness, kittest::Queryable};

    #[test]
    fn disconnected_screen_keeps_wireless_setup_and_rescan_accessible() {
        let mut harness =
            Harness::builder()
                .with_size(egui::vec2(900.0, 900.0))
                .build_ui_state(
                    |ui,
                     (view, state, page, commands): &mut (
                        DevicesView,
                        AppState,
                        Page,
                        Vec<Command>,
                    )| {
                        view.show(ui, state, Palette::new(false), page, commands);
                    },
                    (
                        DevicesView::default(),
                        AppState::default(),
                        Page::Devices,
                        Vec::new(),
                    ),
                );
        harness.get_by_label("Rescan ADB Devices").click();
        harness.run();
        assert!(matches!(harness.state().3.last(), Some(Command::Devices)));
        harness.check_accessibility();
    }
}
