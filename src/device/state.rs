use adb_client::server_device::ADBServerDevice;

pub fn connect_serial(serial: &str) -> ADBServerDevice {
    ADBServerDevice::new(serial.to_string(), None)
}

#[cfg(test)]
#[path = "../../tests/unit/device/state.rs"]
mod tests;
