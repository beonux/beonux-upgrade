//! Black-box integration tests for the compiled `beonux-upgrade` binary.

use std::process::Command;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_beonux-upgrade")
}

#[test]
fn cli_help_version_and_dry_run_commands() {
    let out = Command::new(bin()).arg("--help").output().unwrap();
    assert!(out.status.success());
    let out = Command::new(bin()).arg("--version").output().unwrap();
    assert!(out.status.success());
    let out = Command::new(bin())
        .args(["status", "--json"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let out = Command::new(bin())
        .arg("invalid-subcommand")
        .output()
        .unwrap();
    assert!(!out.status.success());
}
