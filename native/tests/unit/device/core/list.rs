use super::*;

#[test]
fn test_server_address_is_local_adb() {
    let addr = server_address();
    assert!(addr.ip().is_loopback());
    assert_eq!(addr.port(), 5037);
}
