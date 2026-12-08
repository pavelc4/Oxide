use super::{Command, FileAction, PackageAction, Payload};
use crate::device::{core::info, perf::monitor, types::*};
use std::sync::Mutex;

pub(super) fn execute_audited(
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

pub(super) fn execute(command: Command, serial: Option<&str>) -> Result<Payload, String> {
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

pub(super) fn device_state(state: &str) -> DeviceState {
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
