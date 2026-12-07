use std::io::Read;

use crate::device::shell::{arguments, logcat::shell_cmd};
use adb_client::server_device::ADBServerDevice;
use adb_client::{ADBListItem, ADBListItemType};

#[derive(Debug, Clone, serde::Serialize)]
pub struct FileEntry {
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    pub permissions: String,
    pub modified: u32,
}

pub fn list_files(device: &mut ADBServerDevice, path: &str) -> Vec<FileEntry> {
    list_files_checked(device, path).unwrap_or_default()
}

pub fn list_files_checked(
    device: &mut ADBServerDevice,
    path: &str,
) -> Result<Vec<FileEntry>, String> {
    device
        .list(path)
        .map(|items| items.into_iter().map(convert_entry).collect())
        .map_err(|e| format!("Cannot list {path}: {e}"))
}

pub fn pull_file(
    device: &mut ADBServerDevice,
    remote: &str,
    local: &mut dyn std::io::Write,
) -> Result<(), String> {
    device
        .pull(&remote, local)
        .map_err(|e| format!("pull: {e}"))
}

pub fn pull_item(device: &mut ADBServerDevice, remote: &str, local: &str) -> Result<(), String> {
    if let Some(parent) = std::path::Path::new(local).parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }

    let metadata = device
        .stat(&remote)
        .map_err(|e| format!("stat {remote}: {e}"))?;
    if metadata.file_perm & 0o170000 != 0o040000 {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(local)
            .map_err(|e| format!("create {local}: {e}"))?;
        return pull_file(device, remote, &mut file);
    }

    let items = list_files_checked(device, remote)?;
    std::fs::create_dir_all(local).map_err(|e| format!("mkdir {local}: {e}"))?;
    for item in items {
        if item.name == "."
            || item.name == ".."
            || item.name.contains('/')
            || item.name.contains('\\')
        {
            return Err("Device returned an unsafe filename.".into());
        }
        let child_remote = format!("{}/{}", remote.trim_end_matches('/'), item.name);
        let child_local = std::path::Path::new(local).join(&item.name);
        let child_local_str = child_local.to_string_lossy();
        pull_item(device, &child_remote, &child_local_str)?;
    }
    Ok(())
}

pub fn push_file(
    device: &mut ADBServerDevice,
    data: &mut dyn Read,
    remote: &str,
) -> Result<(), String> {
    device.push(data, remote).map_err(|e| format!("push: {e}"))
}

pub fn push_item(device: &mut ADBServerDevice, local: &str, remote: &str) -> Result<(), String> {
    let path = std::path::Path::new(local);
    if !path.exists() {
        return Err(format!("local path '{local}' does not exist"));
    }

    if path.is_dir() {
        create_dir(device, remote)?;
        let entries = std::fs::read_dir(path).map_err(|e| format!("read_dir {local}: {e}"))?;
        for entry in entries {
            let entry = entry.map_err(|e| format!("read directory entry: {e}"))?;
            let child_local = entry.path();
            let file_name = child_local
                .file_name()
                .unwrap_or_default()
                .to_string_lossy();
            let child_remote = format!("{}/{}", remote.trim_end_matches('/'), file_name);

            if child_local.is_dir() {
                push_item(device, &child_local.to_string_lossy(), &child_remote)?;
            } else {
                let mut file = std::fs::File::open(&child_local)
                    .map_err(|e| format!("open {}: {e}", child_local.display()))?;
                push_file(device, &mut file, &child_remote)?;
            }
        }
        Ok(())
    } else {
        let mut file = std::fs::File::open(path).map_err(|e| format!("open {local}: {e}"))?;
        push_file(device, &mut file, remote)
    }
}

pub fn delete_file(device: &mut ADBServerDevice, path: &str) -> Result<(), String> {
    let path = arguments::mutable_path(path)?;
    shell_cmd(device, &format!("rm -rf -- {path}"))?;
    Ok(())
}

pub fn create_dir(device: &mut ADBServerDevice, path: &str) -> Result<(), String> {
    let path = arguments::mutable_path(path)?;
    shell_cmd(device, &format!("mkdir -p -- {path}"))?;
    Ok(())
}

pub fn rename(device: &mut ADBServerDevice, src: &str, dst: &str) -> Result<(), String> {
    let (src, dst) = (arguments::mutable_path(src)?, arguments::mutable_path(dst)?);
    shell_cmd(device, &format!("mv -- {src} {dst}"))?;
    Ok(())
}

fn convert_entry(item: ADBListItemType) -> FileEntry {
    let (adb_item, is_dir) = match item {
        ADBListItemType::Directory(i) => (i, true),
        other => (into_inner(other), false),
    };
    FileEntry {
        name: adb_item.name,
        is_dir,
        size: adb_item.size as u64,
        permissions: format!("{:o}", adb_item.permissions),
        modified: adb_item.time,
    }
}

fn into_inner(item: ADBListItemType) -> ADBListItem {
    match item {
        ADBListItemType::Fifo(i)
        | ADBListItemType::CharacterDevice(i)
        | ADBListItemType::Directory(i)
        | ADBListItemType::BlockDevice(i)
        | ADBListItemType::File(i)
        | ADBListItemType::Symlink(i)
        | ADBListItemType::Socket(i)
        | ADBListItemType::Other(i) => i,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn destructive_root_paths_are_rejected_before_contacting_device() {
        let mut device = ADBServerDevice::new("unit-test-no-device".into(), None);
        assert!(delete_file(&mut device, "/").is_err());
        assert!(rename(&mut device, "/sdcard/..", "/other").is_err());
        assert!(create_dir(&mut device, "relative").is_err());
    }

    #[test]
    fn test_convert_file_entry() {
        let item = ADBListItem {
            name: "test.txt".into(),
            time: 1234567890,
            permissions: 0o100644,
            size: 1024,
        };
        let entry = convert_entry(ADBListItemType::File(item));
        assert_eq!(entry.name, "test.txt");
        assert!(!entry.is_dir);
        assert_eq!(entry.size, 1024);
        assert_eq!(entry.modified, 1234567890);
    }

    #[test]
    fn test_convert_dir_entry() {
        let item = ADBListItem {
            name: "data".into(),
            time: 1234567890,
            permissions: 0o40755,
            size: 4096,
        };
        let entry = convert_entry(ADBListItemType::Directory(item));
        assert_eq!(entry.name, "data");
        assert!(entry.is_dir);
    }
}
