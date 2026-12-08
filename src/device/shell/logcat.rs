use adb_client::ADBDeviceExt;
use adb_client::server_device::ADBServerDevice;

#[derive(Debug, Clone, serde::Serialize)]
pub struct LogEntry {
    pub timestamp: String,
    pub pid: u32,
    pub tid: u32,
    pub priority: String,
    pub tag: String,
    pub message: String,
}

fn build_cmd(filter: &str, extra: &str) -> String {
    let mut cmd = format!("exec logcat {extra}");
    if !filter.is_empty() {
        cmd.push(' ');
        cmd.push_str(filter);
    }
    cmd.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn shell_cmd(device: &mut ADBServerDevice, cmd: &str) -> Result<String, String> {
    let mut out = BoundedOutput::default();
    let mut errors = BoundedOutput::default();
    let status = device
        .shell_command(&cmd, Some(&mut out), Some(&mut errors))
        .map_err(|e| format!("shell: {e}"))?;
    out.bytes.extend_from_slice(&errors.bytes);
    if status.is_some_and(|code| code != 0) {
        return Err(format!(
            "Device command exited with status {}: {}",
            status.unwrap_or(1),
            String::from_utf8_lossy(&out.bytes).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.bytes).to_string())
}

#[derive(Default)]
struct BoundedOutput {
    bytes: Vec<u8>,
}

impl std::io::Write for BoundedOutput {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if self.bytes.len().saturating_add(bytes.len()) > 1024 * 1024 {
            return Err(std::io::Error::other(
                "Shell output exceeded 1 MiB. Use a finite command or export device output to a file.",
            ));
        }
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

pub fn collect_logs(device: &mut ADBServerDevice, filter: &str) -> Vec<LogEntry> {
    let mut out = Vec::new();
    let cmd = build_cmd(filter, "-v threadtime -d");
    if device.shell_command(&cmd, Some(&mut out), None).is_err() {
        return vec![];
    }
    let text = String::from_utf8_lossy(&out);
    parse_logcat_output(&text)
}

pub fn recent_logs(device: &mut ADBServerDevice) -> Result<Vec<LogEntry>, String> {
    let output = shell_cmd(device, "logcat -v threadtime -d -t 500")?;
    Ok(parse_logcat_output(&output))
}

pub fn stream_logs<F>(device: &mut ADBServerDevice, filter: &str, mut on_line: F)
where
    F: FnMut(LogEntry),
{
    let cmd = build_cmd(filter, "-v threadtime");
    let mut out = LineWriter::new(|line| {
        if let Some(entry) = parse_logcat_line(&line) {
            on_line(entry);
        }
    });
    let _ = device.shell_command(&cmd, Some(&mut out), None);
}

struct LineWriter<F: FnMut(String)> {
    buffer: Vec<u8>,
    callback: F,
}

impl<F: FnMut(String)> LineWriter<F> {
    fn new(callback: F) -> Self {
        Self {
            buffer: Vec::new(),
            callback,
        }
    }
}

impl<F: FnMut(String)> std::io::Write for LineWriter<F> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.buffer.extend_from_slice(buf);
        while let Some(pos) = self.buffer.iter().position(|&b| b == b'\n') {
            let line = String::from_utf8_lossy(&self.buffer[..pos]).to_string();
            (self.callback)(line);
            self.buffer.drain(..=pos);
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

pub fn parse_logcat_output(output: &str) -> Vec<LogEntry> {
    output.lines().filter_map(parse_logcat_line).collect()
}

pub fn parse_logcat_line(line: &str) -> Option<LogEntry> {
    let line = line.trim();
    if line.is_empty() || line.starts_with("---------") {
        return None;
    }

    let mut rest = line;
    let mut next = || {
        let index = rest.find(char::is_whitespace)?;
        let token = &rest[..index];
        rest = rest[index..].trim_start();
        Some(token)
    };
    let date = next()?;
    let time = next()?;
    let pid: u32 = next()?.parse().ok()?;
    let tid: u32 = next()?.parse().ok()?;
    let priority = next()?;
    if !matches!(priority, "V" | "D" | "I" | "W" | "E" | "F" | "S") {
        return None;
    }
    let (tag, message) = rest
        .split_once(": ")
        .or_else(|| rest.strip_suffix(':').map(|tag| (tag, "")))?;

    Some(LogEntry {
        timestamp: format!("{date} {time}"),
        pid,
        tid,
        priority: priority.to_string(),
        tag: tag.trim().to_string(),
        message: message.to_string(),
    })
}

#[cfg(test)]
#[path = "../../../tests/unit/device/shell/logcat.rs"]
mod tests;
