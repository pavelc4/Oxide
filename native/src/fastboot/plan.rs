use std::path::Path;

#[derive(Debug, Clone)]
pub struct FlashEntry {
    pub partition: String,
    pub file_name: String,
    pub size: u64,
}

#[derive(Debug, Clone)]
pub struct FlashPlan {
    pub folder: String,
    pub entries: Vec<FlashEntry>,
    pub total_size: u64,
}

fn partition_name(file: &str) -> Option<&str> {
    let file = file.strip_suffix(".img")?;
    Some(match file {
        "boot" | "dtbo" | "vbmeta" | "vbmeta_system" | "vbmeta_vendor" | "system"
        | "system_ext" | "product" | "vendor" | "odm" | "vendor_dlkm" | "odm_dlkm"
        | "system_dlkm" | "super" | "cache" | "userdata" | "recovery" | "modem" | "bluetooth"
        | "dsp" | "mdtp" | "abl" | "xbl" | "tz" | "hyp" | "devcfg" | "keymaster" | "cmnlib"
        | "cmnlib64" | "qupfw" | "storsec" | "uefi" | "uefisecapp" | "limits" | "toolsfv"
        | "multiimgoem" | "multiimage" | "aop" | "bk01" | "spunvm" | "cpucp" => file,
        _ => return None,
    })
}

pub fn scan_folder(path: &str) -> FlashPlan {
    scan_folder_checked(path).unwrap_or_else(|_| FlashPlan {
        folder: path.into(),
        entries: vec![],
        total_size: 0,
    })
}

pub fn scan_folder_checked(path: &str) -> Result<FlashPlan, String> {
    let mut entries = Vec::new();
    let dir = Path::new(path);
    if !dir.is_dir() {
        return Err(format!(
            "ROM folder does not exist or is not a directory: {path}"
        ));
    }

    let rd = std::fs::read_dir(dir).map_err(|e| format!("Read ROM folder: {e}"))?;
    for entry in rd {
        let entry = entry.map_err(|e| format!("Read ROM entry: {e}"))?;
        let p = entry.path();
        if p.extension().and_then(|e| e.to_str()) != Some("img")
            || !entry.file_type().map_err(|e| e.to_string())?.is_file()
        {
            continue;
        }
        let file_name = p
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let size = entry
            .metadata()
            .map_err(|e| format!("Read image metadata: {e}"))?
            .len();

        if let Some(part) = partition_name(&file_name) {
            entries.push(FlashEntry {
                partition: part.to_string(),
                file_name,
                size,
            });
        }
    }

    entries.sort_by(|a, b| a.partition.cmp(&b.partition));
    let total_size = entries.iter().map(|e| e.size).sum();
    Ok(FlashPlan {
        folder: path.into(),
        entries,
        total_size,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_partition_name_known() {
        assert_eq!(partition_name("boot.img"), Some("boot"));
        assert_eq!(partition_name("dtbo.img"), Some("dtbo"));
        assert_eq!(partition_name("system.img"), Some("system"));
        assert_eq!(partition_name("vendor.img"), Some("vendor"));
        assert_eq!(partition_name("super_empty.img"), None);
    }

    #[test]
    fn test_partition_name_unknown() {
        assert_eq!(partition_name("random.img"), None);
        assert_eq!(partition_name("boot.bin"), None);
    }

    #[test]
    fn test_partition_name_no_ext() {
        assert_eq!(partition_name("boot"), None);
    }

    #[test]
    fn test_scan_nonexistent_folder() {
        let plan = scan_folder("/nonexistent/path");
        assert!(plan.entries.is_empty());
        assert_eq!(plan.total_size, 0);
        assert!(scan_folder_checked("/nonexistent/path").is_err());
    }

    #[test]
    fn test_boot_is_first_in_sorted() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("vendor.img"), [0; 3]).unwrap();
        std::fs::write(tmp.path().join("boot.img"), [0; 5]).unwrap();
        std::fs::write(tmp.path().join("unrecognized.img"), [0; 7]).unwrap();
        let plan = scan_folder(tmp.path().to_str().unwrap());
        let names: Vec<&str> = plan.entries.iter().map(|e| e.partition.as_str()).collect();
        assert_eq!(names, ["boot", "vendor"]);
        assert_eq!(plan.total_size, 8);
    }

    #[test]
    fn scan_plan_ignores_directories_disguised_as_images() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("boot.img")).unwrap();
        assert!(
            scan_folder_checked(dir.path().to_str().unwrap())
                .unwrap()
                .entries
                .is_empty()
        );
    }
}
