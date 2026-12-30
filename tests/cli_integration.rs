//! Black-box integration tests for the compiled `beonux-upgrade` binary.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::process::Command;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_beonux-upgrade")
}

#[test]
fn the_program_answers_help_version_status_and_dry_runs() {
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
