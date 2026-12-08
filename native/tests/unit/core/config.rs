use super::*;

#[test]
fn test_default_config() {
    let cfg = AppConfig::default();
    assert!(cfg.adb_path.is_none());
    assert!(cfg.fastboot_path.is_none());
    assert!(cfg.theme.is_none());
    assert!(!cfg.audit_enabled);
    assert_eq!(cfg.appearance.corners, Corners::Medium);
    assert_eq!(cfg.appearance.seed, "#000000");
}

#[test]
fn test_roundtrip() {
    let cfg = AppConfig {
        adb_path: Some("/usr/bin/adb".into()),
        fastboot_path: None,
        theme: Some("dark".into()),
        audit_enabled: true,
        setup_completed: false,
        ..AppConfig::default()
    };

    let json = serde_json::to_string_pretty(&cfg).unwrap();
    let deserialized: AppConfig = serde_json::from_str(&json).unwrap();

    assert_eq!(deserialized.adb_path, Some("/usr/bin/adb".into()));
    assert!(deserialized.fastboot_path.is_none());
    assert_eq!(deserialized.theme, Some("dark".into()));
    assert!(deserialized.audit_enabled);
}

#[test]
fn test_data_dir_returns_something() {
    assert!(AppConfig::data_dir().is_some());
}

#[test]
fn test_load_returns_default_when_no_file() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = AppConfig::load_from(&dir.path().join("missing.json")).unwrap();
    assert!(!cfg.setup_completed);
    assert!(!cfg.audit_enabled);
}

#[test]
fn test_invalid_config_is_not_silently_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    std::fs::write(&path, "not JSON").unwrap();
    assert!(AppConfig::load_from(&path).is_err());
    assert_eq!(std::fs::read_to_string(path).unwrap(), "not JSON");
}

#[test]
fn old_config_remains_compatible_and_atomic_save_preserves_paths() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.json");
    std::fs::write(
        &path,
        r#"{"adb_path":"/custom/adb","theme":"dark","audit_enabled":false,"setup_completed":true}"#,
    )
    .unwrap();
    let mut cfg = AppConfig::load_from(&path).unwrap();
    cfg.appearance.corners = Corners::Compact;
    cfg.save_to(&path).unwrap();
    let saved = AppConfig::load_from(&path).unwrap();
    assert_eq!(saved.adb_path.as_deref(), Some("/custom/adb"));
    assert!(saved.setup_completed);
    assert_eq!(saved.appearance.corners, Corners::Compact);
    cfg.appearance.seed = "not-a-color".into();
    assert!(cfg.save_to(&path).is_err());
    assert_eq!(AppConfig::load_from(&path).unwrap(), saved);
}
