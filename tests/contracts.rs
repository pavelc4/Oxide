use oxide_native::{
    fastboot::plan::scan_folder_checked,
    jobs::{Command, Kind, PackageFilter},
    ui::Page,
};

#[test]
fn public_navigation_and_job_contracts_stay_aligned() {
    assert_eq!(Page::ALL.len(), 9);
    assert_eq!(Page::Devices.title(), "Devices");
    assert_eq!(Page::Settings.glyph(), '\u{e8b8}');

    assert_eq!(PackageFilter::All.flag(), None);
    assert_eq!(PackageFilter::User.flag(), Some("-3"));
    assert_eq!(Command::Devices.kind(), Kind::Devices);
    assert!(!Command::Devices.requires_device());
    assert!(Command::Info.requires_device());
}

#[test]
fn flash_plan_contract_rejects_missing_folders_without_device_access() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("does-not-exist");
    assert!(scan_folder_checked(missing.to_str().unwrap()).is_err());
}
