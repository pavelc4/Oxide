use super::{
    AppState, Command, Confirmation, FileAction, FilesView, Kind, Palette, bytes, card, child_path,
    egui, field,
};

pub(super) fn show(
    view: &mut FilesView,
    ui: &mut egui::Ui,
    state: &mut AppState,
    p: Palette,
    commands: &mut Vec<Command>,
    pending: &mut Option<Confirmation>,
) {
    let active = state
        .files
        .iter()
        .find(|entry| view.active.as_ref() == Some(&entry.name));
    let active_path = active.and_then(|entry| child_path(&view.path, &entry.name).ok());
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
            ui.label("Choose File details or Folder details in the listing to inspect an item.");
        }
        if ui
            .add_enabled(active_path.is_some(), egui::Button::new("Copy device path"))
            .clicked()
        {
            ui.ctx().copy_text(active_path.clone().unwrap_or_default());
        }
        field(ui, "New folder or rename filename", &mut view.new_name);
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(ready, egui::Button::new("Create folder"))
                .clicked()
            {
                match child_path(&view.path, &view.new_name) {
                    Ok(path) => {
                        *pending = Some(Confirmation {
                            description: format!("Create device folder {path}?"),
                            serial: state.selected.clone().unwrap_or_default(),
                            command: Command::FileWork(FileAction::CreateDir(path)),
                        })
                    }
                    Err(error) => state.error = Some(error),
                }
            }
            if ui
                .add_enabled(ready && active_path.is_some(), egui::Button::new("Rename item"))
                .clicked()
            {
                match child_path(&view.path, &view.new_name) {
                    Ok(destination) => {
                        *pending = Some(Confirmation {
                            description: format!(
                                "Rename {} to {destination}? An existing destination will be rejected.",
                                active_path.as_deref().unwrap_or_default()
                            ),
                            serial: state.selected.clone().unwrap_or_default(),
                            command: Command::FileWork(FileAction::Rename {
                                source: active_path.clone().unwrap_or_default(),
                                destination,
                            }),
                        })
                    }
                    Err(error) => state.error = Some(error),
                }
            }
            if ui
                .add_enabled(
                    ready && (!view.selected.is_empty() || active_path.is_some()),
                    egui::Button::new("Delete selected items"),
                )
                .clicked()
            {
                let paths = if view.selected.is_empty() {
                    Ok(active_path.iter().cloned().collect())
                } else {
                    view.selected
                        .iter()
                        .map(|name| child_path(&view.path, name))
                        .collect::<Result<Vec<_>, _>>()
                };
                match paths {
                    Ok(paths) => {
                        *pending = Some(Confirmation {
                            description: format!(
                                "Permanently delete these device paths and all directory contents? This cannot be undone: {}",
                                paths.join(", ")
                            ),
                            serial: state.selected.clone().unwrap_or_default(),
                            command: Command::FileWork(FileAction::Delete(paths)),
                        })
                    }
                    Err(error) => state.error = Some(error),
                }
            }
        });
    });
    card(ui, p, |ui| {
        ui.strong("File transfers");
        ui.label("Drop a local file/folder here or enter its path. Upload can replace existing device files; downloads refuse to overwrite local files. Symbolic links are not followed.");
        field(ui, "Local source path to upload", &mut view.local_source);
        if ui
            .add_enabled(
                ready && !view.local_source.trim().is_empty(),
                egui::Button::new("Upload file or folder"),
            )
            .clicked()
        {
            let name = std::path::Path::new(&view.local_source)
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default();
            match child_path(&view.path, name) {
                Ok(remote) => {
                    *pending = Some(Confirmation {
                        description: format!(
                            "Upload {} to {remote}? Existing device files may be overwritten.",
                            view.local_source
                        ),
                        serial: state.selected.clone().unwrap_or_default(),
                        command: Command::Push {
                            local: view.local_source.clone(),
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
            &mut view.local_destination,
        );
        if ui
            .add_enabled(
                ready && active_path.is_some() && !view.local_destination.trim().is_empty(),
                egui::Button::new("Download selected item"),
            )
            .clicked()
        {
            commands.push(Command::Pull {
                remote: active_path.unwrap_or_default(),
                local: view.local_destination.clone(),
            });
        }
        if state.busy(Kind::Transfer) {
            ui.label("Transferring files. Wait for the result before disconnecting.");
        }
    });
}
