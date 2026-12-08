use super::*;
use egui_kittest::{Harness, kittest::Queryable};

#[test]
fn flasher_tabs_only_emit_readonly_and_scan_commands() {
    let mut state = AppState::default();
    state
        .fastboot_devices
        .push(crate::fastboot::flasher::FastbootDevice {
            serial: Some("fixture".into()),
            vendor_id: 1,
            product_id: 2,
            bus_info: "fixture".into(),
        });
    let view = FlasherView {
        folder: "/fixture/rom".into(),
        serial: Some("fixture".into()),
        ..Default::default()
    };
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1100.0, 1100.0))
        .build_ui_state(
            |ui, (view, state, commands): &mut (FlasherView, AppState, Vec<Command>)| {
                view.show(ui, state, Palette::new(false), commands);
            },
            (view, state, Vec::new()),
        );
    harness.get_by_label("Discover Fastboot devices").click();
    harness.run();
    assert!(matches!(
        harness.state().2.last(),
        Some(Command::FastbootDevices)
    ));
    harness.get_by_label("Read Fastboot variables").click();
    harness.run();
    assert!(matches!(
        harness.state().2.last(),
        Some(Command::FastbootVars(serial)) if serial == "fixture"
    ));
    harness.get_by_label("Scan ROM folder").click();
    harness.run();
    assert!(matches!(
        harness.state().2.last(),
        Some(Command::ScanFlashPlan(_))
    ));
    for (index, tab) in [
        "ROM Planner",
        "Manual Flasher",
        "ADB Sideload",
        "Fastboot Console",
    ]
    .iter()
    .enumerate()
    {
        harness.get_by_label(tab).click();
        harness.run();
        assert_eq!(harness.state().0.tab, index);
    }
    harness.check_accessibility();
}
