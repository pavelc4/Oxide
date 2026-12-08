use super::*;
use crate::device::{perf::monitor::ProcessItem, types::*};
use egui_kittest::{Harness, kittest::Queryable};

#[test]
fn refresh_details_and_termination_are_typed_and_confirmed() {
    for light in [false, true] {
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
        state.processes.push(ProcessItem {
            pid: 321,
            user: "u0_a123".into(),
            name: "com.example.fixture".into(),
            cpu: 1.0,
            mem: "1200 KB RSS".into(),
        });
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1000.0, 800.0))
            .with_context_setup(move |ctx| Palette::new(light).apply(ctx, light))
            .build_ui_state(
                |ui,
                 (view, state, commands, pending): &mut (
                    ProcessView,
                    AppState,
                    Vec<Command>,
                    Option<Confirmation>,
                )| {
                    view.show(ui, state, Palette::new(light), commands, pending);
                },
                (ProcessView::default(), state, Vec::new(), None),
            );
        harness
            .get_by_label("321  com.example.fixture  u0_a123  1200 KB RSS")
            .click();
        harness.run();
        harness.get_by_label("Copy process details").click();
        harness.run();
        harness.get_by_label("Terminate process").click();
        harness.run();
        assert!(matches!(
            &harness.state().3.as_ref().unwrap().command,
            Command::TerminateProcess { pid: 321, .. }
        ));
        harness.get_by_label("Refresh processes").click();
        harness.run();
        assert!(matches!(harness.state().2.last(), Some(Command::Processes)));
        harness.get_by_label("User Apps").click();
        harness.run();
        assert_eq!(harness.state().0.category, 1);
        harness.get_by_label("System Daemons").click();
        harness.run();
        assert_eq!(harness.state().0.category, 2);
        harness.check_accessibility();
    }
}
