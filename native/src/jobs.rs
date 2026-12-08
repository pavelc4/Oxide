use std::sync::{Arc, Mutex, mpsc};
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
    Packages,
    PackageInfo,
    PackageWork,
    Transfer,
    Files,
    FileWork,
    Processes,
    ProcessWork,
    Logs,
    Config,
    Audit,
    FastbootDevices,
    FastbootVars,
    FlashPlan,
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
    ExportText {
        path: String,
        contents: String,
    },
    Packages(PackageFilter),
    PackageInfo(String),
    PackageWork {
        action: PackageAction,
        packages: Vec<String>,
    },
    InstallApk(String),
    ExportApk {
        package: String,
        destination: String,
    },
    Files(String),
    FileWork(FileAction),
    Pull {
        remote: String,
        local: String,
    },
    Push {
        local: String,
        remote: String,
    },
    Processes,
    TerminateProcess {
        pid: u32,
        name: String,
    },
    Logs,
    LoadConfig,
    SaveConfig(crate::core::config::AppConfig),
    Audit,
    ClearAudit,
    FastbootDevices,
    FastbootVars(String),
    ScanFlashPlan(String),
}

#[derive(Debug, Clone)]
pub enum FileAction {
    CreateDir(String),
    Rename { source: String, destination: String },
    Delete(Vec<String>),
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum PackageFilter {
    #[default]
    All,
    User,
    System,
    Enabled,
    Disabled,
}

impl PackageFilter {
    pub fn flag(self) -> Option<&'static str> {
        match self {
            Self::All => None,
            Self::User => Some("-3"),
            Self::System => Some("-s"),
            Self::Enabled => Some("-e"),
            Self::Disabled => Some("-d"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageAction {
    Launch,
    Stop,
    Enable,
    Disable,
    Clear,
    Uninstall,
}

impl Command {
    pub fn kind(&self) -> Kind {
        match self {
            Self::Devices => Kind::Devices,
            Self::Info => Kind::Info,
            Self::Performance => Kind::Performance,
            Self::Shell(_) => Kind::Shell,
            Self::ExportText { .. } => Kind::Export,
            Self::Packages(_) => Kind::Packages,
            Self::PackageInfo(_) => Kind::PackageInfo,
            Self::PackageWork { .. } => Kind::PackageWork,
            Self::InstallApk(_) | Self::ExportApk { .. } => Kind::Transfer,
            Self::Files(_) => Kind::Files,
            Self::FileWork(_) => Kind::FileWork,
            Self::Pull { .. } | Self::Push { .. } => Kind::Transfer,
            Self::Processes => Kind::Processes,
            Self::TerminateProcess { .. } => Kind::ProcessWork,
            Self::Logs => Kind::Logs,
            Self::LoadConfig | Self::SaveConfig(_) => Kind::Config,
            Self::Audit | Self::ClearAudit => Kind::Audit,
            Self::FastbootDevices => Kind::FastbootDevices,
            Self::FastbootVars(_) => Kind::FastbootVars,
            Self::ScanFlashPlan(_) => Kind::FlashPlan,
            Self::WirelessConnect(_) | Self::WirelessDisconnect(_) | Self::WirelessTcpip(_) => {
                Kind::Wireless
            }
        }
    }

    pub fn requires_device(&self) -> bool {
        !matches!(
            self,
            Self::Devices
                | Self::WirelessConnect(_)
                | Self::WirelessDisconnect(_)
                | Self::ExportText { .. }
                | Self::LoadConfig
                | Self::SaveConfig(_)
                | Self::Audit
                | Self::ClearAudit
                | Self::FastbootDevices
                | Self::FastbootVars(_)
                | Self::ScanFlashPlan(_)
        )
    }

    fn audit_operation(&self) -> Option<&'static str> {
        match self {
            Self::Shell(_) => Some("shell"),
            Self::PackageWork { .. } => Some("package_action"),
            Self::InstallApk(_) => Some("apk_install"),
            Self::ExportApk { .. } => Some("apk_export"),
            Self::FileWork(_) => Some("file_action"),
            Self::Push { .. } => Some("file_upload"),
            Self::Pull { .. } => Some("file_download"),
            Self::TerminateProcess { .. } => Some("process_terminate"),
            Self::WirelessConnect(_) | Self::WirelessDisconnect(_) | Self::WirelessTcpip(_) => {
                Some("wireless_change")
            }
            _ => None,
        }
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
    Shell {
        command: String,
        output: String,
    },
    Packages(Vec<String>),
    PackageInfo(Box<crate::device::app::manager::PackageInfo>),
    Files {
        path: String,
        entries: Vec<crate::device::file::explorer::FileEntry>,
    },
    Processes(Vec<monitor::ProcessItem>),
    Logs(Vec<crate::device::shell::logcat::LogEntry>),
    Config(crate::core::config::AppConfig),
    Audit(Vec<crate::audit::log::AuditEntry>),
    FastbootDevices(Vec<crate::fastboot::flasher::FastbootDevice>),
    FastbootVars {
        serial: String,
        vars: std::collections::BTreeMap<String, String>,
    },
    FlashPlan(crate::fastboot::plan::FlashPlan),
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
    audit: Arc<Mutex<Option<crate::audit::log::AuditLog>>>,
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
            audit: Arc::new(Mutex::new(None)),
        })
    }

    pub fn submit(&self, stamp: Stamp, command: Command) -> Result<(), String> {
        if command.requires_device() && stamp.serial.as_deref().is_none_or(str::is_empty) {
            return Err("Select a connected device first.".into());
        }
        let serial = stamp.serial.clone();
        let audit = self.audit.clone();
        if matches!(command, Command::FastbootDevices | Command::FastbootVars(_)) {
            let handle = self
                .runtime
                .as_ref()
                .ok_or("Device workers have stopped.")?
                .handle()
                .clone();
            return self.spawn(stamp, move || handle.block_on(async move {
                let result = tokio::time::timeout(Duration::from_secs(10), async {
                    match command {
                        Command::FastbootDevices => crate::fastboot::flasher::list_devices_checked().await.map(Payload::FastbootDevices),
                        Command::FastbootVars(serial) => { let vars = crate::fastboot::flasher::get_all_vars(&serial).await?; Ok(Payload::FastbootVars { serial, vars: vars.into_iter().collect() }) }
                        _ => Err("Unsupported Fastboot read request.".into()),
                    }
                }).await;
                result.unwrap_or_else(|_| Err("Fastboot read timed out after 10 seconds. Check USB permissions and the device state.".into()))
            }));
        }
        self.spawn(stamp, move || {
            execute_audited(command, serial.as_deref(), &audit)
        })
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

fn execute_audited(
    command: Command,
    serial: Option<&str>,
    audit: &Mutex<Option<crate::audit::log::AuditLog>>,
) -> Result<Payload, String> {
    use crate::{
        audit::log::{AuditEntry, AuditLog},
        core::config::AppConfig,
    };
    if matches!(command, Command::Audit | Command::ClearAudit) {
        let mut guard = audit.lock().map_err(|_| "Audit storage lock failed.")?;
        let log = guard
            .as_mut()
            .ok_or("Load configuration before reading audit history.")?;
        if matches!(command, Command::ClearAudit) {
            log.clear_checked()?;
        }
        return log.read_entries().map(Payload::Audit);
    }
    let operation = command.audit_operation();
    let result = execute(command, serial);
    if let Ok(Payload::Config(config)) = &result {
        let mut guard = audit.lock().map_err(|_| "Audit storage lock failed.")?;
        if let Some(log) = guard.as_mut() {
            log.set_recording(config.audit_enabled);
        } else {
            let path = AppConfig::data_dir().ok_or("Cannot determine audit data directory.")?;
            *guard = Some(AuditLog::for_native(&path, config.audit_enabled));
        }
    }
    if let Some(operation) = operation {
        let mut guard = audit
            .lock()
            .map_err(|_| "Operation completed, but audit storage lock failed.")?;
        if let Some(log) = guard.as_mut() {
            let entry = AuditEntry {
                timestamp: std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_err(|e| e.to_string())?
                    .as_secs()
                    .to_string(),
                operation: operation.into(),
                serial: serial.map(str::to_owned),
                details: if result.is_ok() {
                    "Succeeded"
                } else {
                    "Failed"
                }
                .into(),
            };
            if let Err(error) = log.append(entry) {
                return Err(match result {
                    Ok(_) => format!("Operation succeeded, but audit recording failed: {error}"),
                    Err(operation) => format!("{operation}\nAudit recording also failed: {error}"),
                });
            }
        }
    }
    result
}

fn execute(command: Command, serial: Option<&str>) -> Result<Payload, String> {
    use crate::device::{net::wireless, state::connect_serial};
    match command {
        Command::FastbootDevices | Command::FastbootVars(_) => {
            Err("Fastboot reads require the device worker runtime.".into())
        }
        Command::ScanFlashPlan(folder) => {
            crate::fastboot::plan::scan_folder_checked(&folder).map(Payload::FlashPlan)
        }
        Command::Audit | Command::ClearAudit => Err("Audit storage is not initialized.".into()),
        Command::LoadConfig => crate::core::config::AppConfig::load()
            .map(Payload::Config)
            .map_err(|e| e.to_string()),
        Command::SaveConfig(config) => {
            config.save().map_err(|e| e.to_string())?;
            Ok(Payload::Config(config))
        }
        Command::Logs => crate::device::shell::logcat::recent_logs(&mut connect_serial(
            serial.ok_or("No device selected.")?,
        ))
        .map(Payload::Logs),
        Command::Processes => monitor::list_processes_checked(&mut connect_serial(
            serial.ok_or("No device selected.")?,
        ))
        .map(Payload::Processes),
        Command::TerminateProcess { pid, name } => {
            if pid <= 1 {
                return Err("Refusing to terminate PID 0 or init.".into());
            }
            let mut device = connect_serial(serial.ok_or("No device selected.")?);
            if !monitor::list_processes_checked(&mut device)?
                .iter()
                .any(|process| process.pid == pid && process.name == name)
            {
                return Err(
                    "The process exited or its PID was reused. Refresh and select it again.".into(),
                );
            }
            crate::device::shell::logcat::shell_cmd(&mut device, &format!("kill -15 {pid}"))?;
            Ok(Payload::Message(format!(
                "Sent SIGTERM to {name} ({pid}). Refresh the process list to verify it exited."
            )))
        }
        Command::Files(path) => {
            let entries = crate::device::file::explorer::list_files_checked(
                &mut connect_serial(serial.ok_or("No device selected.")?),
                &path,
            )?;
            Ok(Payload::Files { path, entries })
        }
        Command::FileWork(action) => {
            use crate::device::{file::explorer, shell::arguments};
            let mut device = connect_serial(serial.ok_or("No device selected.")?);
            match action {
                FileAction::CreateDir(path) => explorer::create_dir(&mut device, &path)?,
                FileAction::Rename {
                    source,
                    destination,
                } => explorer::rename(&mut device, &source, &destination)?,
                FileAction::Delete(paths) => {
                    if paths.is_empty() {
                        return Err("Select at least one file.".into());
                    }
                    for path in &paths {
                        arguments::mutable_path(path)?;
                    }
                    for (index, path) in paths.iter().enumerate() {
                        explorer::delete_file(&mut device, path).map_err(|e| {
                            format!("{index}/{} deletions completed; {path}: {e}", paths.len())
                        })?;
                    }
                }
            }
            Ok(Payload::Message(
                "File operation completed. Refresh the folder to update the listing.".into(),
            ))
        }
        Command::Pull { remote, local } => {
            crate::device::file::explorer::pull_item(
                &mut connect_serial(serial.ok_or("No device selected.")?),
                &remote,
                &local,
            )?;
            Ok(Payload::Message(format!("Downloaded {remote} to {local}.")))
        }
        Command::Push { local, remote } => {
            crate::device::file::explorer::push_item(
                &mut connect_serial(serial.ok_or("No device selected.")?),
                &local,
                &remote,
            )?;
            Ok(Payload::Message(format!(
                "Uploaded {local} to {remote}. Refresh the folder to update the listing."
            )))
        }
        Command::Packages(filter) => {
            let mut device = connect_serial(serial.ok_or("No device selected.")?);
            let suffix = filter.flag().unwrap_or_default();
            let output = crate::device::shell::logcat::shell_cmd(
                &mut device,
                &format!("pm list packages {suffix}"),
            )?;
            Ok(Payload::Packages(
                crate::device::app::manager::parse_pm_output(&output),
            ))
        }
        Command::PackageInfo(package) => {
            crate::device::shell::arguments::package(&package)?;
            crate::device::app::manager::get_package_info(
                &mut connect_serial(serial.ok_or("No device selected.")?),
                &package,
            )
            .map(|info| Payload::PackageInfo(Box::new(info)))
        }
        Command::PackageWork { action, packages } => {
            use crate::device::{app::manager, shell::arguments};
            if packages.is_empty() {
                return Err("Select at least one package.".into());
            }
            for package in &packages {
                arguments::package(package)?;
            }
            let mut device = connect_serial(serial.ok_or("No device selected.")?);
            for (index, package) in packages.iter().enumerate() {
                let result = match action {
                    PackageAction::Launch => manager::start_package_app(&mut device, package),
                    PackageAction::Uninstall => {
                        manager::uninstall_package(&mut device, package, None)
                    }
                    PackageAction::Stop => manager::force_stop_package(&mut device, package),
                    PackageAction::Enable => manager::enable_package(&mut device, package),
                    PackageAction::Disable => manager::disable_package(&mut device, package),
                    PackageAction::Clear => manager::clear_package(&mut device, package),
                };
                result.map_err(|e| {
                    format!(
                        "{index}/{} packages completed; {package} failed: {e}",
                        packages.len()
                    )
                })?;
            }
            Ok(Payload::Message(format!(
                "{action:?} completed for {} package(s). Refresh the package list to update it.",
                packages.len()
            )))
        }
        Command::InstallApk(path) => {
            crate::device::app::manager::install_apk(
                &mut connect_serial(serial.ok_or("No device selected.")?),
                &path,
                None,
            )?;
            Ok(Payload::Message(
                "APK installation completed. Refresh the package list.".into(),
            ))
        }
        Command::ExportApk {
            package,
            destination,
        } => {
            crate::device::shell::arguments::package(&package)?;
            let path = crate::device::app::manager::pull_package_apk(
                &mut connect_serial(serial.ok_or("No device selected.")?),
                &package,
                &destination,
            )?;
            Ok(Payload::Message(format!("APK exported to {path}.")))
        }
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
}
