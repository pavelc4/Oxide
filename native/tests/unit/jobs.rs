use super::execution::{device_state, execute};
use super::*;

fn stamp(id: u64) -> Stamp {
    Stamp {
        id,
        generation: 3,
        serial: None,
        kind: Kind::Devices,
    }
}

#[test]
fn states_do_not_turn_unauthorized_devices_into_online_devices() {
    assert_eq!(device_state("unauthorized"), DeviceState::Unauthorized);
    assert_eq!(device_state("offline"), DeviceState::Offline);
    assert_eq!(device_state("device"), DeviceState::Device);
    assert_eq!(device_state("unexpected"), DeviceState::Unknown);
}

#[test]
fn missing_device_is_rejected_before_work_is_started() {
    let jobs = Jobs::new(|| {}).unwrap();
    assert!(jobs.submit(stamp(1), Command::Info).is_err());
    assert!(!jobs.is_running());
}

#[test]
fn admission_is_bounded_instead_of_queueing_unlimited_work() {
    let jobs = Jobs::new(|| {}).unwrap();
    let permits = jobs.slots.clone().try_acquire_many_owned(8).unwrap();
    assert!(
        jobs.spawn(stamp(1), || Ok(Payload::Message("done".into())))
            .is_err()
    );
    drop(permits);
    assert!(!jobs.is_running());
}

#[test]
fn invalid_wireless_address_returns_error_without_touching_adb() {
    assert!(execute(Command::WirelessConnect("not-an-address".into()), None).is_err());
    assert!(execute(Command::WirelessTcpip(0), Some("unit-test")).is_err());
}

#[test]
fn text_export_never_silently_overwrites_an_existing_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("shell.txt").to_string_lossy().into_owned();
    assert!(
        execute(
            Command::ExportText {
                path: path.clone(),
                contents: "first".into()
            },
            None
        )
        .is_ok()
    );
    assert!(
        execute(
            Command::ExportText {
                path: path.clone(),
                contents: "second".into()
            },
            None
        )
        .is_err()
    );
    assert_eq!(std::fs::read_to_string(path).unwrap(), "first");
}

#[test]
fn process_termination_refuses_init_before_contacting_adb() {
    for pid in [0, 1] {
        assert!(
            execute(
                Command::TerminateProcess {
                    pid,
                    name: "init".into()
                },
                Some("fixture")
            )
            .is_err()
        );
    }
}

#[test]
fn audit_records_operation_outcomes_without_command_text_or_output() {
    let dir = tempfile::tempdir().unwrap();
    let audit = Mutex::new(Some(crate::audit::log::AuditLog::for_native(
        dir.path(),
        true,
    )));
    assert!(
        execute_audited(
            Command::WirelessConnect("secret-not-an-address".into()),
            None,
            &audit
        )
        .is_err()
    );
    let Payload::Audit(entries) = execute_audited(Command::Audit, None, &audit).unwrap() else {
        panic!("expected audit");
    };
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].details, "Failed");
    assert!(!serde_json::to_string(&entries).unwrap().contains("secret"));
    let Payload::Audit(entries) = execute_audited(Command::ClearAudit, None, &audit).unwrap()
    else {
        panic!("expected audit");
    };
    assert!(entries.is_empty());
}

#[test]
fn worker_preserves_request_identity_and_wakes_ui() {
    let (wake_tx, wake_rx) = mpsc::channel();
    let jobs = Jobs::new(move || {
        let _ = wake_tx.send(());
    })
    .unwrap();
    jobs.spawn(stamp(7), || Ok(Payload::Message("done".into())))
        .unwrap();
    wake_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    let event = jobs.drain().next().unwrap();
    assert_eq!(event.stamp, stamp(7));
    assert!(matches!(event.result, Ok(Payload::Message(message)) if message == "done"));
}

#[test]
fn a_slow_operation_does_not_serialize_all_other_work() {
    let (release_tx, release_rx) = mpsc::channel();
    let (wake_tx, wake_rx) = mpsc::channel();
    let jobs = Jobs::new(move || {
        let _ = wake_tx.send(());
    })
    .unwrap();
    jobs.spawn(stamp(1), move || {
        release_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        Ok(Payload::Message("slow".into()))
    })
    .unwrap();
    jobs.spawn(stamp(2), || Ok(Payload::Message("discovery".into())))
        .unwrap();
    wake_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(jobs.drain().next().unwrap().stamp.id, 2);
    release_tx.send(()).unwrap();
    wake_rx.recv_timeout(Duration::from_secs(5)).unwrap();
}

#[test]
fn failed_worker_still_delivers_an_error_result() {
    let (wake_tx, wake_rx) = mpsc::channel();
    let jobs = Jobs::new(move || {
        let _ = wake_tx.send(());
    })
    .unwrap();
    jobs.spawn(stamp(1), || panic!("test worker failure"))
        .unwrap();
    wake_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(
        jobs.drain()
            .next()
            .unwrap()
            .result
            .unwrap_err()
            .contains("worker failed")
    );
}
