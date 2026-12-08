use super::*;

#[test]
fn shell_output_cannot_allocate_without_bound() {
    use std::io::Write;
    let mut output = BoundedOutput::default();
    output.write_all(b"hello").unwrap();
    assert!(output.write_all(&vec![0; 1024 * 1024]).is_err());
    assert_eq!(output.bytes, b"hello");
}

#[test]
fn test_parse_logcat_line_standard() {
    let line = "07-18 14:30:00.123  1234  5678 D ActivityManager: Starting activity";
    let entry = parse_logcat_line(line).unwrap();
    assert_eq!(entry.timestamp, "07-18 14:30:00.123");
    assert_eq!(entry.pid, 1234);
    assert_eq!(entry.tid, 5678);
    assert_eq!(entry.priority, "D");
    assert_eq!(entry.tag, "ActivityManager");
    assert_eq!(entry.message, "Starting activity");
}

#[test]
fn test_parse_logcat_line_info() {
    let line = "07-18 14:30:01.456  9012  9012 I SystemServer: Entering the Android System Server";
    let entry = parse_logcat_line(line).unwrap();
    assert_eq!(entry.priority, "I");
    assert_eq!(entry.tag, "SystemServer");
}

#[test]
fn test_parse_logcat_line_error() {
    let line = "07-18 14:30:02.789  3456  3456 E AndroidRuntime: FATAL EXCEPTION";
    let entry = parse_logcat_line(line).unwrap();
    assert_eq!(entry.priority, "E");
    assert_eq!(entry.tag, "AndroidRuntime");
}

#[test]
fn test_parse_logcat_line_tag_with_colon() {
    let line = "07-18 14:30:03.000  1111  2222 W Binder:1111_C: some message";
    let entry = parse_logcat_line(line).unwrap();
    assert_eq!(entry.priority, "W");
    assert_eq!(entry.tag, "Binder:1111_C");
    assert_eq!(entry.message, "some message");
}

#[test]
fn logcat_preserves_spaced_tags_message_whitespace_and_divider_text() {
    let line = "07-18 14:30:03.000  1111  2222 W Spaced Tag: text  with:   spaces --------- kept";
    let entry = parse_logcat_line(line).unwrap();
    assert_eq!(entry.tag, "Spaced Tag");
    assert_eq!(entry.message, "text  with:   spaces --------- kept");
}

#[test]
fn test_parse_logcat_line_divider() {
    assert!(parse_logcat_line("--------- beginning of main").is_none());
    assert!(parse_logcat_line("--------- beginning of system").is_none());
}

#[test]
fn test_parse_logcat_line_empty() {
    assert!(parse_logcat_line("").is_none());
}

#[test]
fn test_parse_logcat_output_multiple() {
    let output = "07-18 14:30:00.123  1234  5678 D Tag1: msg1\n07-18 14:30:01.456  9012  9012 I Tag2: msg2\n--------- beginning of main\n";
    let entries = parse_logcat_output(output);
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].tag, "Tag1");
    assert_eq!(entries[1].tag, "Tag2");
}

#[test]
fn test_parse_logcat_output_empty() {
    let entries = parse_logcat_output("");
    assert!(entries.is_empty());
}
