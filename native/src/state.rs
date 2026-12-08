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
mod tests {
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
}
