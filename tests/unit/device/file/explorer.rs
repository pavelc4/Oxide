use super::*;

#[test]
fn destructive_root_paths_are_rejected_before_contacting_device() {
    let mut device = ADBServerDevice::new("unit-test-no-device".into(), None);
    assert!(delete_file(&mut device, "/").is_err());
    assert!(rename(&mut device, "/sdcard/..", "/other").is_err());
    assert!(create_dir(&mut device, "relative").is_err());
    assert!(list_files_checked(&mut device, "/sdcard/..").is_err());
    assert!(push_item(&mut device, "/not-used", "/").is_err());
}

#[cfg(unix)]
#[test]
fn transfer_refuses_symbolic_links_before_contacting_device() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("target");
    let link = dir.path().join("link");
    std::fs::create_dir(&target).unwrap();
    std::os::unix::fs::symlink(target, &link).unwrap();
    let mut device = ADBServerDevice::new("fixture".into(), None);
    assert!(push_item(&mut device, link.to_str().unwrap(), "/sdcard/link").is_err());
    assert!(pull_item(&mut device, "/sdcard/file", link.to_str().unwrap()).is_err());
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
