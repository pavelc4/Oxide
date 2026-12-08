pub fn quote(value: &str) -> Result<String, String> {
    if value.contains('\0') {
        return Err("Arguments cannot contain a NUL byte.".into());
    }
    Ok(format!("'{}'", value.replace('\'', "'\\''")))
}

pub fn package(value: &str) -> Result<&str, String> {
    if value.is_empty()
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'.')
    {
        return Err("Invalid Android package identifier.".into());
    }
    Ok(value)
}

pub fn mutable_path(value: &str) -> Result<String, String> {
    if !value.starts_with('/')
        || value.trim_matches('/').is_empty()
        || value.split('/').any(|part| part == "." || part == "..")
    {
        return Err(
            "Choose an absolute, non-root device path without '.' or '..' components.".into(),
        );
    }
    quote(value)
}

pub fn child_path(parent: &str, name: &str) -> Result<String, String> {
    if !parent.starts_with('/')
        || parent.split('/').any(|part| part == "." || part == "..")
        || name.is_empty()
        || name == "."
        || name == ".."
        || name.contains(['/', '\\', '\0'])
        || parent.contains('\0')
    {
        return Err("Choose a single filename and an absolute device folder without '.' or '..' components.".into());
    }
    Ok(format!("{}/{}", parent.trim_end_matches('/'), name))
}

#[cfg(test)]
#[path = "../../../tests/unit/device/shell/arguments.rs"]
mod tests;
