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
#[path = "../../tests/unit/setup/wizard.rs"]
mod tests;
