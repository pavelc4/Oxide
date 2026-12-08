use super::*;

#[test]
fn test_check_status_returns() {
    let s = status_from_config(false, None);
    assert!(!s.adb_available);
    assert!(!s.completed);
    assert!(!s.config_exists);
}

#[test]
fn test_completed_setup_status() {
    let config = AppConfig {
        setup_completed: true,
        ..AppConfig::default()
    };
    let s = status_from_config(true, Some(config));
    assert!(s.adb_available);
    assert!(s.completed);
    assert!(s.config_exists);
}
