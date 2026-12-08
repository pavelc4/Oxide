use super::theme::Palette;
use crate::jobs::Command;
use eframe::egui;

pub struct Confirmation {
    pub description: String,
    pub serial: String,
    pub command: Command,
}

pub fn confirm(
    ctx: &egui::Context,
    pending: &mut Option<Confirmation>,
    selected: Option<&str>,
) -> Option<Command> {
    let item = pending.as_ref()?;
    let mut accepted = false;
    let mut cancelled = false;
    let response = egui::Modal::new(egui::Id::unique("confirm-device-operation")).show(ctx, |ui| {
        ui.set_max_width(440.0);
        ui.heading("Confirm device operation");
        ui.label(&item.description);
        ui.label(format!("Target: {}", item.serial));
        let same_device = selected == Some(item.serial.as_str());
        if !same_device {
            ui.label("The selected device changed. Cancel and start the action again.");
        }
        ui.horizontal(|ui| {
            accepted = ui
                .add_enabled(same_device, egui::Button::new("Confirm operation"))
                .clicked();
            cancelled = ui.button("Cancel operation").clicked();
        });
    });
    if accepted {
        return pending.take().map(|item| item.command);
    }
    if cancelled || response.should_close() {
        *pending = None;
    }
    None
}

pub fn field(ui: &mut egui::Ui, label: &str, value: &mut String) -> egui::Response {
    let label = ui.label(label);
    let response = ui
        .add(egui::TextEdit::singleline(value).desired_width(ui.available_width()))
        .labelled_by(label.id);
    if response.has_focus() {
        ui.painter().rect_stroke(
            response.rect,
            8,
            egui::Stroke::new(2.0, ui.visuals().hyperlink_color),
            egui::StrokeKind::Outside,
        );
    }
    response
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
        .corner_radius(p.card_radius)
        .inner_margin(20)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            content(ui)
        })
        .inner
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::{
        Harness,
        kittest::{NodeT, Queryable},
    };

    #[test]
    fn confirmation_can_accept_cancel_escape_and_reject_changed_device() {
        for (button, selected) in [
            ("Confirm operation", "fixture"),
            ("Cancel operation", "fixture"),
            ("Cancel operation", "other"),
        ] {
            let pending = Some(Confirmation {
                description: "Fixture operation; no device is called".into(),
                serial: "fixture".into(),
                command: Command::InstallApk("fixture.apk".into()),
            });
            let mut harness = Harness::builder()
                .with_size(egui::vec2(700.0, 500.0))
                .build_ui_state(
                    |ui, (pending, output): &mut (Option<Confirmation>, Option<Command>)| {
                        if let Some(command) = confirm(ui.ctx(), pending, Some(selected)) {
                            *output = Some(command);
                        }
                    },
                    (pending, None),
                );
            harness.run();
            if selected == "other" {
                assert!(
                    harness
                        .get_by_label("Confirm operation")
                        .accesskit_node()
                        .is_disabled()
                );
            }
            harness.get_by_label(button).click();
            harness.run();
            assert!(harness.state().0.is_none());
            assert_eq!(harness.state().1.is_some(), button == "Confirm operation");
        }
        let mut harness = Harness::new_ui_state(
            |ui, pending: &mut Option<Confirmation>| {
                confirm(ui.ctx(), pending, Some("fixture"));
            },
            Some(Confirmation {
                description: "Fixture".into(),
                serial: "fixture".into(),
                command: Command::InstallApk("fixture.apk".into()),
            }),
        );
        harness.run();
        harness.key_press(egui::Key::Escape);
        harness.run();
        assert!(harness.state().is_none());
    }

    #[test]
    fn file_sizes_have_explicit_units() {
        assert_eq!(super::bytes(0), "0 B");
        assert_eq!(super::bytes(1 << 20), "1.0 MB");
        assert_eq!(super::bytes(3 << 30), "3.0 GB");
    }
}
