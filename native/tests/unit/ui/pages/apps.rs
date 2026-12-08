use super::*;
use egui_kittest::{Harness, kittest::Queryable};

fn fixture() -> AppState {
    use crate::device::types::*;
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
    state
}

#[test]
fn filter_changes_emit_typed_package_requests() {
    let mut state = fixture();
    state.packages = vec!["com.example.fixture".into()];
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1000.0, 1100.0))
        .build_ui_state(
            |ui, (view, state, commands): &mut (AppsView, AppState, Vec<Command>)| {
                view.show(ui, state, Palette::new(false), commands, &mut None);
            },
            (AppsView::default(), state, Vec::new()),
        );
    harness.get_by_label("System").click();
    harness.run();
    assert!(matches!(
        harness.state().2.last(),
        Some(Command::Packages(PackageFilter::System))
    ));
    harness.check_accessibility();
}

#[test]
fn details_batch_and_transfer_controls_emit_only_typed_commands() {
    for light in [false, true] {
        let mut state = fixture();
        state.packages = vec!["com.example.one".into(), "com.example.two".into()];
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1180.0, 1000.0))
            .with_context_setup(move |ctx| Palette::new(light).apply(ctx, light))
            .build_ui_state(
                |ui,
                 (view, state, commands, pending): &mut (
                    AppsView,
                    AppState,
                    Vec<Command>,
                    Option<Confirmation>,
                )| {
                    view.show(ui, state, Palette::new(light), commands, pending);
                },
                (
                    AppsView {
                        apk_path: "/fixture/base.apk".into(),
                        export_dir: "/fixture/export".into(),
                        ..Default::default()
                    },
                    state,
                    Vec::new(),
                    None,
                ),
            );
        harness.get_by_label("com.example.one").click();
        harness.run();
        assert!(matches!(
            harness.state().2.last(),
            Some(Command::PackageInfo(name)) if name == "com.example.one"
        ));
        harness.get_by_label("Select visible packages").click();
        harness.run();
        for action in [
            "Launch",
            "Force stop",
            "Enable",
            "Disable",
            "Clear data",
            "Uninstall",
        ] {
            harness.get_by_label(action).click();
            harness.run();
            assert!(matches!(
                &harness.state().3.as_ref().unwrap().command,
                Command::PackageWork { packages, .. } if packages.len() == 2
            ));
        }
        harness.get_by_label("Install APK").click();
        harness.run();
        assert!(matches!(
            &harness.state().3.as_ref().unwrap().command,
            Command::InstallApk(_)
        ));
        harness.get_by_label("Export selected APK").click();
        harness.run();
        assert!(matches!(
            harness.state().2.last(),
            Some(Command::ExportApk { package, .. }) if package == "com.example.one"
        ));
        harness.get_by_label("Clear selection").click();
        harness.run();
        assert!(harness.state().0.selected.is_empty());
        harness.get_by_label("Refresh packages").click();
        harness.run();
        assert!(matches!(
            harness.state().2.last(),
            Some(Command::Packages(PackageFilter::All))
        ));
        harness.check_accessibility();
    }
}

#[test]
fn refresh_retains_active_filter_and_device_change_clears_selection() {
    let mut view = AppsView {
        filter: PackageFilter::System,
        active: Some("com.fixture".into()),
        selected: BTreeSet::from(["com.fixture".into()]),
        ..Default::default()
    };
    view.reset_device();
    assert!(view.active.is_none());
    assert!(view.selected.is_empty());
    assert!(matches!(
        view.refresh_command(),
        Command::Packages(PackageFilter::System)
    ));
}
