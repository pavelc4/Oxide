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

#[test]
fn joining_a_filename_cannot_escape_its_device_directory() {
    for name in [
        "",
        ".",
        "..",
        "../outside",
        "/absolute",
        "back\\slash",
        "nul\0",
    ] {
        assert!(child_path("/sdcard", name).is_err());
    }
    assert_eq!(child_path("/", "file").unwrap(), "/file");
    assert_eq!(
        child_path("/sdcard/", "it's a file").unwrap(),
        "/sdcard/it's a file"
    );
}
