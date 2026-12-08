use super::*;

#[test]
fn test_audit_entry_serialization() {
    // ponytail: global static + parallel tests = tests can't assert
    // record/clear state reliably. Only test serialization here.
    let e = AuditEntry {
        timestamp: "now".into(),
        operation: "test_op".into(),
        serial: Some("abc".into()),
        details: "test details".into(),
    };
    let json = serde_json::to_string(&e).unwrap();
    let back: AuditEntry = serde_json::from_str(&json).unwrap();
    assert_eq!(back.operation, "test_op");
}

#[test]
fn test_entry_serialize() {
    let e = AuditEntry {
        timestamp: "2024-01-01T00:00:00Z".into(),
        operation: "flash".into(),
        serial: Some("abc".into()),
        details: "flashed boot.img".into(),
    };
    let json = serde_json::to_string(&e).unwrap();
    let back: AuditEntry = serde_json::from_str(&json).unwrap();
    assert_eq!(back.operation, "flash");
}

#[test]
fn native_audit_is_opt_in_bounded_persistent_and_clearable() {
    let dir = tempfile::tempdir().unwrap();
    let mut log = AuditLog::for_native(dir.path(), false);
    let entry = AuditEntry {
        timestamp: "1".into(),
        operation: "fixture".into(),
        serial: None,
        details: "Succeeded".into(),
    };
    log.append(entry.clone()).unwrap();
    assert!(!dir.path().join("audit.jsonl").exists());
    log.set_recording(true);
    log.max_entries = 2;
    for index in 0..3 {
        log.append(AuditEntry {
            timestamp: index.to_string(),
            ..entry.clone()
        })
        .unwrap();
    }
    let mut reopened = AuditLog::for_native(dir.path(), false);
    let entries = reopened.read_entries().unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].timestamp, "1");
    reopened.clear_checked().unwrap();
    assert!(reopened.read_entries().unwrap().is_empty());
}

#[test]
fn malformed_audit_history_is_not_destroyed_by_append() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("audit.jsonl");
    std::fs::write(&path, "not JSON").unwrap();
    let mut log = AuditLog::for_native(dir.path(), true);
    assert!(
        log.append(AuditEntry {
            timestamp: "1".into(),
            operation: "fixture".into(),
            serial: None,
            details: "Succeeded".into()
        })
        .is_err()
    );
    assert_eq!(std::fs::read_to_string(path).unwrap(), "not JSON");
}
