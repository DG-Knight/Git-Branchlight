use std::process::Command;

#[test]
fn cli_help_and_invalid_command_have_correct_exit_codes() {
    let exe = env!("CARGO_BIN_EXE_branchlight-cli");
    let help = Command::new(exe).arg("--help").output().unwrap();
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&help.stdout).contains("status"));
    let bad = Command::new(exe).arg("unknown").output().unwrap();
    assert!(!bad.status.success());
}

#[test]
fn cli_initializes_and_reads_a_repository_with_spaces() {
    let exe = env!("CARGO_BIN_EXE_branchlight-cli");
    let root = std::env::temp_dir().join(format!("branchlight cli {}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let init = Command::new(exe).arg("init").arg(&root).output().unwrap();
    assert!(init.status.success(), "{:?}", init);
    std::fs::write(root.join("hello.txt"), "hello").unwrap();
    let status = Command::new(exe).arg("status").arg(&root).output().unwrap();
    assert!(status.status.success());
    assert!(String::from_utf8_lossy(&status.stdout).contains("hello.txt"));
    let invalid = Command::new(exe)
        .arg("status")
        .arg(root.join("missing"))
        .output()
        .unwrap();
    assert!(!invalid.status.success());
    std::fs::remove_dir_all(root).unwrap();
}
