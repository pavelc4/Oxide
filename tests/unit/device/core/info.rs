use super::*;

#[test]
fn test_parse_getprop() {
    let output = "[ro.product.model]: [Pixel 7]\n[ro.build.version.sdk]: [34]\n[ro.product.brand]: [google]\n";
    let map = parse_getprop_output(output);
    assert_eq!(map.get("ro.product.model").unwrap(), "Pixel 7");
    assert_eq!(map.get("ro.build.version.sdk").unwrap(), "34");
    assert_eq!(map.get("ro.product.brand").unwrap(), "google");
}

#[test]
fn test_parse_getprop_empty() {
    let map = parse_getprop_output("");
    assert!(map.is_empty());
}

#[test]
fn test_parse_getprop_malformed() {
    let map = parse_getprop_output("not a prop line\n[partial]: [val\nnope]");
    assert!(map.is_empty() || map.len() == 1);
}

#[test]
fn test_parse_battery() {
    let output = "  level: 85\n  status: 2\n  temperature: 300\n  technology: Li-ion\n";
    let b = parse_battery_output(output);
    assert_eq!(b.level, 85);
    assert_eq!(b.status, "charging");
    assert_eq!(b.temperature, Some(30.0));
    assert_eq!(b.technology, Some("Li-ion".into()));
}

#[test]
fn test_parse_battery_defaults() {
    let b = parse_battery_output("");
    assert_eq!(b.level, 0);
    assert_eq!(b.status, "unknown");
}

#[test]
fn test_parse_battery_status_codes() {
    assert_eq!(parse_battery_output("  status: 5\n").status, "full");
    assert_eq!(parse_battery_output("  status: 3\n").status, "discharging");
    assert_eq!(parse_battery_output("  status: 4\n").status, "not_charging");
    assert_eq!(parse_battery_output("  status: 1\n").status, "unknown");
}

#[test]
fn test_parse_df() {
    let output = "Filesystem      1K-blocks     Used    Available Use% Mounted on\n\
                   /data           12345678   6543210    5802468  53% /data\n";
    let s = parse_df_output(output).unwrap();
    assert_eq!(s.total, 12345678 * 1024);
    assert_eq!(s.used, 6543210 * 1024);
    assert_eq!(s.free, 5802468 * 1024);
}

#[test]
fn test_parse_df_no_header() {
    assert!(parse_df_output("").is_none());
}

#[test]
fn test_parse_meminfo() {
    let output = "MemTotal:       8187124 kB\nMemFree:        4123456 kB\n";
    let ram = parse_meminfo_output(output).unwrap();
    assert_eq!(ram, 8187124 * 1024);
}

#[test]
fn test_parse_meminfo_missing() {
    assert!(parse_meminfo_output("MemFree: 1234 kB\n").is_none());
}
