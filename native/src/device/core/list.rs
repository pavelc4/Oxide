use adb_client::server::ADBServer;
use adb_client::server::DeviceShort;
use std::net::SocketAddrV4;

pub fn list_adb() -> Vec<DeviceShort> {
    let mut server = ADBServer::new(server_address());
    server.devices().unwrap_or_default()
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
