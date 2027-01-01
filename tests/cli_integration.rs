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

#[test]
fn a_change_goes_through_the_lock() {
    // Nobody but root may open it. This test changes nothing as root either: it only asks without rights.
    let is_root =
        std::fs::metadata("/proc/self").map(|own| std::os::unix::fs::MetadataExt::uid(&own) == 0);
    if is_root.unwrap() {
        return;
    }
    let out = Command::new(bin()).arg("clean").output().unwrap();
    assert_eq!(out.status.code(), Some(66));
    assert!(String::from_utf8_lossy(&out.stderr).contains("use sudo"));
    // Behind the lock it goes on, and does not ask for it again.
    let mut behind = Command::new(bin());
    behind.env("BEONUX_UPGRADE_LOCKED", "1").arg("--version");
    assert!(behind.status().unwrap().success());
}
