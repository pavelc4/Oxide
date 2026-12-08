use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum DeviceMode {
    Adb,
    Fastboot,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum DeviceState {
    Device,
    Recovery,
    Sideload,
    Bootloader,
    Offline,
    Unauthorized,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub serial: String,
    pub mode: DeviceMode,
    pub state: DeviceState,
    pub product: Option<String>,
    pub model: Option<String>,
    pub brand: Option<String>,
    pub device: Option<String>,
    pub sdk_version: Option<String>,
    pub battery_level: Option<u8>,
    pub storage_total: Option<u64>,
    pub storage_used: Option<u64>,
    pub ram_total: Option<u64>,
    pub ip_address: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildInfo {
    pub fingerprint: String,
    pub display_id: String,
    pub build_type: String,
    pub build_description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatteryInfo {
    pub level: u8,
    pub status: String,
    pub temperature: Option<f32>,
    pub technology: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageInfo {
    pub total: u64,
    pub used: u64,
    pub free: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceSummary {
    pub serial: String,
    pub mode: DeviceMode,
    pub state: DeviceState,
    pub model: Option<String>,
    pub sdk: Option<String>,
    pub battery: Option<u8>,
}

#[cfg(test)]
#[path = "../../tests/unit/device/types.rs"]
mod tests;
