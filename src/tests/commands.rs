//! Every command: how it is read, what it answers, and how it ends.

use super::{run_mock, temp_dir, MockOps};
use crate::cli::{Command, RecoveryAction};
use crate::health::{count_non_loopback_sockets, run_health_checks_with, run_live_health_checks};
use crate::runtime::{CmdResult, HostOps, SystemOps};
use crate::sysupdate::{find_sysupdate_bin, run_sysupdate, set_boot_default, trigger_reboot};
use std::fs;
use std::path::{Path, PathBuf};

const SYSUPDATE: &str = "/usr/lib/systemd/systemd-sysupdate";
const LOOK: &[&str] = &["check-new", "--json=short"];
const OLDER: &[&str] = &["set-default", "beonux-znver4_0.0.1.efi"];

fn read(words: &str) -> Result<Command, String> {
    Command::parse(["beonux-upgrade"].into_iter().chain(words.split(' ')))
}

#[test]
fn every_command_is_read() {
    let (yes, no) = (true, false);
    let recovery = |json| Command::Recovery(RecoveryAction::Status { json });
    assert_eq!(Command::parse(["beonux-upgrade"]).unwrap(), Command::Help);
    for (words, command) in [
        ("help", Command::Help),
        ("--version", Command::Version),
        ("status --json", Command::Status { json: yes }),
        (
            "check --json --dry-run",
            Command::Check {
                json: yes,
                dry_run: yes,
            },
        ),
        (
            "apply --dry-run --reboot --version 0.0.2",
            Command::Apply {
                version: Some("0.0.2".into()),
                dry_run: yes,
                reboot: yes,
            },
        ),
        (
            "rollback --dry-run --reboot",
            Command::Rollback {
                dry_run: yes,
                reboot: yes,
            },
        ),
        ("recovery", recovery(no)),
        ("recovery status --json", recovery(yes)),
        (
            "recovery upgrade --source /tmp/a.efi --version 0.0.1 --sha256 abc --dry-run",
            Command::Recovery(RecoveryAction::Upgrade {
                source: PathBuf::from("/tmp/a.efi"),
                version: "0.0.1".into(),
                sha256: Some("abc".into()),
                dry_run: yes,
            }),
        ),
        ("verify --json", Command::Verify { json: yes }),
        ("clean --dry-run", Command::Clean { dry_run: yes }),
    ] {
        assert_eq!(read(words).unwrap(), command, "{words}");
    }
}

#[test]
fn a_wrong_command_is_refused() {
    for words in [
        "bogus",
        "status --bad",
        "check --channel",
        "check --bad",
        "apply --version",
        "apply --bad",
        "rollback --bad",
        "recovery bogus",
        "recovery upgrade",
        "recovery upgrade --source",
        "recovery upgrade --version",
        "recovery upgrade --sha256",
        "recovery upgrade --bad",
        "recovery upgrade --source /tmp/a",
        "verify --bad",
        "clean --bad",
    ] {
        assert!(read(words).is_err(), "{words}");
    }
}

fn ok(stdout: &str) -> Result<CmdResult, String> {
    Ok(CmdResult {
        success: true,
        stdout: stdout.into(),
        stderr: String::new(),
    })
}

fn fail(stdout: &str, stderr: &str) -> Result<CmdResult, String> {
    Ok(CmdResult {
        success: false,
        stdout: stdout.into(),
        stderr: stderr.into(),
    })
}

/// A healthy computer with an older system, this one, and one that failed three times.
fn computer(dir: &Path) -> MockOps {
    let systems = dir.join("efi/EFI/Linux");
    fs::create_dir_all(&systems).unwrap();
    for name in ["0.0.1", "0.0.2+3-0", "0.0.3+0-3"] {
        fs::write(systems.join(format!("beonux-znver4_{name}.efi")), b"").unwrap();
    }
    let mut ops = MockOps::new(dir);
    ops.files.insert(
        PathBuf::from("/usr/lib/os-release"),
        "PRETTY_NAME=\"beonux\"\nIMAGE_ID=beonux-znver4\nIMAGE_VERSION=0.0.2\n".into(),
    );
    ops.paths.push(PathBuf::from("/dev/mapper/usr"));
    ops.paths.push(PathBuf::from(SYSUPDATE));
    ops.set_cmd("systemctl", &["--failed", "--no-legend", "--plain"], ok(""));
    for service in ["greetd.service", "nftables.service"] {
        ops.set_cmd("systemctl", &["is-active", "--quiet", service], ok(""));
    }
    let open =
        "tcp LISTEN 0 128 127.0.0.1:53 0.0.0.0:*\ntcp LISTEN 0 128 [::1]:631 [::]:*\nshort\n";
    ops.set_cmd("ss", &["-tulnH"], ok(open));
    ops
}

/// Run each command, and compare the status at its end.
fn ends(ops: &MockOps, status: u8, all: &[&str]) {
    for words in all {
        let mut line = vec!["beonux-upgrade"];
        line.extend(words.split(' '));
        assert_eq!(run_mock(ops, &line).0, status, "{words}");
    }
}

#[test]
fn a_healthy_computer_answers_and_an_empty_one_says_what_is_missing() {
    let dir = temp_dir("answers");
    let asked = [
        "version",
        "help",
        "status",
        "status --json",
        "verify",
        "verify --json",
    ];
    ends(&computer(&dir), 0, &asked);
    let empty = MockOps::new(&dir.join("empty"));
    ends(&empty, 0, &["status", "status --json"]);
    ends(
        &empty,
        1,
        &["verify", "verify --json", "rollback", "bad-cmd"],
    );
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_health_checks_see_the_disk_the_services_and_the_network() {
    let dir = temp_dir("health");
    let mut ops = MockOps::new(&dir);
    ops.set_cmd("lsblk", &["-o", "NAME,TYPE"], ok("usr verity"));
    let failed = ok("bad.service failed\n");
    ops.set_cmd("systemctl", &["--failed", "--no-legend", "--plain"], failed);
    let report = run_health_checks_with(&ops);
    assert!(report.checks[0].passed && !report.checks[1].passed);
    let open = "tcp LISTEN 0 128 0.0.0.0:22 0.0.0.0:*\nshort\n";
    assert_eq!(count_non_loopback_sockets(open), 1);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn looking_for_an_update_ends_as_systemd_does() {
    let dir = temp_dir("look");
    let mut ops = computer(&dir);
    ops.set_cmd(SYSUPDATE, LOOK, ok(""));
    ends(&ops, 0, &["check --json"]);
    ops.set_cmd(SYSUPDATE, LOOK, ok("{\"available\":\"0.0.3\"}"));
    ends(&ops, 0, &["check", "check --dry-run"]);
    for failure in [fail("out-err", ""), fail("", "stderr-err")] {
        ops.set_cmd(SYSUPDATE, LOOK, failure);
        ends(&ops, 1, &["check"]);
    }
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn an_update_restarts_only_when_it_is_installed() {
    let dir = temp_dir("apply");
    let mut ops = computer(&dir);
    ops.set_cmd(SYSUPDATE, &["update", "0.0.3"], ok("updated"));
    ops.set_cmd("systemctl", &["reboot"], ok(""));
    let whole = "apply --version 0.0.3 --reboot";
    ends(&ops, 0, &[whole, "apply --dry-run --reboot"]);
    ops.set_cmd("systemctl", &["reboot"], fail("", "denied"));
    ends(&ops, 1, &[whole]);
    ops.set_cmd(SYSUPDATE, &["update"], Err("missing".into()));
    ends(&ops, 1, &["apply"]);
    ops.set_cmd(SYSUPDATE, &["update"], ok(""));
    ends(&ops, 0, &["apply"]);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn going_back_chooses_the_older_system_or_says_why_not() {
    let dir = temp_dir("back");
    let mut ops = computer(&dir);
    ops.set_cmd("bootctl", OLDER, ok(""));
    ops.set_cmd("systemctl", &["reboot"], ok(""));
    let back = "rollback --reboot";
    ends(&ops, 0, &["rollback", back, "rollback --dry-run --reboot"]);
    ops.set_cmd("systemctl", &["reboot"], fail("", "denied"));
    ends(&ops, 1, &[back]);
    ops.set_cmd("bootctl", OLDER, fail("", "efi locked"));
    ends(&ops, 1, &["rollback"]);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn cleaning_ends_as_systemd_does() {
    let dir = temp_dir("clean");
    let mut ops = computer(&dir);
    for (answer, status) in [(ok(""), 0), (ok("cleaned"), 0), (fail("", "err"), 1)] {
        ops.set_cmd(SYSUPDATE, &["vacuum"], answer);
        ends(&ops, status, &["clean"]);
    }
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn recovery_is_shown_and_replaced_by_its_commands() {
    let dir = temp_dir("recovery-commands");
    let ops = computer(&dir);
    let source = dir.join("rec.efi");
    fs::write(&source, b"rec-data").unwrap();
    let replace = |from: &str| format!("recovery upgrade --version 0.0.1 --source {from}");
    let whole = replace(source.to_str().unwrap());
    let trial = format!("{whole} --dry-run");
    let shown = ["recovery status", "recovery status --json", "status --json"];
    ends(&ops, 0, &shown);
    ends(&ops, 0, &[&trial, &whole]);
    ends(&ops, 0, &shown);
    ends(&ops, 1, &[&replace("/nonexistent-rec")]);
    fs::remove_dir_all(&dir).unwrap();
}

/// Only what reads, or says what it would do: this runs on the computer of whoever tests.
#[test]
fn the_real_computer_is_only_looked_at() {
    let host = HostOps;
    let nowhere = Path::new("/nonexistent-beonux-path");
    assert!(host.read_file(nowhere).is_none());
    assert!(!host.path_exists(nowhere));
    assert!(host.exec("uname", &["-s"]).unwrap().success);
    assert!(host.exec("nonexistent-beonux-bin", &[]).is_err());
    let started = std::time::Instant::now();
    host.wait_one_second();
    assert!(started.elapsed().as_secs() >= 1);
    let _ = (host.efi_linux_dir(), host.recovery_paths());
    let _ = (host.failed_version_file(), find_sysupdate_bin());
    assert!(run_sysupdate(&["check"], true).is_ok());
    assert!(set_boot_default("beonux_0.0.1.efi", true).is_ok());
    assert!(trigger_reboot(true).is_ok());
    let _ = run_live_health_checks();
}
