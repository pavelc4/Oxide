pub fn adb_binary_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "adb.exe"
    } else {
        "adb"
    }
}

pub fn fastboot_binary_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "fastboot.exe"
    } else {
        "fastboot"
    }
}

pub fn scrcpy_binary_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "scrcpy.exe"
    } else {
        "scrcpy"
    }
}

pub fn platform_tools_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "platform-tools-latest-windows.zip"
    } else if cfg!(target_os = "macos") {
        "platform-tools-latest-darwin.zip"
    } else {
        "platform-tools-latest-linux.zip"
    }
}

#[cfg(test)]
#[path = "../../tests/unit/core/platform.rs"]
mod tests;
