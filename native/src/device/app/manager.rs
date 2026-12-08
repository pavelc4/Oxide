use crate::device::shell::{arguments, logcat::shell_cmd};
use adb_client::ADBDeviceExt;
use adb_client::server_device::ADBServerDevice;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PackageInfo {
    pub package_name: String,
    pub version_name: Option<String>,
    pub version_code: Option<u64>,
    pub label: Option<String>,
    pub install_location: Option<String>,
    pub flags: Vec<String>,
    pub first_install_time: Option<String>,
    pub last_update_time: Option<String>,
    pub apk_path: Option<String>,
    pub data_dir: Option<String>,
    pub is_system_app: bool,
    pub is_enabled: bool,
}

pub fn list_packages(device: &mut ADBServerDevice, filter: Option<&str>) -> Vec<String> {
    let mut out = Vec::new();
    let cmd = match filter {
        Some("thirdparty") => "pm list packages -3".to_string(),
        Some("system") => "pm list packages -s".to_string(),
        Some("disabled") => "pm list packages -d".to_string(),
        Some("enabled") => "pm list packages -e".to_string(),
        Some(f) if !f.is_empty() && f != "all" => format!("pm list packages {f}"),
        _ => "pm list packages".to_string(),
    };
    if device.shell_command(&cmd, Some(&mut out), None).is_err() {
        return vec![];
    }
    let text = String::from_utf8_lossy(&out);
    parse_pm_output(&text)
}

pub fn get_package_info(
    device: &mut ADBServerDevice,
    package: &str,
) -> Result<PackageInfo, String> {
    arguments::package(package)?;
    let paths = shell_cmd(device, &format!("pm path {package}"))?;
    if !paths.lines().any(|line| line.starts_with("package:")) {
        return Err(format!("Package {package} was not found on the device."));
    }
    let details = shell_cmd(device, &format!("dumpsys package {package}"))?;
    Ok(parse_dumpsys_package(package, &paths, &details))
}

pub fn start_package_app(device: &mut ADBServerDevice, package: &str) -> Result<(), String> {
    arguments::package(package)?;
    if let Ok(resolved) = shell_cmd(
        device,
        &format!("cmd package resolve-activity --brief {package}"),
    ) && let Some(activity) = resolved.lines().last().map(str::trim)
        && activity.contains('/')
        && !activity.contains("No activity found")
        && let Ok(output) = shell_cmd(
            device,
            &format!("am start -n {}", arguments::quote(activity)?),
        )
        && !output.contains("Error:")
    {
        return Ok(());
    }
    let output = shell_cmd(
        device,
        &format!("monkey -p {package} -c android.intent.category.LAUNCHER 1"),
    )?;
    if !output.contains("Events injected: 1") {
        return Err(format!("Cannot launch {package}: {}", output.trim()));
    }
    Ok(())
}

pub fn force_stop_package(device: &mut ADBServerDevice, package: &str) -> Result<(), String> {
    arguments::package(package)?;
    shell_cmd(device, &format!("am force-stop {package}"))?;
    Ok(())
}

pub fn enable_package(device: &mut ADBServerDevice, package: &str) -> Result<(), String> {
    arguments::package(package)?;
    shell_cmd(device, &format!("pm enable {package}"))?;
    Ok(())
}

pub fn disable_package(device: &mut ADBServerDevice, package: &str) -> Result<(), String> {
    arguments::package(package)?;
    shell_cmd(device, &format!("pm disable-user --user 0 {package}"))?;
    Ok(())
}

pub fn resolve_local_apk_path(apk_path: &str) -> std::path::PathBuf {
    let raw = apk_path.trim();

    let direct = if raw.starts_with("~/") {
        if let Some(home) = dirs::home_dir() {
            home.join(&raw[2..])
        } else {
            std::path::PathBuf::from(raw)
        }
    } else {
        std::path::PathBuf::from(raw)
    };

    if direct.exists() {
        return direct;
    }

    if let Some(download_dir) = dirs::download_dir() {
        let oxide_apps = download_dir.join("Oxide").join("Apps");
        let app_dir = oxide_apps.join(raw);
        if app_dir.exists() {
            return app_dir;
        }

        let app_dir_no_ext = oxide_apps.join(raw.trim_end_matches(".apk"));
        if app_dir_no_ext.is_dir() {
            return app_dir_no_ext;
        }

        let oxide_file = oxide_apps.join(raw);
        if oxide_file.exists() {
            return oxide_file;
        }
    }

    direct
}

pub fn install_apk(
    device: &mut ADBServerDevice,
    apk_path: &str,
    user: Option<&str>,
) -> Result<(), String> {
    let resolved_path = resolve_local_apk_path(apk_path);
    let files = apk_files(&resolved_path)?;
    if files.len() == 1 {
        return device.install(&files[0], user).map_err(|e| {
            let err_str = e.to_string();
            if err_str.contains("INSTALL_FAILED_MISSING_SPLIT") {
                format!("Installation failed: This app requires Split APKs (INSTALL_FAILED_MISSING_SPLIT). Please place all split APK files (base.apk + split_*.apk) in the same folder and select/drag the folder.")
            } else {
                format!("install: {e}")
            }
        });
    }

    let user_arg = match user {
        Some(user) => format!(
            " --user {}",
            user.parse::<u32>()
                .map_err(|_| "Invalid Android user ID.")?
        ),
        None => String::new(),
    };
    let output = shell_cmd(device, &format!("pm install-create -r{user_arg}"))?;
    let session = install_session(&output)?;
    let mut remote_paths = Vec::new();
    let result = (|| {
        for (index, path) in files.iter().enumerate() {
            let mut file =
                std::fs::File::open(path).map_err(|e| format!("open {}: {e}", path.display()))?;
            let size = file
                .metadata()
                .map_err(|e| format!("APK metadata: {e}"))?
                .len();
            let remote = format!("/data/local/tmp/oxide-{session}-{index}.apk");
            remote_paths.push(remote.clone());
            crate::device::file::explorer::push_file(device, &mut file, &remote)?;
            let output = shell_cmd(
                device,
                &format!("pm install-write -S {size} {session} split{index} '{remote}'"),
            )?;
            install_success(&output)?;
        }
        install_success(&shell_cmd(device, &format!("pm install-commit {session}"))?)
    })();
    if result.is_err() {
        let _ = shell_cmd(device, &format!("pm install-abandon {session}"));
    }
    let cleanup = if !remote_paths.is_empty() {
        let paths = remote_paths
            .iter()
            .map(|path| format!("'{path}'"))
            .collect::<Vec<_>>()
            .join(" ");
        shell_cmd(device, &format!("rm -f -- {paths}")).map(|_| ())
    } else {
        Ok(())
    };
    result?;
    cleanup
        .map_err(|e| format!("Installation completed, but temporary APK cleanup failed: {e}"))?;
    Ok(())
}

fn apk_files(path: &std::path::Path) -> Result<Vec<std::path::PathBuf>, String> {
    let mut files = if path.is_dir() {
        let entries = std::fs::read_dir(path).map_err(|e| format!("read APK folder: {e}"))?;
        let mut files = Vec::new();
        for entry in entries {
            let path = entry.map_err(|e| format!("read APK entry: {e}"))?.path();
            if path.is_file()
                && path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("apk"))
            {
                files.push(path);
            }
        }
        files
    } else if path.is_file()
        && path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("apk"))
    {
        vec![path.to_path_buf()]
    } else {
        return Err(format!(
            "Choose an APK file or split-APK folder: {}",
            path.display()
        ));
    };
    files.sort();
    if files.is_empty() {
        return Err("The selected folder contains no APK files.".into());
    }
    Ok(files)
}

fn install_session(output: &str) -> Result<u32, String> {
    output
        .strip_prefix("Success: created install session [")
        .and_then(|s| s.trim().strip_suffix(']'))
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| format!("Cannot create install session: {}", output.trim()))
}

fn install_success(output: &str) -> Result<(), String> {
    if output.trim() == "Success" || output.trim().starts_with("Success:") {
        Ok(())
    } else {
        Err(format!("Package operation failed: {}", output.trim()))
    }
}

pub fn uninstall_package(
    device: &mut ADBServerDevice,
    package: &str,
    user: Option<&str>,
) -> Result<(), String> {
    arguments::package(package)?;
    device
        .uninstall(package, user)
        .map_err(|e| format!("uninstall: {e}"))
}

pub fn clear_package(device: &mut ADBServerDevice, package: &str) -> Result<(), String> {
    arguments::package(package)?;
    install_success(&shell_cmd(device, &format!("pm clear {package}"))?)
}

pub fn pull_package_apk(
    device: &mut ADBServerDevice,
    package: &str,
    destination: &str,
) -> Result<String, String> {
    arguments::package(package)?;
    if destination.trim().is_empty() {
        return Err("Choose a local export directory.".into());
    }
    let text = shell_cmd(device, &format!("pm path {package}"))?;

    let paths: Vec<String> = text
        .lines()
        .map(|l| l.trim())
        .filter(|l| l.starts_with("package:"))
        .map(|l| l.strip_prefix("package:").unwrap_or(l).trim().to_string())
        .filter(|l| !l.is_empty())
        .collect();

    if paths.is_empty() {
        return Err(format!("Could not find APK paths for package '{package}'"));
    }

    let target_dir = if destination.ends_with(".apk") {
        std::path::Path::new(destination)
            .parent()
            .unwrap_or(std::path::Path::new(destination))
            .to_string_lossy()
            .to_string()
    } else {
        destination.trim_end_matches('/').to_string()
    };

    let app_dir = format!("{target_dir}/{package}");
    std::fs::create_dir_all(&app_dir).map_err(|e| format!("create export folder: {e}"))?;

    for remote_path in &paths {
        let filename = std::path::Path::new(remote_path)
            .file_name()
            .unwrap_or_default()
            .to_string_lossy();
        let local_file = format!("{app_dir}/{filename}");
        crate::device::file::explorer::pull_item(device, remote_path, &local_file)?;
    }

    Ok(app_dir)
}

pub fn parse_pm_output(output: &str) -> Vec<String> {
    output
        .lines()
        .map(|l| l.trim())
        .filter(|l| l.starts_with("package:"))
        .map(|l| l.strip_prefix("package:").unwrap_or(l).to_string())
        .collect()
}

pub fn parse_dumpsys_package(package: &str, path_out: &str, dumpsys_out: &str) -> PackageInfo {
    let apk_path = path_out
        .lines()
        .find(|l| l.starts_with("package:"))
        .map(|l| l.strip_prefix("package:").unwrap_or(l).trim().to_string());

    let mut version_name = None;
    let mut version_code = None;
    let mut first_install_time = None;
    let mut last_update_time = None;
    let mut data_dir = None;
    let mut flags = Vec::new();
    let mut is_enabled = true;

    for line in dumpsys_out.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("versionName=") {
            version_name = Some(
                trimmed
                    .strip_prefix("versionName=")
                    .unwrap_or("")
                    .to_string(),
            );
        } else if trimmed.starts_with("versionCode=") {
            if let Some(val) = trimmed
                .strip_prefix("versionCode=")
                .map(|s| s.split_whitespace().next().unwrap_or(s))
            {
                version_code = val.parse::<u64>().ok();
            }
        } else if trimmed.starts_with("firstInstallTime=") {
            first_install_time = Some(
                trimmed
                    .strip_prefix("firstInstallTime=")
                    .unwrap_or("")
                    .to_string(),
            );
        } else if trimmed.starts_with("lastUpdateTime=") {
            last_update_time = Some(
                trimmed
                    .strip_prefix("lastUpdateTime=")
                    .unwrap_or("")
                    .to_string(),
            );
        } else if trimmed.starts_with("dataDir=") {
            data_dir = Some(trimmed.strip_prefix("dataDir=").unwrap_or("").to_string());
        } else if trimmed.starts_with("pkgFlags=[") || trimmed.starts_with("flags=[") {
            if let Some(content) = trimmed.split('[').nth(1).and_then(|s| s.split(']').next()) {
                flags = content
                    .split_whitespace()
                    .map(|s| s.trim_matches(',').to_string())
                    .collect();
            }
        } else if trimmed.contains("DISABLED_USER") || trimmed.contains("DISABLED") {
            is_enabled = false;
        }
    }

    let is_system_app = flags.iter().any(|f| f.contains("SYSTEM"))
        || apk_path.as_deref().unwrap_or("").starts_with("/system")
        || apk_path.as_deref().unwrap_or("").starts_with("/product")
        || apk_path.as_deref().unwrap_or("").starts_with("/apex");

    let name_part = package.split('.').last().unwrap_or(package);
    let label = Some(format!(
        "{}{}",
        &name_part[..1].to_uppercase(),
        &name_part[1..]
    ));

    PackageInfo {
        package_name: package.to_string(),
        version_name,
        version_code,
        label,
        install_location: Some("Internal".into()),
        flags,
        first_install_time,
        last_update_time,
        apk_path,
        data_dir,
        is_system_app,
        is_enabled,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_pm_output() {
        let output =
            "package:com.example.app\npackage:com.android.chrome\npackage:com.google.gms\n";
        let pkgs = parse_pm_output(output);
        assert_eq!(pkgs.len(), 3);
        assert_eq!(pkgs[0], "com.example.app");
        assert_eq!(pkgs[1], "com.android.chrome");
    }

    #[test]
    fn test_parse_pm_output_empty() {
        let pkgs = parse_pm_output("");
        assert!(pkgs.is_empty());
    }

    #[test]
    fn test_parse_pm_output_no_prefix() {
        let pkgs = parse_pm_output("some random output\npackage:valid\n");
        assert_eq!(pkgs.len(), 1);
        assert_eq!(pkgs[0], "valid");
    }

    #[test]
    fn test_parse_dumpsys_package() {
        let dumpsys = "
Packages:
  Package [com.whatsapp] (123456):
    versionCode=241578 minSdk=21 targetSdk=34
    versionName=2.24.15.78
    dataDir=/data/user/0/com.whatsapp
    pkgFlags=[ HAS_CODE ALLOW_CLEAR_USER_DATA ]
    firstInstallTime=2024-01-10 12:00:00
    lastUpdateTime=2024-05-15 08:30:00
";
        let path = "package:/data/app/~~hash/com.whatsapp-1/base.apk\n";
        let info = parse_dumpsys_package("com.whatsapp", path, dumpsys);

        assert_eq!(info.package_name, "com.whatsapp");
        assert_eq!(info.version_name.unwrap(), "2.24.15.78");
        assert_eq!(info.version_code.unwrap(), 241578);
        assert_eq!(
            info.apk_path.unwrap(),
            "/data/app/~~hash/com.whatsapp-1/base.apk"
        );
        assert_eq!(info.data_dir.unwrap(), "/data/user/0/com.whatsapp");
        assert!(!info.is_system_app);
        assert!(info.is_enabled);
    }

    #[test]
    fn test_resolve_local_apk_path_nonexistent() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("missing.apk");
        assert_eq!(resolve_local_apk_path(missing.to_str().unwrap()), missing);
    }

    #[test]
    fn explicit_apk_file_never_installs_siblings_or_substitutes_a_folder() {
        let temp = tempfile::tempdir().unwrap();
        let chosen = temp.path().join("chosen.apk");
        std::fs::write(&chosen, b"fixture").unwrap();
        std::fs::write(temp.path().join("unrelated.apk"), b"fixture").unwrap();
        std::fs::create_dir(temp.path().join("chosen")).unwrap();
        let resolved = resolve_local_apk_path(chosen.to_str().unwrap());
        assert_eq!(resolved, chosen);
        assert_eq!(apk_files(&resolved).unwrap(), [chosen]);
    }

    #[test]
    fn split_folder_selection_uses_actual_files_and_rejects_empty_input() {
        let temp = tempfile::tempdir().unwrap();
        assert!(apk_files(temp.path()).is_err());
        let base = temp.path().join("base.apk");
        let split = temp.path().join("split_config.apk");
        std::fs::write(&split, b"fixture").unwrap();
        std::fs::write(&base, b"fixture").unwrap();
        std::fs::write(temp.path().join("notes.txt"), b"fixture").unwrap();
        std::fs::create_dir(temp.path().join("not-a-file.apk")).unwrap();
        assert_eq!(apk_files(temp.path()).unwrap(), [base, split]);
        assert!(apk_files(&temp.path().join("notes.txt")).is_err());
    }

    #[test]
    fn installation_output_must_confirm_session_and_success() {
        assert_eq!(
            install_session("Success: created install session [42]\n").unwrap(),
            42
        );
        for output in ["Failure [42]", "Success: created install session [x]", ""] {
            assert!(install_session(output).is_err());
        }
        assert!(install_success("Failure [INSTALL_FAILED_INVALID_APK]").is_err());
        assert!(install_success("Success\n").is_ok());
    }

    #[test]
    fn invalid_package_actions_are_rejected_without_contacting_adb() {
        let mut device = ADBServerDevice::new("fixture".into(), None);
        assert!(get_package_info(&mut device, "bad; reboot").is_err());
        assert!(start_package_app(&mut device, "bad; reboot").is_err());
        assert!(force_stop_package(&mut device, "bad; reboot").is_err());
        assert!(enable_package(&mut device, "bad; reboot").is_err());
        assert!(disable_package(&mut device, "bad; reboot").is_err());
        assert!(clear_package(&mut device, "bad; reboot").is_err());
        assert!(uninstall_package(&mut device, "bad; reboot", None).is_err());
        assert!(pull_package_apk(&mut device, "bad; reboot", "/not-used").is_err());
    }
}
