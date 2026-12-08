use super::*;

#[test]
fn test_parse_addr_ok() {
    let addr = parse_addr("192.168.1.100:5555").unwrap();
    assert_eq!(addr.ip().to_string(), "192.168.1.100");
    assert_eq!(addr.port(), 5555);
}

#[test]
fn test_parse_addr_bad_host() {
    assert!(parse_addr("not-an-ip:5555").is_err());
}

#[test]
fn test_parse_addr_bad_port() {
    assert!(parse_addr("192.168.1.100:notaport").is_err());
}

#[test]
fn test_parse_addr_missing_port() {
    assert!(parse_addr("192.168.1.100").is_err());
}
