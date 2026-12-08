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
