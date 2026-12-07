use adb_client::server::ADBServer;
use adb_client::server::DeviceShort;
use std::net::SocketAddrV4;

pub fn list_adb() -> Vec<DeviceShort> {
    list_adb_checked().unwrap_or_default()
}

pub fn list_adb_checked() -> Result<Vec<DeviceShort>, String> {
    let mut server = ADBServer::new(server_address());
    server
        .devices()
        .map_err(|error| format!("Cannot list ADB devices: {error}"))
}

fn server_address() -> SocketAddrV4 {
    SocketAddrV4::new(std::net::Ipv4Addr::LOCALHOST, 5037)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_server_address_is_local_adb() {
        let addr = server_address();
        assert!(addr.ip().is_loopback());
        assert_eq!(addr.port(), 5037);
    }
}
