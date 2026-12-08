use super::*;

#[test]
fn test_fastboot_device_structure() {
    let dev = FastbootDevice {
        serial: Some("abc123".into()),
        vendor_id: 0x18d1,
        product_id: 0x4ee0,
        bus_info: "1:2".into(),
    };
    assert_eq!(dev.serial.as_deref(), Some("abc123"));
    assert_eq!(dev.vendor_id, 0x18d1);
}
