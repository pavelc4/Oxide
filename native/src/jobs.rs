use std::sync::{Arc, mpsc};
use std::time::Duration;

use crate::device::{core::info, perf::monitor, types::*};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Devices,
    Info,
    Performance,
    Wireless,
    Shell,
    Export,
}

#[derive(Debug, Clone)]
pub enum Command {
    Devices,
    Info,
    Performance,
    WirelessConnect(String),
    WirelessDisconnect(String),
    WirelessTcpip(u16),
    Shell(String),
    ExportText { path: String, contents: String },
}

impl Command {
    pub fn kind(&self) -> Kind {
        match self {
            Self::Devices => Kind::Devices,
            Self::Info => Kind::Info,
            Self::Performance => Kind::Performance,
            Self::Shell(_) => Kind::Shell,
            Self::ExportText { .. } => Kind::Export,
            Self::WirelessConnect(_) | Self::WirelessDisconnect(_) | Self::WirelessTcpip(_) => {
                Kind::Wireless
            }
        }
    }

    pub fn requires_device(&self) -> bool {
        matches!(
            self,
            Self::Info | Self::Performance | Self::WirelessTcpip(_) | Self::Shell(_)
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stamp {
    pub id: u64,
    pub generation: u64,
    pub serial: Option<String>,
    pub kind: Kind,
}

#[derive(Debug)]
pub enum Payload {
    Devices(Vec<DeviceSummary>),
    Info(Box<DeviceInfo>),
    Performance(monitor::PerfSnapshot),
    Message(String),
    Shell { command: String, output: String },
}

#[derive(Debug)]
pub struct Event {
    pub stamp: Stamp,
    pub result: Result<Payload, String>,
}

pub struct Jobs {
    runtime: Option<tokio::runtime::Runtime>,
    sender: mpsc::Sender<Event>,
    receiver: mpsc::Receiver<Event>,
    slots: Arc<tokio::sync::Semaphore>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

impl Jobs {
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Result<Self, std::io::Error> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .max_blocking_threads(4)
            .thread_name("oxide-device")
            .enable_all()
            .build()?;
        let (sender, receiver) = mpsc::channel();
        Ok(Self {
            runtime: Some(runtime),
            sender,
            receiver,
            slots: Arc::new(tokio::sync::Semaphore::new(8)),
            wake: Arc::new(wake),
        })
    }

    pub fn submit(&self, stamp: Stamp, command: Command) -> Result<(), String> {
        if command.requires_device() && stamp.serial.as_deref().is_none_or(str::is_empty) {
            return Err("Select a connected device first.".into());
        }
        let serial = stamp.serial.clone();
        self.spawn(stamp, move || execute(command, serial.as_deref()))
    }

    fn spawn(
        &self,
        stamp: Stamp,
        work: impl FnOnce() -> Result<Payload, String> + Send + 'static,
    ) -> Result<(), String> {
        let permit =
            self.slots.clone().try_acquire_owned().map_err(|_| {
                "Device workers are busy. Wait for an operation to finish.".to_owned()
            })?;
        let sender = self.sender.clone();
        let wake = self.wake.clone();
        self.runtime
            .as_ref()
            .ok_or("Device workers have stopped.")?
            .spawn(async move {
                let result = tokio::task::spawn_blocking(work)
                    .await
                    .unwrap_or_else(|error| Err(format!("Device worker failed: {error}")));
                let _ = sender.send(Event { stamp, result });
                drop(permit);
                wake();
            });
        Ok(())
    }

    pub fn drain(&self) -> impl Iterator<Item = Event> + '_ {
        self.receiver.try_iter()
    }

    pub fn is_running(&self) -> bool {
        self.slots.available_permits() != 8
    }
}

impl Drop for Jobs {
    fn drop(&mut self) {
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_timeout(Duration::from_millis(250));
        }
    }
}

fn execute(command: Command, serial: Option<&str>) -> Result<Payload, String> {
    use crate::device::{net::wireless, state::connect_serial};
    match command {
        Command::Shell(command) => {
            if command.trim().is_empty() {
                return Err("Enter a shell command first.".into());
            }
            let output = crate::device::shell::logcat::shell_cmd(
                &mut connect_serial(serial.ok_or("No device selected.")?),
                &command,
            )?;
            Ok(Payload::Shell { command, output })
        }
        Command::ExportText { path, contents } => {
            use std::io::Write;
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
                .map_err(|e| format!("Cannot export {path}: {e}"))?;
            file.write_all(contents.as_bytes())
                .map_err(|e| format!("Cannot write {path}: {e}"))?;
            Ok(Payload::Message(format!("Exported to {path}.")))
        }
        Command::Devices => crate::device::core::list::list_adb_checked().map(|devices| {
            Payload::Devices(
                devices
                    .into_iter()
                    .map(|device| DeviceSummary {
                        serial: device.identifier,
                        mode: DeviceMode::Adb,
                        state: device_state(&device.state.to_string()),
                        model: None,
                        sdk: None,
                        battery: None,
                    })
                    .collect(),
            )
        }),
        Command::Info => Ok(Payload::Info(Box::new(info::get_info(
            &mut connect_serial(serial.ok_or("No device selected.")?),
        )))),
        Command::Performance => Ok(Payload::Performance(monitor::get_snapshot(
            &mut connect_serial(serial.ok_or("No device selected.")?),
        ))),
        Command::WirelessConnect(host) => {
            wireless::connect_device(&host)?;
            Ok(Payload::Message(format!("Connected to {host}.")))
        }
        Command::WirelessDisconnect(host) => {
            wireless::disconnect_device(&host)?;
            Ok(Payload::Message(format!("Disconnected from {host}.")))
        }
        Command::WirelessTcpip(port) => {
            if port == 0 {
                return Err("ADB TCP/IP port must be between 1 and 65535.".into());
            }
            wireless::enable_tcpip(
                &mut connect_serial(serial.ok_or("No device selected.")?),
                port,
            )?;
            Ok(Payload::Message(format!(
                "ADB TCP/IP enabled on port {port}."
            )))
        }
    }
}

fn device_state(state: &str) -> DeviceState {
    match state {
        "device" => DeviceState::Device,
        "recovery" => DeviceState::Recovery,
        "sideload" => DeviceState::Sideload,
        "offline" => DeviceState::Offline,
        "unauthorized" => DeviceState::Unauthorized,
        "bootloader" => DeviceState::Bootloader,
        _ => DeviceState::Unknown,
    }
}

#[cfg(test)]
mod tests {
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
}
