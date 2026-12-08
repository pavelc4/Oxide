use adb_client::ADBDeviceExt;
use adb_client::server_device::ADBServerDevice;

use crate::device::core::info::parse_meminfo_output;
use crate::device::types::BatteryInfo;

#[derive(Debug, Clone, serde::Serialize)]
pub struct CpuInfo {
    pub user: f32,
    pub system: f32,
    pub idle: f32,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct RamInfo {
    pub total: u64,
    pub used: u64,
    pub free: u64,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct PerfSnapshot {
    pub cpu: CpuInfo,
    pub ram: RamInfo,
    pub battery: Option<BatteryInfo>,
}

fn shell_read(device: &mut ADBServerDevice, cmd: &str) -> Option<String> {
    let mut out = Vec::new();
    device.shell_command(&cmd, Some(&mut out), None).ok()?;
    let text = String::from_utf8_lossy(&out).to_string();
    if text.trim().is_empty() {
        None
    } else {
        Some(text)
    }
}

pub fn get_cpu(device: &mut ADBServerDevice) -> CpuInfo {
    let text = shell_read(device, "cat /proc/stat").unwrap_or_default();
    parse_cpu_output(&text)
}

pub fn get_ram(device: &mut ADBServerDevice) -> RamInfo {
    let text = shell_read(device, "cat /proc/meminfo").unwrap_or_default();
    parse_ram_output(&text)
}

pub fn get_battery(device: &mut ADBServerDevice) -> Option<BatteryInfo> {
    let text = shell_read(device, "dumpsys battery")?;
    Some(crate::device::core::info::parse_battery_output(&text))
}

pub fn get_snapshot(device: &mut ADBServerDevice) -> PerfSnapshot {
    PerfSnapshot {
        cpu: get_cpu(device),
        ram: get_ram(device),
        battery: get_battery(device),
    }
}

pub fn parse_cpu_output(output: &str) -> CpuInfo {
    let line = output.lines().next().unwrap_or("");
    let parts: Vec<&str> = line.split_whitespace().collect();
    if parts.len() < 5 {
        return CpuInfo {
            user: 0.0,
            system: 0.0,
            idle: 0.0,
        };
    }

    let user = parts[1].parse::<f64>().unwrap_or(0.0);
    let nice = parts[2].parse::<f64>().unwrap_or(0.0);
    let system = parts[3].parse::<f64>().unwrap_or(0.0);
    let idle = parts[4].parse::<f64>().unwrap_or(0.0);
    let total = user + nice + system + idle;

    if total == 0.0 {
        return CpuInfo {
            user: 0.0,
            system: 0.0,
            idle: 0.0,
        };
    }

    CpuInfo {
        user: ((user + nice) / total * 100.0) as f32,
        system: (system / total * 100.0) as f32,
        idle: (idle / total * 100.0) as f32,
    }
}

pub fn parse_ram_output(output: &str) -> RamInfo {
    let total = parse_meminfo_output(output).unwrap_or(0);
    let mut free = 0u64;
    let mut buffers = 0u64;
    let mut cached = 0u64;

    for line in output.lines() {
        let line = line.trim();
        if let Some((key, val)) = line.split_once(':') {
            let val = val
                .trim()
                .split_whitespace()
                .next()
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0)
                * 1024;
            match key {
                "MemFree" => free = val,
                "Buffers" => buffers = val,
                "Cached" => cached = val,
                _ => {}
            }
        }
    }

    let used = total.saturating_sub(free.saturating_add(buffers).saturating_add(cached));
    RamInfo { total, used, free }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ProcessItem {
    pub pid: u32,
    pub user: String,
    pub name: String,
    pub cpu: f32,
    pub mem: String,
}

pub fn list_processes(device: &mut ADBServerDevice) -> Vec<ProcessItem> {
    list_processes_checked(device).unwrap_or_default()
}

pub fn list_processes_checked(device: &mut ADBServerDevice) -> Result<Vec<ProcessItem>, String> {
    let text = crate::device::shell::logcat::shell_cmd(
        device,
        "ps -A -o USER,PID,%CPU,VSZ,NAME 2>/dev/null || ps -A 2>/dev/null || ps",
    )?;
    Ok(parse_ps_output(&text))
}

pub fn parse_ps_output(output: &str) -> Vec<ProcessItem> {
    let mut items = Vec::new();
    let mut lines = output.lines();

    let Some(first) = lines.next() else {
        return items;
    };
    let header: Vec<_> = first.split_whitespace().collect();
    let has_header = header.contains(&"PID") && header.contains(&"USER");
    let columns: &[&str] = if has_header {
        &header
    } else {
        &["USER", "PID", "%CPU", "VSZ", "NAME"]
    };
    if !has_header && let Some(item) = parse_ps_line(first, columns) {
        items.push(item);
    }
    items.extend(lines.filter_map(|line| parse_ps_line(line, columns)));

    items
}

fn parse_ps_line(line: &str, columns: &[&str]) -> Option<ProcessItem> {
    let parts: Vec<&str> = line.split_whitespace().collect();
    let field = |name: &str| {
        columns
            .iter()
            .position(|column| *column == name)
            .and_then(|index| parts.get(index))
            .copied()
    };
    let user = field("USER")?.to_owned();
    let pid = field("PID")?.parse().ok()?;
    let name = field("NAME")
        .or_else(|| field("CMD"))
        .or_else(|| field("COMMAND"))?
        .to_owned();
    let cpu = field("%CPU")
        .or_else(|| field("CPU%"))
        .and_then(|value| value.trim_end_matches('%').parse().ok())
        .unwrap_or(0.0);
    let mem = if let Some(rss) = field("RSS") {
        format!("{rss} KB RSS")
    } else if let Some(vsz) = field("VSZ") {
        format!("{vsz} KB virtual")
    } else {
        "Unavailable".into()
    };

    Some(ProcessItem {
        pid,
        user,
        name,
        cpu,
        mem,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_cpu() {
        let output = "cpu  1000 200 300 8000 100 0 0 0 0 0\n";
        let cpu = parse_cpu_output(output);
        assert!(cpu.user > 0.0);
    }

    #[test]
    fn test_parse_cpu_empty() {
        let cpu = parse_cpu_output("");
        assert_eq!(cpu.user, 0.0);
    }

    #[test]
    fn test_parse_cpu_single_core() {
        let output = "cpu 10 20 30 40\n";
        let cpu = parse_cpu_output(output);
        assert_eq!(cpu.user, 30.0);
    }

    #[test]
    fn test_parse_ram() {
        let output = "MemTotal:       8000000 kB\nMemFree:        2000000 kB\nBuffers:         100000 kB\nCached:         1500000 kB\n";
        let ram = parse_ram_output(output);
        assert_eq!(ram.total, 8000000 * 1024);
        assert_eq!(ram.free, 2000000 * 1024);
    }

    #[test]
    fn test_parse_ram_empty() {
        let ram = parse_ram_output("");
        assert_eq!(ram.total, 0);
        assert_eq!(ram.free, 0);
    }

    #[test]
    fn test_parse_ps_output() {
        let ps_out = "USER PID %CPU VSZ NAME\nroot 1 0.0 1024 systemd\nsystem 120 1.5 2048 com.android.systemui\n";
        let procs = parse_ps_output(ps_out);
        assert_eq!(procs.len(), 2);
        assert_eq!(procs[0].pid, 1);
        assert_eq!(procs[0].name, "systemd");
        assert_eq!(procs[1].pid, 120);
        assert_eq!(procs[1].name, "com.android.systemui");
        assert_eq!(procs[1].cpu, 1.5);
    }

    #[test]
    fn fallback_ps_uses_header_positions_instead_of_treating_pid_as_cpu() {
        let output = "USER PID PPID VSZ RSS WCHAN ADDR S NAME\nu0_a123 321 1 50000 1200 0 0 S com.example.app\n";
        let processes = parse_ps_output(output);
        assert_eq!(processes[0].pid, 321);
        assert_eq!(processes[0].cpu, 0.0);
        assert_eq!(processes[0].mem, "1200 KB RSS");
    }
}
