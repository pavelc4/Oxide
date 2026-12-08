use super::*;
use crate::device::types::*;
use egui_kittest::{Harness, kittest::Queryable};

fn fixture() -> AppState {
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
    state.files_path = Some("/sdcard".into());
    state.files = vec![FileEntry {
        name: "fixture.txt".into(),
        is_dir: false,
        size: 12,
        permissions: "100644".into(),
        modified: 1,
    }];
    state
}

#[test]
fn file_controls_require_confirmation_and_emit_background_work() {
    for light in [false, true] {
        let view = FilesView {
            new_name: "renamed.txt".into(),
            local_source: "/fixture/source.txt".into(),
            local_destination: "/fixture/output.txt".into(),
            ..Default::default()
        };
        let mut harness = Harness::builder()
            .with_size(egui::vec2(1180.0, 1400.0))
            .with_context_setup(move |ctx| Palette::new(light).apply(ctx, light))
            .build_ui_state(
                |ui,
                 (view, state, commands, pending): &mut (
                    FilesView,
                    AppState,
                    Vec<Command>,
                    Option<Confirmation>,
                )| {
                    view.show(ui, state, Palette::new(light), commands, pending);
                },
                (view, fixture(), Vec::new(), None),
            );
        harness.get_by_label("File details").click();
        harness.run();
        assert_eq!(harness.state().0.active.as_deref(), Some("fixture.txt"));
        harness.get_by_label("Copy device path").click();
        harness.run();
        for label in [
            "Create folder",
            "Rename item",
            "Delete selected items",
            "Upload file or folder",
        ] {
            harness.get_by_label(label).click();
            harness.run();
            assert_eq!(harness.state().3.as_ref().unwrap().serial, "fixture");
        }
        harness.get_by_label("Download selected item").click();
        harness.run();
        assert!(
            matches!(harness.state().2.last(), Some(Command::Pull { remote, .. }) if remote == "/sdcard/fixture.txt")
        );
        harness.get_by_label("Select visible files").click();
        harness.run();
        assert_eq!(harness.state().0.selected.len(), 1);
        harness.get_by_label("Clear file selection").click();
        harness.run();
        assert!(harness.state().0.selected.is_empty());
        harness.get_by_label("Grid View").click();
        harness.run();
        assert!(harness.state().0.grid);
        harness.get_by_label("List View").click();
        harness.run();
        assert!(!harness.state().0.grid);
        harness.get_by_label("Refresh folder").click();
        harness.run();
        assert!(
            matches!(harness.state().2.last(), Some(Command::Files(path)) if path == "/sdcard")
        );
        harness.get_by_label("Downloads").click();
        harness.run();
        assert!(
            matches!(harness.state().2.last(), Some(Command::Files(path)) if path == "/sdcard/Download")
        );
        harness.check_accessibility();
    }
}

#[test]
fn directory_changes_clear_selection_and_reject_parent_traversal() {
    let mut view = FilesView::default();
    let mut state = fixture();
    let mut commands = Vec::new();
    view.navigate("/sdcard/Download/", &mut state, &mut commands);
    assert_eq!(view.path, "/sdcard/Download");
    assert!(state.files.is_empty());
    view.navigate("/sdcard/..", &mut state, &mut commands);
    assert_eq!(view.path, "/sdcard/Download");
    assert!(state.error.is_some());
}

#[test]
fn keyboard_can_select_a_folder_and_open_it() {
    let mut state = fixture();
    state.files[0].name = "Download".into();
    state.files[0].is_dir = true;
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1100.0, 1300.0))
        .build_ui_state(
            |ui, (view, state, commands): &mut (FilesView, AppState, Vec<Command>)| {
                view.show(ui, state, Palette::new(false), commands, &mut None);
            },
            (FilesView::default(), state, Vec::new()),
        );
    harness.get_by_label("Folder details").focus();
    harness.key_press(egui::Key::Enter);
    harness.run();
    assert_eq!(harness.state().0.active.as_deref(), Some("Download"));
    harness.get_by_label("Open selected folder").click();
    harness.run();
    assert!(
        matches!(harness.state().2.last(), Some(Command::Files(path)) if path == "/sdcard/Download")
    );
}

#[test]
fn category_filter_matches_real_extensions_and_directories() {
    let mut entry = fixture().files.remove(0);
    assert!(Category::Documents.includes(&entry));
    assert!(!Category::Apks.includes(&entry));
    entry.name = "fixture.APK".into();
    assert!(Category::Apks.includes(&entry));
    entry.is_dir = true;
    assert!(Category::Folders.includes(&entry));
    assert!(!Category::Apks.includes(&entry));
}
