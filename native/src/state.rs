use std::collections::{HashMap, VecDeque};

use crate::device::{perf::monitor::PerfSnapshot, types::*};
use crate::jobs::{Command, Event, Kind, Payload, Stamp};

#[derive(Default)]
pub struct AppState {
    pub devices: Vec<DeviceSummary>,
    pub selected: Option<String>,
    pub info: Option<DeviceInfo>,
    pub performance: Option<PerfSnapshot>,
    pub history: VecDeque<(f32, f32)>,
    pub error: Option<String>,
    pub message: Option<String>,
    pub shell_history: VecDeque<(String, String)>,
    pub packages: Vec<String>,
    pub package_info: Option<crate::device::app::manager::PackageInfo>,
    pub files: Vec<crate::device::file::explorer::FileEntry>,
    pub files_path: Option<String>,
    pub processes: Vec<crate::device::perf::monitor::ProcessItem>,
    pub logs: Vec<crate::device::shell::logcat::LogEntry>,
    pub config: Option<crate::core::config::AppConfig>,
    pub config_revision: u64,
    pub audit: Vec<crate::audit::log::AuditEntry>,
    pub fastboot_devices: Vec<crate::fastboot::flasher::FastbootDevice>,
    pub fastboot_vars: Option<(String, std::collections::BTreeMap<String, String>)>,
    pub flash_plan: Option<crate::fastboot::plan::FlashPlan>,
    generation: u64,
    next_id: u64,
    pending: HashMap<Kind, Stamp>,
}

impl AppState {
    pub fn selected_device(&self) -> Option<&DeviceSummary> {
        self.devices
            .iter()
            .find(|device| Some(&device.serial) == self.selected.as_ref())
    }

    pub fn select(&mut self, serial: Option<String>) {
        let serial = serial.filter(|serial| {
            self.devices.iter().any(|device| {
                &device.serial == serial
                    && matches!(device.state, DeviceState::Device | DeviceState::Recovery)
            })
        });
        if self.selected == serial {
            return;
        }
        self.selected = serial;
        self.generation += 1;
        self.info = None;
        self.performance = None;
        self.history.clear();
        self.shell_history.clear();
        self.packages.clear();
        self.package_info = None;
        self.files.clear();
        self.files_path = None;
        self.processes.clear();
        self.logs.clear();
        self.error = None;
        self.message = None;
        self.pending.retain(|_, stamp| stamp.serial.is_none());
    }

    pub fn busy(&self, kind: Kind) -> bool {
        self.pending.contains_key(&kind)
    }

    pub fn invalidate(&mut self, kind: Kind) {
        self.pending.remove(&kind);
    }

    pub fn request(&mut self, command: Command) -> Option<(Stamp, Command)> {
        let kind = command.kind();
        if self.busy(kind) {
            return None;
        }
        if command.requires_device() && self.selected.is_none() {
            self.error = Some("Select an authorized device first.".into());
            return None;
        }
        self.next_id += 1;
        let stamp = Stamp {
            id: self.next_id,
            generation: self.generation,
            serial: command
                .requires_device()
                .then(|| self.selected.clone())
                .flatten(),
            kind,
        };
        self.pending.insert(kind, stamp.clone());
        Some((stamp, command))
    }

    pub fn apply(&mut self, event: Event) -> bool {
        if self.pending.get(&event.stamp.kind) != Some(&event.stamp) {
            return false;
        }
        self.pending.remove(&event.stamp.kind);
        if event.stamp.serial.is_some()
            && (event.stamp.generation != self.generation || event.stamp.serial != self.selected)
        {
            return false;
        }
        match event.result {
            Ok(Payload::FastbootDevices(devices)) => {
                self.fastboot_devices = devices;
                self.fastboot_vars = None;
            }
            Ok(Payload::FastbootVars { serial, vars }) => self.fastboot_vars = Some((serial, vars)),
            Ok(Payload::FlashPlan(plan)) => self.flash_plan = Some(plan),
            Ok(Payload::Config(config)) => {
                self.config = Some(config);
                self.config_revision += 1;
                self.message = Some("Configuration synchronized with disk.".into());
            }
            Ok(Payload::Audit(entries)) => self.audit = entries,
            Err(error) => self.error = Some(error),
            Ok(Payload::Devices(devices)) => {
                self.devices = devices;
                let selected = self
                    .selected
                    .clone()
                    .filter(|serial| {
                        self.devices.iter().any(|d| {
                            &d.serial == serial
                                && matches!(d.state, DeviceState::Device | DeviceState::Recovery)
                        })
                    })
                    .or_else(|| {
                        self.devices
                            .iter()
                            .find(|d| {
                                matches!(d.state, DeviceState::Device | DeviceState::Recovery)
                            })
                            .map(|d| d.serial.clone())
                    });
                self.select(selected);
            }
            Ok(Payload::Info(info)) => self.info = Some(*info),
            Ok(Payload::Performance(perf)) => {
                let ram = if perf.ram.total == 0 {
                    0.0
                } else {
                    100.0 * perf.ram.used as f32 / perf.ram.total as f32
                };
                self.history
                    .push_back((perf.cpu.user + perf.cpu.system, ram));
                if self.history.len() > 40 {
                    self.history.pop_front();
                }
                self.performance = Some(perf);
            }
            Ok(Payload::Message(message)) => self.message = Some(message),
            Ok(Payload::Packages(packages)) => self.packages = packages,
            Ok(Payload::PackageInfo(info)) => self.package_info = Some(*info),
            Ok(Payload::Files { path, entries }) => {
                self.files_path = Some(path);
                self.files = entries;
            }
            Ok(Payload::Processes(processes)) => self.processes = processes,
            Ok(Payload::Logs(logs)) => {
                self.logs = logs
                    .into_iter()
                    .rev()
                    .take(500)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect()
            }
            Ok(Payload::Shell { command, output }) => {
                self.shell_history.push_back((command, output));
                while self.shell_history.len() > 1
                    && self
                        .shell_history
                        .iter()
                        .map(|(command, output)| command.len() + output.len())
                        .sum::<usize>()
                        > 2 * 1024 * 1024
                {
                    self.shell_history.pop_front();
                }
            }
        }
        true
    }
}

#[cfg(test)]
#[path = "../tests/unit/state.rs"]
mod tests;
