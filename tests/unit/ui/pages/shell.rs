use super::*;
use crate::device::types::*;
use egui_kittest::{Harness, kittest::Queryable};

#[test]
fn shell_submit_emits_a_command_without_running_it_in_render() {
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
    let mut harness = Harness::builder()
        .with_size(egui::vec2(900.0, 800.0))
        .build_ui_state(
            |ui, (view, state, commands): &mut (ShellView, AppState, Vec<Command>)| {
                view.show(ui, state, Palette::new(false), commands);
            },
            (
                ShellView {
                    input: "getprop ro.product.model".into(),
                    ..Default::default()
                },
                state,
                Vec::new(),
            ),
        );
    harness.get_by_label("Run command").click();
    harness.run();
    assert!(matches!(
        harness.state().2.last(),
        Some(Command::Shell(command)) if command == "getprop ro.product.model"
    ));
    assert!(harness.state().0.input.is_empty());
    harness.check_accessibility();
}

#[test]
fn transcript_preserves_command_and_output() {
    let mut state = AppState::default();
    state
        .shell_history
        .push_back(("id".into(), "uid=2000(shell)".into()));
    assert_eq!(transcript(&state), "$ id\nuid=2000(shell)\n");
}
