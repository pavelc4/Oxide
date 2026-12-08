use super::*;
use egui_kittest::{Harness, kittest::Queryable};

#[test]
fn settings_preview_and_save_keep_existing_transport_values() {
    let mut state = AppState::default();
    state.config = Some(AppConfig {
        adb_path: Some("/custom/adb".into()),
        setup_completed: true,
        ..Default::default()
    });
    state.config_revision = 1;
    let mut view = SettingsView::default();
    let mut light = false;
    view.sync(&state, &mut light);
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1000.0, 1300.0))
        .build_ui_state(
        |ui, (view, state, light, commands): &mut (SettingsView, AppState, bool, Vec<Command>)| {
            view.show(ui, state, light, Palette::new(*light), commands);
        },
        (view, state, light, Vec::new()),
    );
    harness.get_by_label("Light theme").click();
    harness.run();
    assert!(harness.state().2);
    harness.get_by_label("Compact corners").click();
    harness.run();
    harness.get_by_label("Graphite").click();
    harness.run();
    harness.get_by_label("Save settings").click();
    harness.run();
    assert!(matches!(
        harness.state().3.last(),
        Some(Command::SaveConfig(config)) if config.adb_path.as_deref() == Some("/custom/adb")
            && config.appearance.corners == Corners::Compact
            && config.setup_completed
    ));
    harness.get_by_label("Reload settings").click();
    harness.run();
    assert!(matches!(
        harness.state().3.last(),
        Some(Command::LoadConfig)
    ));
    harness.check_accessibility();
}
