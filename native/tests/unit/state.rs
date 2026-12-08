use super::*;

fn device(serial: &str) -> DeviceSummary {
    DeviceSummary {
        serial: serial.into(),
        mode: DeviceMode::Adb,
        state: DeviceState::Device,
        model: None,
        sdk: None,
        battery: None,
    }
}

fn state() -> AppState {
    let mut state = AppState {
        devices: vec![device("a"), device("b")],
        ..AppState::default()
    };
    state.select(Some("a".into()));
    state
}

#[test]
fn repaint_cannot_duplicate_an_in_flight_request() {
    let mut state = state();
    assert!(state.request(Command::Info).is_some());
    assert!(state.request(Command::Info).is_none());
    assert!(state.request(Command::Performance).is_some());
}

#[test]
fn late_result_does_not_overwrite_new_device_or_clear_new_request() {
    let mut state = state();
    let (old, _) = state.request(Command::Info).unwrap();
    state.select(Some("b".into()));
    let (new, _) = state.request(Command::Info).unwrap();
    assert!(!state.apply(Event {
        stamp: old,
        result: Err("old device disconnected".into())
    }));
    assert!(state.error.is_none());
    assert!(state.busy(Kind::Info));
    assert!(state.apply(Event {
        stamp: new,
        result: Err("new request error".into())
    }));
    assert_eq!(state.error.as_deref(), Some("new request error"));
    assert!(!state.busy(Kind::Info));
}

#[test]
fn missing_device_does_not_start_work() {
    let mut state = AppState::default();
    assert!(state.request(Command::Info).is_none());
    assert!(!state.busy(Kind::Info));
    assert!(state.error.is_some());
}

#[test]
fn disconnect_clears_device_scoped_state() {
    let mut state = state();
    state.history.push_back((25.0, 50.0));
    let (stamp, _) = state.request(Command::Devices).unwrap();
    state.apply(Event {
        stamp,
        result: Ok(Payload::Devices(vec![])),
    });
    assert!(state.selected.is_none());
    assert!(state.history.is_empty());
}

#[test]
fn unauthorized_device_is_visible_but_not_selected_for_commands() {
    let mut state = AppState::default();
    let (stamp, _) = state.request(Command::Devices).unwrap();
    let mut unauthorized = device("locked");
    unauthorized.state = DeviceState::Unauthorized;
    state.apply(Event {
        stamp,
        result: Ok(Payload::Devices(vec![unauthorized])),
    });
    assert_eq!(state.devices.len(), 1);
    assert!(state.selected.is_none());
}

#[test]
fn duplicate_completion_is_ignored() {
    let mut state = state();
    let (stamp, _) = state.request(Command::Info).unwrap();
    assert!(state.apply(Event {
        stamp: stamp.clone(),
        result: Err("first".into())
    }));
    assert!(!state.apply(Event {
        stamp,
        result: Err("duplicate".into())
    }));
    assert_eq!(state.error.as_deref(), Some("first"));
}

#[test]
fn new_filter_and_device_selection_reject_old_package_results() {
    let mut state = state();
    let (old, _) = state
        .request(Command::Packages(crate::jobs::PackageFilter::All))
        .unwrap();
    state.invalidate(Kind::Packages);
    let (new, _) = state
        .request(Command::Packages(crate::jobs::PackageFilter::System))
        .unwrap();
    assert!(!state.apply(Event {
        stamp: old,
        result: Ok(Payload::Packages(vec!["stale".into()]))
    }));
    assert!(state.apply(Event {
        stamp: new,
        result: Ok(Payload::Packages(vec!["com.fixture".into()]))
    }));
    state.select(Some("b".into()));
    assert!(state.packages.is_empty());
    assert!(state.package_info.is_none());
}

#[test]
fn late_directory_result_cannot_replace_new_folder_or_device() {
    let mut state = state();
    let (old, _) = state.request(Command::Files("/sdcard".into())).unwrap();
    state.invalidate(Kind::Files);
    let (new, _) = state
        .request(Command::Files("/sdcard/Download".into()))
        .unwrap();
    assert!(!state.apply(Event {
        stamp: old,
        result: Ok(Payload::Files {
            path: "/sdcard".into(),
            entries: vec![]
        })
    }));
    assert!(state.apply(Event {
        stamp: new,
        result: Ok(Payload::Files {
            path: "/sdcard/Download".into(),
            entries: vec![]
        })
    }));
    assert_eq!(state.files_path.as_deref(), Some("/sdcard/Download"));
    state.select(Some("b".into()));
    assert!(state.files_path.is_none());
}

#[test]
fn log_polling_replaces_tail_without_duplicate_or_unbounded_history() {
    let mut state = state();
    let entry = crate::device::shell::logcat::parse_logcat_line(
        "07-18 14:30:03.000 1 2 I Fixture: message",
    )
    .unwrap();
    for _ in 0..2 {
        let (stamp, _) = state.request(Command::Logs).unwrap();
        state.apply(Event {
            stamp,
            result: Ok(Payload::Logs(vec![entry.clone(); 600])),
        });
        assert_eq!(state.logs.len(), 500);
    }
    let (stamp, _) = state.request(Command::Logs).unwrap();
    state.invalidate(Kind::Logs);
    state.logs.clear();
    assert!(!state.apply(Event {
        stamp,
        result: Ok(Payload::Logs(vec![entry]))
    }));
    assert!(state.logs.is_empty());
}
