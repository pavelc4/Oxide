use super::theme::Palette;
use eframe::egui;

pub fn field(ui: &mut egui::Ui, label: &str, value: &mut String) -> egui::Response {
    let label = ui.label(label);
    ui.add(egui::TextEdit::singleline(value).desired_width(ui.available_width()))
        .labelled_by(label.id)
}

pub fn bytes(value: u64) -> String {
    if value >= 1 << 30 {
        format!("{:.1} GB", value as f64 / (1_u64 << 30) as f64)
    } else if value >= 1 << 20 {
        format!("{:.1} MB", value as f64 / (1_u64 << 20) as f64)
    } else if value >= 1 << 10 {
        format!("{:.1} KB", value as f64 / 1024.0)
    } else {
        format!("{value} B")
    }
}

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

#[cfg(test)]
mod tests {
    #[test]
    fn file_sizes_have_explicit_units() {
        assert_eq!(super::bytes(0), "0 B");
        assert_eq!(super::bytes(1 << 20), "1.0 MB");
        assert_eq!(super::bytes(3 << 30), "3.0 GB");
    }
}
