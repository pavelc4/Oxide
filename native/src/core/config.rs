use crate::core::error::OxideError;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AppConfig {
    pub adb_path: Option<String>,
    pub fastboot_path: Option<String>,
    pub theme: Option<String>,
    pub audit_enabled: bool,
    pub setup_completed: bool,
    pub appearance: Appearance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Corners {
    #[default]
    Expressive,
    Medium,
    Compact,
}

impl Corners {
    pub fn radii(self) -> (u8, u8) {
        match self {
            Self::Expressive => (28, 16),
            Self::Medium => (18, 12),
            Self::Compact => (10, 8),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub corners: Corners,
    pub oled: bool,
    pub seed: String,
    pub terminal_font_size: u16,
    pub performance_interval_secs: u64,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            corners: Corners::Expressive,
            oled: false,
            seed: "#ffb784".into(),
            terminal_font_size: 14,
            performance_interval_secs: 2,
        }
    }
}

impl AppConfig {
    pub fn data_dir() -> Option<PathBuf> {
        dirs::data_dir().map(|d| d.join("oxide"))
    }

    pub fn path() -> Option<PathBuf> {
        Self::data_dir().map(|d| d.join("config.json"))
    }

    pub fn load() -> Result<Self, OxideError> {
        let path = Self::path()
            .ok_or_else(|| OxideError::Config("cannot determine platform data directory".into()))?;

        Self::load_from(&path)
    }

    fn load_from(path: &std::path::Path) -> Result<Self, OxideError> {
        if !path.exists() {
            return Ok(Self::default());
        }

        let bytes = std::fs::read(path)
            .map_err(|e| OxideError::Config(format!("cannot read config: {e}")))?;

        serde_json::from_slice(&bytes)
            .map_err(|e| OxideError::Config(format!("invalid config JSON: {e}")))
    }

    pub fn save(&self) -> Result<(), OxideError> {
        let path = Self::path().ok_or_else(|| {
            OxideError::ConfigSave("cannot determine platform data directory".into())
        })?;
        self.save_to(&path)
    }

    fn save_to(&self, path: &std::path::Path) -> Result<(), OxideError> {
        use std::io::Write;
        if !matches!(
            self.theme.as_deref(),
            None | Some("dark" | "light" | "system")
        ) || ![12, 14, 16].contains(&self.appearance.terminal_font_size)
            || ![1, 2, 5].contains(&self.appearance.performance_interval_secs)
            || self.appearance.seed.len() != 7
            || !self.appearance.seed.starts_with('#')
            || !self.appearance.seed[1..]
                .bytes()
                .all(|b| b.is_ascii_hexdigit())
        {
            return Err(OxideError::ConfigSave(
                "invalid appearance preferences".into(),
            ));
        }
        let dir = path
            .parent()
            .ok_or_else(|| OxideError::ConfigSave("config path has no parent".into()))?;
        std::fs::create_dir_all(dir)
            .map_err(|e| OxideError::ConfigSave(format!("cannot create config dir: {e}")))?;

        let bytes = serde_json::to_vec_pretty(self)
            .map_err(|e| OxideError::ConfigSave(format!("cannot serialize config: {e}")))?;

        let mut temp = tempfile::NamedTempFile::new_in(dir)
            .map_err(|e| OxideError::ConfigSave(format!("cannot create config temp file: {e}")))?;
        temp.write_all(&bytes)
            .and_then(|_| temp.as_file().sync_all())
            .map_err(|e| OxideError::ConfigSave(format!("cannot write config: {e}")))?;
        temp.persist(path)
            .map_err(|e| OxideError::ConfigSave(format!("cannot replace config: {e}")))?;

        Ok(())
    }
}

#[cfg(test)]
#[path = "../../tests/unit/core/config.rs"]
mod tests;
