use super::*;
use egui_kittest::{Harness, kittest::Queryable};

#[test]
fn disconnected_screen_keeps_wireless_setup_and_rescan_accessible() {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(900.0, 900.0))
        .build_ui_state(
        |ui, (view, state, page, commands): &mut (DevicesView, AppState, Page, Vec<Command>)| {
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
