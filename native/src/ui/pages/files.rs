use std::collections::BTreeSet;

use crate::{
    device::{file::explorer::FileEntry, shell::arguments::child_path},
    jobs::{Command, FileAction, Kind},
    state::AppState,
    ui::{
        components::{Confirmation, bytes, card, field},
        theme::Palette,
    },
};
use eframe::egui;

const LOCATIONS: [(&str, &str); 9] = [
    ("Internal Storage", "/sdcard"),
    ("Downloads", "/sdcard/Download"),
    ("DCIM (Photos)", "/sdcard/DCIM"),
    ("Pictures", "/sdcard/Pictures"),
    ("Music", "/sdcard/Music"),
    ("Movies", "/sdcard/Movies"),
    ("Documents", "/sdcard/Documents"),
    ("System Root", "/system"),
    ("Data Partition", "/data"),
];

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Category {
    #[default]
    All,
    Folders,
    Media,
    Documents,
    Archives,
    Apks,
}

impl Category {
    fn includes(self, entry: &FileEntry) -> bool {
        if self == Self::All {
            return true;
        }
        if entry.is_dir {
            return self == Self::Folders;
        }
        let extension = entry
            .name
            .rsplit('.')
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        match self {
            Self::Media => matches!(
                extension.as_str(),
                "png"
                    | "jpg"
                    | "jpeg"
                    | "webp"
                    | "gif"
                    | "mp4"
                    | "mkv"
                    | "webm"
                    | "mp3"
                    | "wav"
                    | "flac"
            ),
            Self::Documents => matches!(
                extension.as_str(),
                "txt" | "pdf" | "doc" | "docx" | "json" | "xml" | "md"
            ),
            Self::Archives => matches!(
                extension.as_str(),
                "zip" | "7z" | "tar" | "gz" | "xz" | "rar"
            ),
            Self::Apks => extension == "apk",
            _ => false,
        }
    }
}

pub struct FilesView {
    path: String,
    path_input: String,
    search: String,
    category: Category,
    grid: bool,
    sort: usize,
    descending: bool,
    selected: BTreeSet<String>,
    active: Option<String>,
    new_name: String,
    local_source: String,
    local_destination: String,
}

impl Default for FilesView {
    fn default() -> Self {
        Self {
            path: "/sdcard".into(),
            path_input: "/sdcard".into(),
            search: String::new(),
            category: Category::All,
            grid: false,
            sort: 0,
            descending: false,
            selected: BTreeSet::new(),
            active: None,
            new_name: String::new(),
            local_source: String::new(),
            local_destination: String::new(),
        }
    }
}

impl FilesView {
    pub fn reset_device(&mut self) {
        self.selected.clear();
        self.active = None;
    }

    pub fn refresh_command(&self) -> Command {
        Command::Files(self.path.clone())
    }

    fn navigate(&mut self, path: &str, state: &mut AppState, commands: &mut Vec<Command>) {
        if !path.starts_with('/')
            || path.contains('\0')
            || path.split('/').any(|part| part == "." || part == "..")
        {
            state.error =
                Some("Enter an absolute device directory without '.' or '..' components.".into());
            return;
        }
        self.path = format!(
            "/{}",
            path.split('/')
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join("/")
        );
        self.path_input.clone_from(&self.path);
        self.reset_device();
        state.invalidate(Kind::Files);
        state.files.clear();
        state.files_path = None;
        if state.selected.is_some() {
            commands.push(self.refresh_command());
        }
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        state: &mut AppState,
        p: Palette,
        commands: &mut Vec<Command>,
        pending: &mut Option<Confirmation>,
    ) {
        if state.files_path.as_deref() == Some(self.path.as_str()) && !state.busy(Kind::Files) {
            self.selected
                .retain(|name| state.files.iter().any(|entry| &entry.name == name));
            if self
                .active
                .as_ref()
                .is_some_and(|name| !state.files.iter().any(|entry| &entry.name == name))
            {
                self.active = None;
            }
        }
        if let Some(path) = ui.input(|input| {
            input
                .raw
                .dropped_files
                .first()
                .map(|file| file.path().to_path_buf())
        }) {
            self.local_source = path.to_string_lossy().into_owned();
        }
        card(ui, p, |ui| {
            ui.heading("File Explorer");
            field(ui, "Device directory", &mut self.path_input);
            ui.horizontal_wrapped(|ui| {
                if ui.button("Go to directory").clicked() {
                    self.navigate(&self.path_input.clone(), state, commands);
                }
                if ui
                    .add_enabled(self.path != "/", egui::Button::new("Parent folder"))
                    .clicked()
                {
                    let parent = self
                        .path
                        .rsplit_once('/')
                        .map(|(parent, _)| if parent.is_empty() { "/" } else { parent })
                        .unwrap_or("/")
                        .to_owned();
                    self.navigate(&parent, state, commands);
                }
                if ui
                    .add_enabled(
                        state.selected.is_some() && !state.busy(Kind::Files),
                        egui::Button::new("Refresh folder"),
                    )
                    .clicked()
                {
                    commands.push(self.refresh_command());
                }
            });
            if state.selected.is_none() {
                ui.label("Select an authorized device to browse its files.");
            }
            if state.busy(Kind::Files) {
                ui.label(format!("Reading {} from the device...", self.path));
            }
        });
        if ui.available_width() >= 900.0 {
            let width = ui.available_width();
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(190.0, 300.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| self.locations(ui, state, p, commands),
                );
                ui.allocate_ui_with_layout(
                    egui::vec2(width - 200.0, 300.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| self.workspace(ui, state, p, commands, pending),
                );
            });
        } else {
            card(ui, p, |ui| {
                ui.collapsing("Quick Access", |ui| self.locations(ui, state, p, commands));
            });
            self.workspace(ui, state, p, commands, pending);
        }
    }

    fn locations(
        &mut self,
        ui: &mut egui::Ui,
        state: &mut AppState,
        p: Palette,
        commands: &mut Vec<Command>,
    ) {
        card(ui, p, |ui| {
            ui.strong("Quick Access");
            for (name, path) in LOCATIONS {
                if ui.selectable_label(self.path == path, name).clicked() {
                    self.navigate(path, state, commands);
                }
            }
        });
    }

    fn workspace(
        &mut self,
        ui: &mut egui::Ui,
        state: &mut AppState,
        p: Palette,
        commands: &mut Vec<Command>,
        pending: &mut Option<Confirmation>,
    ) {
        let query = self.search.to_lowercase();
        let mut entries: Vec<FileEntry> = state
            .files
            .iter()
            .filter(|entry| {
                state.files_path.as_deref() == Some(self.path.as_str())
                    && entry.name.to_lowercase().contains(&query)
                    && self.category.includes(entry)
            })
            .cloned()
            .collect();
        entries.sort_by(|a, b| {
            let ordering = match self.sort {
                1 => a.size.cmp(&b.size),
                2 => a.modified.cmp(&b.modified),
                _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            };
            b.is_dir.cmp(&a.is_dir).then(if self.descending {
                ordering.reverse()
            } else {
                ordering
            })
        });
        card(ui, p, |ui| {
            field(ui, "Search files", &mut self.search);
            ui.horizontal_wrapped(|ui| {
                for (label, category) in [
                    ("All Files", Category::All),
                    ("Folders", Category::Folders),
                    ("Photos & Videos", Category::Media),
                    ("Documents", Category::Documents),
                    ("Archives", Category::Archives),
                    ("APKs", Category::Apks),
                ] {
                    ui.selectable_value(&mut self.category, category, label);
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut self.grid, false, "List View");
                ui.selectable_value(&mut self.grid, true, "Grid View");
                egui::ComboBox::from_label("Sort files")
                    .selected_text(["Name", "Size", "Modified"][self.sort])
                    .show_ui(ui, |ui| {
                        for (index, label) in ["Name", "Size", "Modified"].iter().enumerate() {
                            ui.selectable_value(&mut self.sort, index, *label);
                        }
                    });
                ui.checkbox(&mut self.descending, "Descending");
            });
            ui.horizontal_wrapped(|ui| {
                if ui.button("Select visible files").clicked() {
                    self.selected
                        .extend(entries.iter().map(|entry| entry.name.clone()));
                }
                if ui.button("Clear file selection").clicked() {
                    self.selected.clear();
                    self.active = None;
                }
                ui.label(format!(
                    "{} items, {} selected",
                    entries.len(),
                    self.selected.len()
                ));
            });
            if entries.is_empty() && !state.busy(Kind::Files) {
                ui.label("No files match this view. Refresh the folder or change the filter.");
            }
            let mut open = None;
            if self.grid {
                ui.horizontal_wrapped(|ui| {
                    for entry in &entries {
                        let label = format!(
                            "{}\n{}",
                            entry.name,
                            if entry.is_dir {
                                "Folder".into()
                            } else {
                                bytes(entry.size)
                            }
                        );
                        let response = ui.add_sized(
                            [140.0, 76.0],
                            egui::Button::selectable(
                                self.active.as_ref() == Some(&entry.name),
                                label,
                            )
                            .wrap(),
                        );
                        if response.clicked() {
                            self.active = Some(entry.name.clone());
                        }
                        if response.double_clicked() && entry.is_dir {
                            open = Some(entry.name.clone());
                        }
                    }
                });
            } else {
                egui::ScrollArea::vertical()
                    .id_salt("file-list")
                    .max_height(300.0)
                    .show_rows(ui, 44.0, entries.len(), |ui, rows| {
                        for index in rows {
                            let entry = &entries[index];
                            ui.push_id(&entry.name, |ui| {
                                ui.horizontal(|ui| {
                                    let mut checked = self.selected.contains(&entry.name);
                                    if ui
                                        .checkbox(&mut checked, format!("Select {}", entry.name))
                                        .changed()
                                    {
                                        if checked {
                                            self.selected.insert(entry.name.clone());
                                        } else {
                                            self.selected.remove(&entry.name);
                                        }
                                    }
                                    let response = ui.add(egui::Button::selectable(
                                        self.active.as_ref() == Some(&entry.name),
                                        if entry.is_dir {
                                            "Folder details"
                                        } else {
                                            "File details"
                                        },
                                    ));
                                    if response.clicked() {
                                        self.active = Some(entry.name.clone());
                                    }
                                    if response.double_clicked() && entry.is_dir {
                                        open = Some(entry.name.clone());
                                    }
                                    ui.label(bytes(entry.size));
                                });
                            });
                        }
                    });
            }
            let active = entries
                .iter()
                .find(|entry| self.active.as_ref() == Some(&entry.name));
            if ui
                .add_enabled(
                    active.is_some_and(|entry| entry.is_dir),
                    egui::Button::new("Open selected folder"),
                )
                .clicked()
            {
                open.clone_from(&self.active);
            }
            if let Some(name) = open {
                match child_path(&self.path, &name) {
                    Ok(path) => self.navigate(&path, state, commands),
                    Err(error) => state.error = Some(error),
                }
            }
        });
        self.details(ui, state, p, commands, pending);
    }

    fn details(
        &mut self,
        ui: &mut egui::Ui,
        state: &mut AppState,
        p: Palette,
        commands: &mut Vec<Command>,
        pending: &mut Option<Confirmation>,
    ) {
        let active = state
            .files
            .iter()
            .find(|entry| self.active.as_ref() == Some(&entry.name));
        let active_path = active.and_then(|entry| child_path(&self.path, &entry.name).ok());
        let ready =
            state.selected.is_some() && !state.busy(Kind::FileWork) && !state.busy(Kind::Transfer);
        card(ui, p, |ui| {
            ui.strong("File Properties");
            if let Some(entry) = active {
                ui.label(&entry.name);
                ui.label(format!(
                    "{}; {}; permissions {}; modified {} (Unix seconds)",
                    if entry.is_dir { "Directory" } else { "File" },
                    bytes(entry.size),
                    entry.permissions,
                    entry.modified
                ));
            } else {
                ui.label(
                    "Choose File details or Folder details in the listing to inspect an item.",
                );
            }
            if ui
                .add_enabled(active_path.is_some(), egui::Button::new("Copy device path"))
                .clicked()
            {
                ui.ctx().copy_text(active_path.clone().unwrap_or_default());
            }
            field(ui, "New folder or rename filename", &mut self.new_name);
            ui.horizontal_wrapped(|ui| {
                if ui.add_enabled(ready, egui::Button::new("Create folder")).clicked() {
                    match child_path(&self.path, &self.new_name) {
                        Ok(path) => *pending = Some(Confirmation { description: format!("Create device folder {path}?"), serial: state.selected.clone().unwrap_or_default(), command: Command::FileWork(FileAction::CreateDir(path)) }),
                        Err(error) => state.error = Some(error),
                    }
                }
                if ui.add_enabled(ready && active_path.is_some(), egui::Button::new("Rename item")).clicked() {
                    match child_path(&self.path, &self.new_name) {
                        Ok(destination) => *pending = Some(Confirmation { description: format!("Rename {} to {destination}? An existing destination will be rejected.", active_path.as_deref().unwrap_or_default()), serial: state.selected.clone().unwrap_or_default(), command: Command::FileWork(FileAction::Rename { source: active_path.clone().unwrap_or_default(), destination }) }),
                        Err(error) => state.error = Some(error),
                    }
                }
                if ui.add_enabled(ready && (!self.selected.is_empty() || active_path.is_some()), egui::Button::new("Delete selected items")).clicked() {
                    let paths = if self.selected.is_empty() { Ok(active_path.iter().cloned().collect()) } else { self.selected.iter().map(|name| child_path(&self.path, name)).collect::<Result<Vec<_>, _>>() };
                    match paths {
                        Ok(paths) => *pending = Some(Confirmation { description: format!("Permanently delete these device paths and all directory contents? This cannot be undone: {}", paths.join(", ")), serial: state.selected.clone().unwrap_or_default(), command: Command::FileWork(FileAction::Delete(paths)) }),
                        Err(error) => state.error = Some(error),
                    }
                }
            });
        });
        card(ui, p, |ui| {
            ui.strong("File transfers");
            ui.label("Drop a local file/folder here or enter its path. Upload can replace existing device files; downloads refuse to overwrite local files. Symbolic links are not followed.");
            field(ui, "Local source path to upload", &mut self.local_source);
            if ui
                .add_enabled(
                    ready && !self.local_source.trim().is_empty(),
                    egui::Button::new("Upload file or folder"),
                )
                .clicked()
            {
                let name = std::path::Path::new(&self.local_source)
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or_default();
                match child_path(&self.path, name) {
                    Ok(remote) => {
                        *pending = Some(Confirmation {
                            description: format!(
                                "Upload {} to {remote}? Existing device files may be overwritten.",
                                self.local_source
                            ),
                            serial: state.selected.clone().unwrap_or_default(),
                            command: Command::Push {
                                local: self.local_source.clone(),
                                remote,
                            },
                        })
                    }
                    Err(error) => state.error = Some(error),
                }
            }
            field(
                ui,
                "New local destination path to download into",
                &mut self.local_destination,
            );
            if ui
                .add_enabled(
                    ready && active_path.is_some() && !self.local_destination.trim().is_empty(),
                    egui::Button::new("Download selected item"),
                )
                .clicked()
            {
                commands.push(Command::Pull {
                    remote: active_path.unwrap_or_default(),
                    local: self.local_destination.clone(),
                });
            }
            if state.busy(Kind::Transfer) {
                ui.label("Transferring files. Wait for the result before disconnecting.");
            }
        });
    }
}

#[cfg(test)]
mod tests {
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
}
