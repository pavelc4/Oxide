use super::*;

#[test]
fn test_error_message_format() {
    let err = OxideError::new("list_devices", "failed to list");
    assert_eq!(err.to_string(), "list_devices:  (failed to list)");
}

#[test]
fn test_detailed_format() {
    let err = OxideError::with_detail("get_info", "device offline", "no response");
    assert_eq!(err.to_string(), "get_info: device offline (no response)");
}

#[test]
fn test_config_error() {
    let err = OxideError::Config("file not found".into());
    assert_eq!(
        err.to_string(),
        "config: failed to load config (file not found)"
    );
}

#[test]
fn test_adb_error() {
    let err = OxideError::Adb("connection refused".into());
    assert_eq!(err.to_string(), "adb: connection refused");
}

#[test]
fn test_fastboot_error() {
    let err = OxideError::Fastboot("no devices".into());
    assert_eq!(err.to_string(), "fastboot: no devices");
}

#[test]
fn test_network_error() {
    let err = OxideError::Network("DNS failed".into());
    assert_eq!(err.to_string(), "network: DNS failed");
}

#[test]
fn test_io_conversion() {
    let io_err = std::io::Error::new(std::io::ErrorKind::NotFound, "file not found");
    let err: OxideError = io_err.into();
    assert!(matches!(err, OxideError::Io(_)));
}

#[test]
fn test_serde_conversion() {
    let serde_err = serde_json::from_str::<String>("invalid json").unwrap_err();
    let err: OxideError = serde_err.into();
    assert!(matches!(err, OxideError::Serialize(_)));
}
