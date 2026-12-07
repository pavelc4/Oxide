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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quotes_keep_shell_metacharacters_literal() {
        assert_eq!(
            quote("/sdcard/it's $(touch x); file").unwrap(),
            "'/sdcard/it'\\''s $(touch x); file'"
        );
        assert!(quote("bad\0path").is_err());
    }
    #[test]
    fn rejects_shell_syntax_in_package_names() {
        assert!(package("com.example_app.test2").is_ok());
        for value in ["", "com.test; reboot", "-a", "$(id)", "com.测试"] {
            assert!(package(value).is_err());
        }
    }
    #[test]
    fn refuses_root_and_parent_components_for_file_mutations() {
        for path in ["", "/", "//", ".", "relative", "/sdcard/..", "/sdcard/./a"] {
            assert!(mutable_path(path).is_err(), "{path}");
        }
        assert!(mutable_path("/sdcard/My files/a.txt").is_ok());
    }
}
