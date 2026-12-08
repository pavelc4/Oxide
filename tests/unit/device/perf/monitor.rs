use super::*;

#[test]
fn test_parse_cpu() {
    let output = "cpu  1000 200 300 8000 100 0 0 0 0 0\n";
    let cpu = parse_cpu_output(output);
    assert!(cpu.user > 0.0);
}

#[test]
fn test_parse_cpu_empty() {
    let cpu = parse_cpu_output("");
    assert_eq!(cpu.user, 0.0);
}

#[test]
fn test_parse_cpu_single_core() {
    let output = "cpu 10 20 30 40\n";
    let cpu = parse_cpu_output(output);
    assert_eq!(cpu.user, 30.0);
}

#[test]
fn test_parse_ram() {
    let output = "MemTotal:       8000000 kB\nMemFree:        2000000 kB\nBuffers:         100000 kB\nCached:         1500000 kB\n";
    let ram = parse_ram_output(output);
    assert_eq!(ram.total, 8000000 * 1024);
    assert_eq!(ram.free, 2000000 * 1024);
}

#[test]
fn test_parse_ram_empty() {
    let ram = parse_ram_output("");
    assert_eq!(ram.total, 0);
    assert_eq!(ram.free, 0);
}

#[test]
fn test_parse_ps_output() {
    let ps_out = "USER PID %CPU VSZ NAME\nroot 1 0.0 1024 systemd\nsystem 120 1.5 2048 com.android.systemui\n";
    let procs = parse_ps_output(ps_out);
    assert_eq!(procs.len(), 2);
    assert_eq!(procs[0].pid, 1);
    assert_eq!(procs[0].name, "systemd");
    assert_eq!(procs[1].pid, 120);
    assert_eq!(procs[1].name, "com.android.systemui");
    assert_eq!(procs[1].cpu, 1.5);
}

#[test]
fn fallback_ps_uses_header_positions_instead_of_treating_pid_as_cpu() {
    let output =
        "USER PID PPID VSZ RSS WCHAN ADDR S NAME\nu0_a123 321 1 50000 1200 0 0 S com.example.app\n";
    let processes = parse_ps_output(output);
    assert_eq!(processes[0].pid, 321);
    assert_eq!(processes[0].cpu, 0.0);
    assert_eq!(processes[0].mem, "1200 KB RSS");
}
