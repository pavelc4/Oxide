use super::*;
use crate::device::types::*;
use egui_kittest::{Harness, kittest::Queryable};

#[test]
fn log_controls_pause_filter_export_and_clear_without_device_writes() {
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
        state.logs = crate::device::shell::logcat::parse_logcat_output(
            "07-18 14:30:03.000 1 2 I Fixture: explicit test data",
        );
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1100.0, 1100.0))
            .with_context_setup(move |ctx| Palette::new(light).apply(ctx, light))
            .build_ui_state(
                |ui, (view, state, commands): &mut (LogcatView, AppState, Vec<Command>)| {
                    view.show(ui, state, Palette::new(light), commands);
                },
                (
                    LogcatView {
                        export_path: "/fixture/logcat.log".into(),
                        ..Default::default()
                    },
                    state,
                    Vec::new(),
                ),
            );
        harness.get_by_label("Pause log polling").click();
        harness.run();
        assert!(harness.state().0.paused);
        harness.get_by_label("Resume log polling").click();
        harness.run();
        assert!(!harness.state().0.paused);
        harness.get_by_label("I").click();
        harness.run();
        assert_eq!(harness.state().0.priority, "I");
        harness.get_by_label("Copy filtered logs").click();
        harness.run();
        harness.get_by_label("Export filtered logs").click();
        harness.run();
        assert!(matches!(
            harness.state().2.last(),
            Some(Command::ExportText { contents, .. }) if contents.contains("Fixture: explicit test data")
        ));
        harness.get_by_label("Refresh logs").click();
        harness.run();
        assert!(matches!(harness.state().2.last(), Some(Command::Logs)));
        harness.get_by_label("Clear displayed logs").click();
        harness.run();
        assert!(harness.state().1.logs.is_empty());
        assert!(harness.state().0.paused);
        harness.check_accessibility();
    }
}
