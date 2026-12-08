use super::*;

#[test]
fn test_parse_pm_output() {
    let output = "package:com.example.app\npackage:com.android.chrome\npackage:com.google.gms\n";
    let pkgs = parse_pm_output(output);
    assert_eq!(pkgs.len(), 3);
    assert_eq!(pkgs[0], "com.example.app");
    assert_eq!(pkgs[1], "com.android.chrome");
}

#[test]
fn test_parse_pm_output_empty() {
    let pkgs = parse_pm_output("");
    assert!(pkgs.is_empty());
}

#[test]
fn test_parse_pm_output_no_prefix() {
    let pkgs = parse_pm_output("some random output\npackage:valid\n");
    assert_eq!(pkgs.len(), 1);
    assert_eq!(pkgs[0], "valid");
}

#[test]
fn test_parse_dumpsys_package() {
    let dumpsys = "
Packages:
  Package [com.whatsapp] (123456):
    versionCode=241578 minSdk=21 targetSdk=34
    versionName=2.24.15.78
    dataDir=/data/user/0/com.whatsapp
    pkgFlags=[ HAS_CODE ALLOW_CLEAR_USER_DATA ]
    firstInstallTime=2024-01-10 12:00:00
    lastUpdateTime=2024-05-15 08:30:00
";
    let path = "package:/data/app/~~hash/com.whatsapp-1/base.apk\n";
    let info = parse_dumpsys_package("com.whatsapp", path, dumpsys);

    assert_eq!(info.package_name, "com.whatsapp");
    assert_eq!(info.version_name.unwrap(), "2.24.15.78");
    assert_eq!(info.version_code.unwrap(), 241578);
    assert_eq!(
        info.apk_path.unwrap(),
        "/data/app/~~hash/com.whatsapp-1/base.apk"
    );
    assert_eq!(info.data_dir.unwrap(), "/data/user/0/com.whatsapp");
    assert!(!info.is_system_app);
    assert!(info.is_enabled);
}

#[test]
fn test_resolve_local_apk_path_nonexistent() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("missing.apk");
    assert_eq!(resolve_local_apk_path(missing.to_str().unwrap()), missing);
}

#[test]
fn explicit_apk_file_never_installs_siblings_or_substitutes_a_folder() {
    let temp = tempfile::tempdir().unwrap();
    let chosen = temp.path().join("chosen.apk");
    std::fs::write(&chosen, b"fixture").unwrap();
    std::fs::write(temp.path().join("unrelated.apk"), b"fixture").unwrap();
    std::fs::create_dir(temp.path().join("chosen")).unwrap();
    let resolved = resolve_local_apk_path(chosen.to_str().unwrap());
    assert_eq!(resolved, chosen);
    assert_eq!(apk_files(&resolved).unwrap(), [chosen]);
}

#[test]
fn split_folder_selection_uses_actual_files_and_rejects_empty_input() {
    let temp = tempfile::tempdir().unwrap();
    assert!(apk_files(temp.path()).is_err());
    let base = temp.path().join("base.apk");
    let split = temp.path().join("split_config.apk");
    std::fs::write(&split, b"fixture").unwrap();
    std::fs::write(&base, b"fixture").unwrap();
    std::fs::write(temp.path().join("notes.txt"), b"fixture").unwrap();
    std::fs::create_dir(temp.path().join("not-a-file.apk")).unwrap();
    assert_eq!(apk_files(temp.path()).unwrap(), [base, split]);
    assert!(apk_files(&temp.path().join("notes.txt")).is_err());
}

#[test]
fn installation_output_must_confirm_session_and_success() {
    assert_eq!(
        install_session("Success: created install session [42]\n").unwrap(),
        42
    );
    for output in ["Failure [42]", "Success: created install session [x]", ""] {
        assert!(install_session(output).is_err());
    }
    assert!(install_success("Failure [INSTALL_FAILED_INVALID_APK]").is_err());
    assert!(install_success("Success\n").is_ok());
}

#[test]
fn invalid_package_actions_are_rejected_without_contacting_adb() {
    let mut device = ADBServerDevice::new("fixture".into(), None);
    assert!(get_package_info(&mut device, "bad; reboot").is_err());
    assert!(start_package_app(&mut device, "bad; reboot").is_err());
    assert!(force_stop_package(&mut device, "bad; reboot").is_err());
    assert!(enable_package(&mut device, "bad; reboot").is_err());
    assert!(disable_package(&mut device, "bad; reboot").is_err());
    assert!(clear_package(&mut device, "bad; reboot").is_err());
    assert!(uninstall_package(&mut device, "bad; reboot", None).is_err());
    assert!(pull_package_apk(&mut device, "bad; reboot", "/not-used").is_err());
}
