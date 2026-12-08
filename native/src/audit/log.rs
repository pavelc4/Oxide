use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

static AUDIT: once_cell::sync::Lazy<Mutex<AuditLog>> =
    once_cell::sync::Lazy::new(|| Mutex::new(AuditLog::new()));

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AuditEntry {
    pub timestamp: String,
    pub operation: String,
    pub serial: Option<String>,
    pub details: String,
}

pub struct AuditLog {
    path: Option<PathBuf>,
    enabled: bool,
    max_entries: usize,
    entries: Vec<AuditEntry>,
}

impl AuditLog {
    fn new() -> Self {
        AuditLog {
            path: None,
            enabled: false,
            max_entries: 1000,
            entries: Vec::new(),
        }
    }

    pub fn for_native(data_dir: &std::path::Path, enabled: bool) -> Self {
        Self {
            path: Some(data_dir.join("audit.jsonl")),
            enabled,
            ..Self::new()
        }
    }

    pub fn set_recording(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn read_entries(&mut self) -> Result<Vec<AuditEntry>, String> {
        use std::io::BufRead;
        let Some(path) = &self.path else {
            return Ok(self.entries.clone());
        };
        let file = match std::fs::File::open(path) {
            Ok(file) => file,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                self.entries.clear();
                return Ok(Vec::new());
            }
            Err(e) => return Err(format!("Cannot read audit history: {e}")),
        };
        if file.metadata().map_err(|e| e.to_string())?.len() > 8 * 1024 * 1024 {
            return Err(
                "Audit file exceeds 8 MiB; archive it before reading or appending history.".into(),
            );
        }
        let mut entries = std::collections::VecDeque::new();
        for line in std::io::BufReader::new(file).lines() {
            let line = line.map_err(|e| format!("Read audit entry: {e}"))?;
            if line.trim().is_empty() {
                continue;
            }
            let entry = serde_json::from_str(&line)
                .map_err(|e| format!("Invalid audit entry; history was not overwritten: {e}"))?;
            entries.push_back(entry);
            if entries.len() > self.max_entries {
                entries.pop_front();
            }
        }
        self.entries = entries.into_iter().collect();
        Ok(self.entries.clone())
    }

    pub fn append(&mut self, entry: AuditEntry) -> Result<(), String> {
        if !self.enabled {
            return Ok(());
        }
        let mut entries = self.read_entries()?;
        entries.push(entry);
        if entries.len() > self.max_entries {
            entries.remove(0);
        }
        self.write_entries(&entries)?;
        self.entries = entries;
        Ok(())
    }

    pub fn clear_checked(&mut self) -> Result<(), String> {
        self.write_entries(&[])?;
        self.entries.clear();
        Ok(())
    }

    fn write_entries(&self, entries: &[AuditEntry]) -> Result<(), String> {
        let path = self
            .path
            .as_ref()
            .ok_or("Audit storage has not been initialized.")?;
        let parent = path.parent().ok_or("Audit path has no parent.")?;
        std::fs::create_dir_all(parent).map_err(|e| format!("Create audit directory: {e}"))?;
        let mut file = tempfile::NamedTempFile::new_in(parent)
            .map_err(|e| format!("Create audit file: {e}"))?;
        for entry in entries {
            serde_json::to_writer(&mut file, entry).map_err(|e| e.to_string())?;
            writeln!(file).map_err(|e| e.to_string())?;
        }
        file.as_file().sync_all().map_err(|e| e.to_string())?;
        file.persist(path)
            .map_err(|e| format!("Replace audit file: {e}"))?;
        Ok(())
    }

    pub fn init(data_dir: &PathBuf) {
        let mut log = AUDIT.lock().unwrap();
        let path = data_dir.join("audit.jsonl");
        log.path = Some(path.clone());
        log.enabled = true;
        let _ = fs::create_dir_all(data_dir);

        if let Ok(content) = fs::read_to_string(&path) {
            log.entries = content
                .lines()
                .filter_map(|l| serde_json::from_str::<AuditEntry>(l).ok())
                .collect();
            while log.entries.len() > log.max_entries {
                log.entries.remove(0);
            }
        }
    }

    pub fn set_enabled(enabled: bool) {
        AUDIT.lock().unwrap().enabled = enabled;
    }

    pub fn record(entry: AuditEntry) {
        let mut log = AUDIT.lock().unwrap();
        if !log.enabled {
            return;
        }
        log.entries.push(entry.clone());
        while log.entries.len() > log.max_entries {
            log.entries.remove(0);
        }
        if let Some(ref path) = log.path
            && let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path)
            && let Ok(line) = serde_json::to_string(&entry)
        {
            let _ = writeln!(file, "{line}");
        }
    }

    pub fn recent(n: usize) -> Vec<AuditEntry> {
        let log = AUDIT.lock().unwrap();
        log.entries.iter().rev().take(n).cloned().collect()
    }

    pub fn all() -> Vec<AuditEntry> {
        AUDIT.lock().unwrap().entries.clone()
    }

    pub fn clear() {
        let mut log = AUDIT.lock().unwrap();
        log.entries.clear();
        if let Some(ref path) = log.path {
            let _ = fs::write(path, "");
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/audit/log.rs"]
mod tests;
