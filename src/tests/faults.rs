//! Files that cannot be read or written end in an error, never in half of a change.

use super::{run_mock, temp_dir, MockOps};
use crate::manifest::sha256_file;
use crate::recovery::{upgrade_recovery_from_file, verify_staged_recovery_file, RecoveryPaths};
use crate::runtime::SystemOps;
use crate::sysupdate::{set_boot_default_with, trigger_reboot_with};
use crate::version::compare_versions;
use std::fs;

#[test]
fn what_cannot_be_read_or_run_is_an_error() {
    let dir = temp_dir("unread");
    assert!(compare_versions("0.0.1", "not-a-version").is_err());
    assert!(sha256_file(&dir).is_err(), "a folder has no checksum");
    let gone = dir.join("does-not-exist");
    assert!(verify_staged_recovery_file(&gone, &"0".repeat(64)).is_err());
    let ops = MockOps::new(&dir);
    assert!(set_boot_default_with(&ops, "beonux_0.0.2.efi", false).is_err());
    assert!(trigger_reboot_with(&ops, false).is_err());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_status_names_a_recovery_system_that_is_there() {
    let dir = temp_dir("present");
    let mut ops = MockOps::new(&dir);
    let source = dir.join("src.efi");
    fs::write(&source, b"recovery-uki-bytes").unwrap();
    let sum = upgrade_recovery_from_file(&source, "0.0.2", None, &ops.recovery_paths(), false);
    assert_eq!(sum.unwrap().len(), 64);
    let release = "NAME=\"Beonux\"\nVERSION_ID=\"0.0.2\"\n";
    ops.files.insert("/etc/os-release".into(), release.into());
    let (status, said, _) = run_mock(&ops, &["beonux-upgrade", "status"]);
    assert_eq!(status, 0);
    assert!(said.contains("Recovery UKI:     present"));
    fs::remove_dir_all(&dir).unwrap();
}

/// A folder stands where each file of the recovery system belongs, one after the other.
#[test]
fn recovery_that_cannot_be_written_is_an_error() {
    let dir = temp_dir("unwritten");
    let source = dir.join("src.efi");
    fs::write(&source, b"recovery-uki-bytes").unwrap();
    for (at, blocked) in [
        "recovery/.staging/beonux-recovery.efi.part",
        "recovery/beonux-recovery.efi/keep",
        "recovery/version",
        "recovery/SHA256SUM",
        "entries/beonux-recovery.conf",
    ]
    .into_iter()
    .enumerate()
    {
        let disk = dir.join(at.to_string());
        fs::create_dir_all(disk.join(blocked)).unwrap();
        let paths = RecoveryPaths {
            recovery_dir: disk.join("recovery"),
            efi_entries_dir: disk.join("entries"),
        };
        let done = upgrade_recovery_from_file(&source, "0.0.2", None, &paths, false);
        assert!(done.is_err(), "{blocked}");
    }
    let paths = RecoveryPaths {
        recovery_dir: dir.join("recovery"),
        efi_entries_dir: source.join("entries"),
    };
    let done = upgrade_recovery_from_file(&source, "0.0.2", None, &paths, false);
    assert!(done.is_err(), "a file stands where the folder belongs");
    fs::remove_dir_all(&dir).unwrap();
}
