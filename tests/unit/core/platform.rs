use super::*;

#[test]
fn test_adb_binary() {
    let name = adb_binary_name();
    #[cfg(target_os = "windows")]
    assert_eq!(name, "adb.exe");
    #[cfg(not(target_os = "windows"))]
    assert_eq!(name, "adb");
}

#[test]
fn test_fastboot_binary() {
    let name = fastboot_binary_name();
    #[cfg(target_os = "windows")]
    assert_eq!(name, "fastboot.exe");
    #[cfg(not(target_os = "windows"))]
    assert_eq!(name, "fastboot");
}

#[test]
fn test_platform_tools_name() {
    let name = platform_tools_name();
    assert!(name.contains("platform-tools-latest-"));
}
