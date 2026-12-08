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

mod details;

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

#[cfg(test)]
#[path = "../../../tests/unit/ui/pages/files.rs"]
mod tests;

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
        details::show(self, ui, state, p, commands, pending);
    }
}
