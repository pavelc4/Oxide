use crate::core::config::AppConfig;
use std::net::TcpStream;

#[derive(Debug, Clone, serde::Serialize)]
pub struct SetupStatus {
    pub adb_available: bool,
    pub fastboot_available: bool,
    pub config_exists: bool,
    pub completed: bool,
}

pub fn check_status() -> SetupStatus {
    status_from_config(check_adb_server(), AppConfig::load().ok())
}

fn status_from_config(adb_available: bool, config: Option<AppConfig>) -> SetupStatus {
    SetupStatus {
        adb_available,
        fastboot_available: false,
        config_exists: config.is_some(),
        completed: config.is_some_and(|c| c.setup_completed),
    }
}

fn check_adb_server() -> bool {
    TcpStream::connect_timeout(
        &"127.0.0.1:5037".parse().unwrap(),
        std::time::Duration::from_secs(1),
    )
    .is_ok()
}

pub fn complete_setup() -> Result<(), String> {
    let mut config = AppConfig::load().unwrap_or_default();
    config.setup_completed = true;
    config.save().map_err(|e| format!("save config: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_check_status_returns() {
        let s = status_from_config(false, None);
        assert!(!s.adb_available);
        assert!(!s.completed);
        assert!(!s.config_exists);
    }

    #[test]
    fn test_completed_setup_status() {
        let config = AppConfig {
            setup_completed: true,
            ..AppConfig::default()
        };
        let s = status_from_config(true, Some(config));
        assert!(s.adb_available);
        assert!(s.completed);
        assert!(s.config_exists);
    }
}
