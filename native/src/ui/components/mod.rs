use super::theme::Palette;
use eframe::egui;

pub fn card<R>(ui: &mut egui::Ui, p: Palette, content: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new()
        .fill(p.panel)
        .corner_radius(28)
        .inner_margin(20)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            content(ui)
        })
        .inner
}
