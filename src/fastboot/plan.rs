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
#[path = "../../tests/unit/fastboot/plan.rs"]
mod tests;
