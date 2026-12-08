use super::*;

#[test]
fn test_partition_name_known() {
    assert_eq!(partition_name("boot.img"), Some("boot"));
    assert_eq!(partition_name("dtbo.img"), Some("dtbo"));
    assert_eq!(partition_name("system.img"), Some("system"));
    assert_eq!(partition_name("vendor.img"), Some("vendor"));
    assert_eq!(partition_name("super_empty.img"), None);
}

#[test]
fn test_partition_name_unknown() {
    assert_eq!(partition_name("random.img"), None);
    assert_eq!(partition_name("boot.bin"), None);
}

#[test]
fn test_partition_name_no_ext() {
    assert_eq!(partition_name("boot"), None);
}

#[test]
fn test_scan_nonexistent_folder() {
    let plan = scan_folder("/nonexistent/path");
    assert!(plan.entries.is_empty());
    assert_eq!(plan.total_size, 0);
    assert!(scan_folder_checked("/nonexistent/path").is_err());
}

#[test]
fn test_boot_is_first_in_sorted() {
    let tmp = tempfile::tempdir().unwrap();
    std::fs::write(tmp.path().join("vendor.img"), [0; 3]).unwrap();
    std::fs::write(tmp.path().join("boot.img"), [0; 5]).unwrap();
    std::fs::write(tmp.path().join("unrecognized.img"), [0; 7]).unwrap();
    let plan = scan_folder(tmp.path().to_str().unwrap());
    let names: Vec<&str> = plan.entries.iter().map(|e| e.partition.as_str()).collect();
    assert_eq!(names, ["boot", "vendor"]);
    assert_eq!(plan.total_size, 8);
}

#[test]
fn scan_plan_ignores_directories_disguised_as_images() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("boot.img")).unwrap();
    assert!(
        scan_folder_checked(dir.path().to_str().unwrap())
            .unwrap()
            .entries
            .is_empty()
    );
}
