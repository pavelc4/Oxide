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
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let cfg = AppConfig::default();
        assert!(cfg.adb_path.is_none());
        assert!(cfg.fastboot_path.is_none());
        assert!(cfg.theme.is_none());
        assert!(!cfg.audit_enabled);
    }

    #[test]
    fn test_roundtrip() {
        let cfg = AppConfig {
            adb_path: Some("/usr/bin/adb".into()),
            fastboot_path: None,
            theme: Some("dark".into()),
            audit_enabled: true,
            setup_completed: false,
            ..AppConfig::default()
        };

        let json = serde_json::to_string_pretty(&cfg).unwrap();
        let deserialized: AppConfig = serde_json::from_str(&json).unwrap();

        assert_eq!(deserialized.adb_path, Some("/usr/bin/adb".into()));
        assert!(deserialized.fastboot_path.is_none());
        assert_eq!(deserialized.theme, Some("dark".into()));
        assert!(deserialized.audit_enabled);
    }

    #[test]
    fn test_data_dir_returns_something() {
        assert!(AppConfig::data_dir().is_some());
    }

    #[test]
    fn test_load_returns_default_when_no_file() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = AppConfig::load_from(&dir.path().join("missing.json")).unwrap();
        assert!(!cfg.setup_completed);
        assert!(!cfg.audit_enabled);
    }

    #[test]
    fn test_invalid_config_is_not_silently_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        std::fs::write(&path, "not JSON").unwrap();
        assert!(AppConfig::load_from(&path).is_err());
        assert_eq!(std::fs::read_to_string(path).unwrap(), "not JSON");
    }

    #[test]
    fn old_config_remains_compatible_and_atomic_save_preserves_paths() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        std::fs::write(&path, r#"{"adb_path":"/custom/adb","theme":"dark","audit_enabled":false,"setup_completed":true}"#).unwrap();
        let mut cfg = AppConfig::load_from(&path).unwrap();
        cfg.appearance.corners = Corners::Compact;
        cfg.save_to(&path).unwrap();
        let saved = AppConfig::load_from(&path).unwrap();
        assert_eq!(saved.adb_path.as_deref(), Some("/custom/adb"));
        assert!(saved.setup_completed);
        assert_eq!(saved.appearance.corners, Corners::Compact);
        cfg.appearance.seed = "not-a-color".into();
        assert!(cfg.save_to(&path).is_err());
        assert_eq!(AppConfig::load_from(&path).unwrap(), saved);
    }
}
