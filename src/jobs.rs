use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use crate::device::{perf::monitor, types::*};

mod execution;
use execution::execute_audited;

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

#[cfg(test)]
#[path = "../tests/unit/jobs.rs"]
mod tests;
