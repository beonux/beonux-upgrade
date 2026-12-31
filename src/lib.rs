//! Memory-safe A/B OS and recovery partition upgrade library for `beonux`.

#![forbid(unsafe_code)]
#![deny(clippy::all)]
#![warn(missing_docs)]

/// CLI argument parsing for `beonux-upgrade`.
pub mod cli;
/// What each `beonux-upgrade` command does.
pub mod commands;
/// The version that did not pass its trial, and why it is not offered again.
pub mod failed;
/// Boot and pre-upgrade health verification probes.
pub mod health;
/// Embedded 6-locale internationalization catalogs.
pub mod i18n;
/// Built-in FIPS 180-4 SHA-256 and `SHA256SUMS` manifest verification.
pub mod manifest;
/// Recovery partition inspection and atomic upgrade staging.
pub mod recovery;
/// Dependency-injected OS probe and process execution runtime.
pub mod runtime;
/// The second signature on an update, with ML-DSA.
pub mod second_signature;
/// `systemd-boot` A/B UKI slot discovery and rollback selection.
pub mod slots;
mod status;
/// `systemd-sysupdate`, `bootctl`, and reboot orchestration.
pub mod sysupdate;
/// The trial a new system must pass before it is kept.
pub mod trial;
/// Dotted numeric version ordering, `os-release` parsing, and JSON escaping.
pub mod version;

use crate::cli::Command;
use crate::runtime::SystemOps;
use std::io::Write;

/// Execute the `beonux-upgrade` CLI against `ops` and output streams, returning a POSIX exit code.
pub fn execute_cli_with<I, A, W, E>(
    args: I,
    ops: &dyn SystemOps,
    stdout: &mut W,
    stderr: &mut E,
) -> u8
where
    I: IntoIterator<Item = A>,
    A: AsRef<str>,
    W: Write,
    E: Write,
{
    let raw: Vec<String> = args.into_iter().map(|s| s.as_ref().to_string()).collect();
    execute_cli_owned(&raw, ops, stdout, stderr)
}

fn execute_cli_owned<W: Write, E: Write>(
    raw: &[String],
    ops: &dyn SystemOps,
    stdout: &mut W,
    stderr: &mut E,
) -> u8 {
    match Command::parse(raw) {
        Ok(Command::Version) => {
            let _ = writeln!(stdout, "beonux-upgrade {}", env!("CARGO_PKG_VERSION"));
            0
        },
        Ok(Command::Help) => {
            commands::print_help(stdout);
            0
        },
        Ok(Command::Status { json }) => status::run_status(ops, json, stdout),
        Ok(Command::Verify { json }) => commands::run_verify(ops, json, stdout),
        Ok(Command::Health) => commands::run_health(ops, stdout, stderr),
        Ok(Command::Note) => commands::run_note(ops, stderr),
        Ok(Command::Check {
            channel,
            json,
            dry_run,
        }) => commands::run_check(ops, channel, json, dry_run, stdout, stderr),
        Ok(Command::Apply {
            version,
            dry_run,
            reboot,
        }) => commands::run_apply(ops, version.as_deref(), dry_run, reboot, stdout, stderr),
        Ok(Command::Rollback { dry_run, reboot }) => {
            commands::run_rollback(ops, dry_run, reboot, stdout, stderr)
        },
        Ok(Command::Recovery(action)) => commands::run_recovery(ops, &action, stdout, stderr),
        Ok(Command::Clean { dry_run }) => commands::run_clean(ops, dry_run, stdout, stderr),
        Err(err) => {
            let _ = writeln!(stderr, "beonux-upgrade: {err}");
            1
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::RecoveryAction;
    use crate::health::{
        count_non_loopback_sockets, run_health_checks_with, run_live_health_checks,
    };
    use crate::i18n::{extract_placeholders, format_message, translate, Locale, MessageKey};
    use crate::manifest::{
        parse_sha256sums, resolve_latest_bundle, sha256_bytes, verify_file_checksum, Sha256,
    };
    use crate::recovery::{
        inspect_recovery, render_recovery_loader_entry, upgrade_recovery_from_file,
        verify_staged_recovery_file, RecoveryPaths,
    };
    use crate::runtime::{CmdResult, HostOps};
    use crate::slots::{discover_slots, parse_uki_slot, select_rollback_slot, BootAssessment};
    use crate::sysupdate::{
        find_sysupdate_bin, run_sysupdate, set_boot_default, set_boot_default_with, trigger_reboot,
        trigger_reboot_with,
    };
    use crate::version::{compare_versions, json_escape, parse_os_release, ReleaseChannel};
    use std::cell::Cell;
    use std::cmp::Ordering;
    use std::collections::HashMap;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    pub(crate) fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("beonux-upgrade-test-{tag}-{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// What a mocked command prints at a given second, or `None` if it fails.
    pub(crate) type Timeline = Box<dyn Fn(u32, &[&str]) -> Option<String>>;

    pub(crate) struct MockOps {
        /// Seconds waited so far.
        pub(crate) now: Cell<u32>,
        /// Answers every command when set, in place of `cmds`.
        pub(crate) timeline: Option<Timeline>,
        pub(crate) files: HashMap<PathBuf, String>,
        paths: Vec<PathBuf>,
        cmds: HashMap<(String, Vec<String>), Result<CmdResult, String>>,
        efi_dir: PathBuf,
        rec_paths: RecoveryPaths,
    }

    impl MockOps {
        pub(crate) fn new(root: &Path) -> Self {
            Self {
                now: Cell::new(0),
                timeline: None,
                files: HashMap::new(),
                paths: Vec::new(),
                cmds: HashMap::new(),
                efi_dir: root.join("efi/EFI/Linux"),
                rec_paths: RecoveryPaths {
                    recovery_dir: root.join("recovery"),
                    efi_entries_dir: root.join("efi/loader/entries"),
                },
            }
        }

        pub(crate) fn set_cmd(&mut self, bin: &str, args: &[&str], res: Result<CmdResult, String>) {
            self.cmds.insert(
                (
                    bin.to_string(),
                    args.iter().map(|s| (*s).to_string()).collect(),
                ),
                res,
            );
        }
    }

    impl SystemOps for MockOps {
        fn read_file(&self, path: &Path) -> Option<String> {
            self.files.get(path).cloned()
        }

        fn path_exists(&self, path: &Path) -> bool {
            self.paths.iter().any(|p| p == path)
        }

        fn exec(&self, bin: &str, args: &[&str]) -> Result<CmdResult, String> {
            if let Some(timeline) = &self.timeline {
                let answer = timeline(self.now.get(), args);
                return Ok(CmdResult {
                    success: answer.is_some(),
                    stdout: answer.unwrap_or_default(),
                    stderr: String::new(),
                });
            }
            let key = (
                bin.to_string(),
                args.iter().map(|s| (*s).to_string()).collect(),
            );
            self.cmds
                .get(&key)
                .cloned()
                .unwrap_or_else(|| Err(format!("unmocked command: {bin}")))
        }

        fn wait_one_second(&self) {
            self.now.set(self.now.get() + 1);
        }

        fn efi_linux_dir(&self) -> PathBuf {
            self.efi_dir.clone()
        }

        fn failed_version_file(&self) -> PathBuf {
            self.efi_dir.join("../../../var/failed-version")
        }

        fn recovery_paths(&self) -> RecoveryPaths {
            self.rec_paths.clone()
        }
    }

    pub(crate) fn run_mock(ops: &MockOps, args: &[&str]) -> (u8, String, String) {
        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = execute_cli_with(args, ops, &mut out, &mut err);
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    #[test]
    fn sha256_matches_the_examples_of_nist_whole_and_in_parts() {
        assert_eq!(
            sha256_bytes(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_bytes(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_bytes(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        // Exercise multi-block and >=56 byte padding wrap path
        let mut h = Sha256::default();
        h.update(b"abc");
        h.update(b"def");
        h.update(&[b'x'; 130]);
        assert_eq!(h.finalize_hex().len(), 64);
        assert_eq!(sha256_bytes(&[b'y'; 60]).len(), 64);
    }

    #[test]
    fn versions_channels_and_system_files_are_read_exactly() {
        assert_eq!(
            ReleaseChannel::parse("stable"),
            Some(ReleaseChannel::Stable)
        );
        assert_eq!(
            ReleaseChannel::parse("release"),
            Some(ReleaseChannel::Stable)
        );
        assert_eq!(
            ReleaseChannel::parse("testing"),
            Some(ReleaseChannel::Testing)
        );
        assert_eq!(ReleaseChannel::parse("dev"), Some(ReleaseChannel::Testing));
        assert_eq!(ReleaseChannel::parse("nightly"), None);
        assert_eq!(ReleaseChannel::Stable.as_str(), "stable");
        assert_eq!(ReleaseChannel::Testing.as_str(), "testing");

        assert_eq!(compare_versions("0.0.1", "0.0.2").unwrap(), Ordering::Less);
        assert_eq!(
            compare_versions("0.0.999", "0.1.0").unwrap(),
            Ordering::Less
        );
        assert_eq!(
            compare_versions("0.1.0", "0.0.999").unwrap(),
            Ordering::Greater
        );
        assert_eq!(
            compare_versions("v0.1.0", "0.1.0").unwrap(),
            Ordering::Equal
        );
        assert_eq!(compare_versions("1.0", "1.0.0").unwrap(), Ordering::Equal);
        assert_eq!(
            compare_versions("0.0.1-dev.1", "0.0.1-dev.2").unwrap(),
            Ordering::Less
        );
        assert_eq!(
            compare_versions("0.0.1-dev.2", "0.0.1").unwrap(),
            Ordering::Less
        );
        assert_eq!(
            compare_versions("0.0.1", "0.0.1-dev.2").unwrap(),
            Ordering::Greater
        );
        assert!(compare_versions("", "0.0.1").is_err());
        assert!(compare_versions("0.0.abc", "0.0.1").is_err());
        assert!(compare_versions("0.0.1-dev.bad", "0.0.1").is_err());
        assert!(compare_versions("0.0.1", "0.0.1-dev.bad").is_err());

        let meta = parse_os_release("# c\n\nNAME=\"beonux\"\nBAD-KEY=1\n=no\nNOEQ\nID='beonux'\n");
        assert_eq!(meta.get("NAME").map(String::as_str), Some("beonux"));
        assert_eq!(meta.get("ID").map(String::as_str), Some("beonux"));

        assert_eq!(
            json_escape("a\"b\\c\nd\re\tf\x01"),
            "a\\\"b\\\\c\\nd\\re\\tf\\u0001"
        );
    }

    #[test]
    fn the_newest_complete_release_is_chosen_and_its_checksums_checked() {
        let d = "a".repeat(64);
        let manifest = format!(
            "# comment\n\n\
             {d}  beonux-znver4_0.0.1.efi\n\
             {d}  beonux-znver4_0.0.2.efi\n\
             {d}  beonux-znver4_0.0.1.efi\n\
             {d}  beonux-znver4_0.0.0.efi\n\
             {d} *beonux-znver4_0.0.2.usr.raw.zst\n\
             {d}  beonux-znver4_0.0.2.usr-verity.raw.zst\n\
             {d}  beonux-znver4_0.0.2.usr-verity-sig.raw.zst\n\
             {d}  other-file.txt\n"
        );
        let entries = parse_sha256sums(&manifest).unwrap();
        assert_eq!(entries.len(), 8);
        let bundle = resolve_latest_bundle(&entries, "beonux-znver4").unwrap();
        assert_eq!(bundle.version, "0.0.2");
        assert!(bundle.verity_sig.is_some());

        // Error branches in parse_sha256sums
        assert!(parse_sha256sums(&d).is_err());
        assert!(parse_sha256sums(&format!("{d}  a.efi extra")).is_err());
        assert!(parse_sha256sums("deadbeef  a.efi").is_err());
        assert!(parse_sha256sums(&format!("{d}  ../evil.efi")).is_err());
        assert!(parse_sha256sums(&format!("{d}  /etc/passwd")).is_err());
        assert!(parse_sha256sums(&format!("{d}  a\\b.efi")).is_err());
        assert!(parse_sha256sums(&format!("{d}  \x07a.efi")).is_err());
        assert!(parse_sha256sums(&format!("{d}  *")).is_err());

        // Error branches in resolve_latest_bundle
        assert!(resolve_latest_bundle(&[], "beonux-znver4").is_err());
        let only_uki = parse_sha256sums(&format!("{d}  beonux-znver4_0.0.3.efi\n")).unwrap();
        assert!(resolve_latest_bundle(&only_uki, "beonux-znver4").is_err());
        let missing_verity = parse_sha256sums(&format!(
            "{d}  beonux-znver4_0.0.3.efi\n{d}  beonux-znver4_0.0.3.usr.raw.zst\n"
        ))
        .unwrap();
        assert!(resolve_latest_bundle(&missing_verity, "beonux-znver4").is_err());

        let dir = temp_dir("verify");
        let f = dir.join("payload.bin");
        fs::write(&f, b"abc").unwrap();
        assert!(verify_file_checksum(
            &f,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        )
        .is_ok());
        assert!(verify_file_checksum(&f, &"0".repeat(64)).is_err());
        assert!(verify_file_checksum(&dir.join("missing.bin"), &"0".repeat(64)).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_rollback_chooses_an_older_system_that_started_well() {
        assert_eq!(parse_uki_slot("beonux.txt"), None);
        assert_eq!(parse_uki_slot("beonux_0.0.1+abc.efi"), None);
        assert_eq!(parse_uki_slot("beonux_0.0.1+2-xyz.efi"), None);
        assert_eq!(parse_uki_slot("no-underscore.efi"), None);
        assert_eq!(parse_uki_slot("_0.0.1.efi"), None);
        assert_eq!(parse_uki_slot("beonux_.efi"), None);
        assert_eq!(parse_uki_slot("beonux_badver.efi"), None);

        let p_nodash = parse_uki_slot("beonux-znver4_0.0.2+3.efi").unwrap();
        assert_eq!(
            p_nodash.assessment,
            BootAssessment::Pending {
                tries_left: 3,
                tries_done: 0
            }
        );

        let dir = temp_dir("slots");
        assert!(discover_slots(&dir.join("missing")).is_empty());
        fs::write(dir.join("beonux-znver4_0.0.1.efi"), b"").unwrap();
        fs::write(dir.join("beonux-znver4_0.0.1+2-0.efi"), b"").unwrap();
        fs::write(dir.join("beonux-znver4_0.0.2+3-0.efi"), b"").unwrap();
        fs::write(dir.join("beonux-znver4_0.0.3+0-3.efi"), b"").unwrap();
        fs::write(dir.join("ignore.txt"), b"").unwrap();

        let slots = discover_slots(&dir);
        assert_eq!(slots.len(), 4);
        let rb = select_rollback_slot(&slots, "beonux-znver4", "0.0.2").unwrap();
        assert_eq!(rb.assessment, BootAssessment::Good);
        let trials = [parse_uki_slot("beonux-v3_0.0.1-dev.18+3.efi").unwrap()];
        assert!(select_rollback_slot(&trials, "beonux-v3", "0.0.1-dev.19").is_none());
        assert_eq!(rb.version, "0.0.1");
        assert!(select_rollback_slot(&slots, "other-id", "0.0.1").is_none());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn recovery_is_replaced_whole_or_not_at_all() {
        let _def = RecoveryPaths::default();
        let entry = render_recovery_loader_entry("0.0.1");
        assert!(entry.contains("0.0.1"));

        let dir = temp_dir("recovery");
        let paths = RecoveryPaths {
            recovery_dir: dir.join("recovery"),
            efi_entries_dir: dir.join("efi/entries"),
        };
        let empty = inspect_recovery(&paths);
        assert!(!empty.present && !empty.checksum_valid);

        assert!(
            upgrade_recovery_from_file(&dir.join("nope"), "0.0.1", None, &paths, false).is_err()
        );
        let src = dir.join("src.efi");
        fs::write(&src, b"recovery-uki-payload").unwrap();
        let digest = sha256_bytes(b"recovery-uki-payload");

        assert!(upgrade_recovery_from_file(&src, "  ", None, &paths, false).is_err());
        assert!(upgrade_recovery_from_file(&src, "0.0.1\n", None, &paths, false).is_err());
        assert!(
            upgrade_recovery_from_file(&src, "0.0.1", Some(&"0".repeat(64)), &paths, false)
                .is_err()
        );
        assert_eq!(
            upgrade_recovery_from_file(&src, "0.0.1", Some(&digest), &paths, true).unwrap(),
            digest
        );
        assert_eq!(
            upgrade_recovery_from_file(&src, "0.0.1", Some(&digest), &paths, false).unwrap(),
            digest
        );
        let bad_staged = dir.join("corrupt.part");
        fs::write(&bad_staged, b"corrupt").unwrap();
        assert!(verify_staged_recovery_file(&bad_staged, &"0".repeat(64)).is_err());
        let blocker = dir.join("blocker_file");
        fs::write(&blocker, b"x").unwrap();
        let bad_paths = RecoveryPaths {
            recovery_dir: blocker.clone(),
            efi_entries_dir: dir.join("e"),
        };
        assert!(upgrade_recovery_from_file(&src, "0.0.1", None, &bad_paths, false).is_err());
        let st = inspect_recovery(&paths);
        assert!(st.present && st.checksum_valid && st.version.as_deref() == Some("0.0.1"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn every_command_is_read_and_a_wrong_one_is_refused() {
        assert_eq!(Command::parse(["beonux-upgrade"]).unwrap(), Command::Help);
        assert_eq!(
            Command::parse(["beonux-upgrade", "help"]).unwrap(),
            Command::Help
        );
        assert_eq!(
            Command::parse(["beonux-upgrade", "--version"]).unwrap(),
            Command::Version
        );
        assert_eq!(
            Command::parse(["beonux-upgrade", "status", "--json"]).unwrap(),
            Command::Status { json: true }
        );
        assert!(Command::parse(["beonux-upgrade", "status", "--bad"]).is_err());

        assert_eq!(
            Command::parse([
                "beonux-upgrade",
                "check",
                "--json",
                "--dry-run",
                "--channel",
                "testing"
            ])
            .unwrap(),
            Command::Check {
                channel: ReleaseChannel::Testing,
                json: true,
                dry_run: true
            }
        );
        assert!(Command::parse(["beonux-upgrade", "check", "--channel"]).is_err());
        assert!(Command::parse(["beonux-upgrade", "check", "--channel", "bogus"]).is_err());
        assert!(Command::parse(["beonux-upgrade", "check", "--bad"]).is_err());

        assert_eq!(
            Command::parse([
                "beonux-upgrade",
                "apply",
                "--dry-run",
                "--reboot",
                "--version",
                "0.0.2"
            ])
            .unwrap(),
            Command::Apply {
                version: Some("0.0.2".into()),
                dry_run: true,
                reboot: true
            }
        );
        assert!(Command::parse(["beonux-upgrade", "apply", "--version"]).is_err());
        assert!(Command::parse(["beonux-upgrade", "apply", "--bad"]).is_err());

        assert_eq!(
            Command::parse(["beonux-upgrade", "rollback", "--dry-run", "--reboot"]).unwrap(),
            Command::Rollback {
                dry_run: true,
                reboot: true
            }
        );
        assert!(Command::parse(["beonux-upgrade", "rollback", "--bad"]).is_err());

        assert_eq!(
            Command::parse(["beonux-upgrade", "recovery"]).unwrap(),
            Command::Recovery(RecoveryAction::Status { json: false })
        );
        assert_eq!(
            Command::parse(["beonux-upgrade", "recovery", "status", "--json"]).unwrap(),
            Command::Recovery(RecoveryAction::Status { json: true })
        );
        assert_eq!(
            Command::parse([
                "beonux-upgrade",
                "recovery",
                "upgrade",
                "--source",
                "/tmp/a.efi",
                "--version",
                "0.0.1",
                "--sha256",
                "abc",
                "--dry-run"
            ])
            .unwrap(),
            Command::Recovery(RecoveryAction::Upgrade {
                source: PathBuf::from("/tmp/a.efi"),
                version: "0.0.1".into(),
                sha256: Some("abc".into()),
                dry_run: true
            })
        );
        assert!(Command::parse(["beonux-upgrade", "recovery", "upgrade", "--source"]).is_err());
        assert!(Command::parse(["beonux-upgrade", "recovery", "upgrade", "--version"]).is_err());
        assert!(Command::parse(["beonux-upgrade", "recovery", "upgrade", "--sha256"]).is_err());
        assert!(Command::parse(["beonux-upgrade", "recovery", "upgrade", "--bad"]).is_err());
        assert!(Command::parse(["beonux-upgrade", "recovery", "upgrade"]).is_err());
        assert!(Command::parse([
            "beonux-upgrade",
            "recovery",
            "upgrade",
            "--source",
            "/tmp/a"
        ])
        .is_err());
        assert!(Command::parse(["beonux-upgrade", "recovery", "bogus"]).is_err());

        assert_eq!(
            Command::parse(["beonux-upgrade", "verify", "--json"]).unwrap(),
            Command::Verify { json: true }
        );
        assert!(Command::parse(["beonux-upgrade", "verify", "--bad"]).is_err());

        assert_eq!(
            Command::parse(["beonux-upgrade", "clean", "--dry-run"]).unwrap(),
            Command::Clean { dry_run: true }
        );
        assert!(Command::parse(["beonux-upgrade", "clean", "--bad"]).is_err());
        assert!(Command::parse(["beonux-upgrade", "bogus"]).is_err());
    }

    #[test]
    fn every_command_runs_and_reports_a_failure() {
        let dir = temp_dir("exec");
        fs::create_dir_all(dir.join("efi/EFI/Linux")).unwrap();
        fs::write(dir.join("efi/EFI/Linux/beonux-znver4_0.0.1.efi"), b"").unwrap();
        fs::write(dir.join("efi/EFI/Linux/beonux-znver4_0.0.2+3-0.efi"), b"").unwrap();
        fs::write(dir.join("efi/EFI/Linux/beonux-znver4_0.0.3+0-3.efi"), b"").unwrap();

        let mut ops = MockOps::new(&dir);
        ops.files.insert(
            PathBuf::from("/usr/lib/os-release"),
            "PRETTY_NAME=\"beonux\"\nIMAGE_ID=beonux-znver4\nIMAGE_VERSION=0.0.2\n".into(),
        );
        ops.paths.push(PathBuf::from("/dev/mapper/usr"));
        ops.paths
            .push(PathBuf::from("/usr/lib/systemd/systemd-sysupdate"));
        let ok = |stdout: &str| {
            Ok(CmdResult {
                success: true,
                stdout: stdout.into(),
                stderr: String::new(),
            })
        };
        let fail = |stdout: &str, stderr: &str| {
            Ok(CmdResult {
                success: false,
                stdout: stdout.into(),
                stderr: stderr.into(),
            })
        };
        ops.set_cmd("systemctl", &["--failed", "--no-legend", "--plain"], ok(""));
        ops.set_cmd(
            "systemctl",
            &["is-active", "--quiet", "greetd.service"],
            ok(""),
        );
        ops.set_cmd(
            "systemctl",
            &["is-active", "--quiet", "nftables.service"],
            ok(""),
        );
        ops.set_cmd(
            "ss",
            &["-tulnH"],
            ok("tcp LISTEN 0 128 127.0.0.1:53 0.0.0.0:*\ntcp LISTEN 0 128 [::1]:631 [::]:*\nshort\n"),
        );

        assert_eq!(
            count_non_loopback_sockets("tcp LISTEN 0 128 0.0.0.0:22 0.0.0.0:*\nshort\n"),
            1
        );

        assert_eq!(run_mock(&ops, &["beonux-upgrade", "version"]).0, 0);
        assert_eq!(run_mock(&ops, &["beonux-upgrade", "help"]).0, 0);
        assert_eq!(run_mock(&ops, &["beonux-upgrade", "status"]).0, 0);
        assert_eq!(run_mock(&ops, &["beonux-upgrade", "status", "--json"]).0, 0);
        assert_eq!(run_mock(&ops, &["beonux-upgrade", "verify"]).0, 0);
        assert_eq!(run_mock(&ops, &["beonux-upgrade", "verify", "--json"]).0, 0);

        // Failing health & empty probe paths
        let empty_ops = MockOps::new(&dir.join("empty"));
        assert_eq!(run_mock(&empty_ops, &["beonux-upgrade", "verify"]).0, 1);
        assert_eq!(
            run_mock(&empty_ops, &["beonux-upgrade", "verify", "--json"]).0,
            1
        );
        assert_eq!(
            run_mock(&empty_ops, &["beonux-upgrade", "status", "--json"]).0,
            0
        );
        assert_eq!(run_mock(&empty_ops, &["beonux-upgrade", "status"]).0, 0);
        assert_eq!(run_mock(&empty_ops, &["beonux-upgrade", "rollback"]).0, 1);
        assert_eq!(run_mock(&empty_ops, &["beonux-upgrade", "bad-cmd"]).0, 1);

        // lsblk verity fallback path
        let mut lsblk_ops = MockOps::new(&dir);
        lsblk_ops.set_cmd("lsblk", &["-o", "NAME,TYPE"], ok("usr verity"));
        lsblk_ops.set_cmd(
            "systemctl",
            &["--failed", "--no-legend", "--plain"],
            ok("bad.service failed\n"),
        );
        let r = run_health_checks_with(&lsblk_ops);
        assert!(r.checks[0].passed && !r.checks[1].passed);

        // Check / Apply / Clean / Rollback success + error + reboot branches
        ops.set_cmd(
            "/usr/lib/systemd/systemd-sysupdate",
            &["check-new", "--json=short"],
            ok(""),
        );
        assert_eq!(run_mock(&ops, &["beonux-upgrade", "check", "--json"]).0, 0);
        ops.set_cmd(
            "/usr/lib/systemd/systemd-sysupdate",
            &["check-new", "--json=short"],
            ok("{\"available\":\"0.0.3\"}"),
        );
        assert_eq!(run_mock(&ops, &["beonux-upgrade", "check"]).0, 0);
        assert_eq!(
            run_mock(&ops, &["beonux-upgrade", "check", "--dry-run"]).0,
            0
        );
        ops.set_cmd(
            "/usr/lib/systemd/systemd-sysupdate",
            &["check-new", "--json=short"],
            fail("out-err", ""),
        );
        assert_eq!(run_mock(&ops, &["beonux-upgrade", "check"]).0, 1);
        ops.set_cmd(
            "/usr/lib/systemd/systemd-sysupdate",
            &["check-new", "--json=short"],
            fail("", "stderr-err"),
        );
        assert_eq!(run_mock(&ops, &["beonux-upgrade", "check"]).0, 1);

        ops.set_cmd(
            "/usr/lib/systemd/systemd-sysupdate",
            &["update", "0.0.3"],
            ok("updated"),
        );
        ops.set_cmd("systemctl", &["reboot"], ok(""));
        assert_eq!(
            run_mock(
                &ops,
                &["beonux-upgrade", "apply", "--version", "0.0.3", "--reboot"]
            )
            .0,
            0
        );
        assert_eq!(
            run_mock(&ops, &["beonux-upgrade", "apply", "--dry-run", "--reboot"]).0,
            0
        );
        ops.set_cmd("systemctl", &["reboot"], fail("", "denied"));
        assert_eq!(
            run_mock(
                &ops,
                &["beonux-upgrade", "apply", "--version", "0.0.3", "--reboot"]
            )
            .0,
            1
        );
        ops.set_cmd(
            "/usr/lib/systemd/systemd-sysupdate",
            &["update"],
            Err("missing".into()),
        );
        assert_eq!(run_mock(&ops, &["beonux-upgrade", "apply"]).0, 1);

        ops.set_cmd(
            "bootctl",
            &["set-default", "beonux-znver4_0.0.1.efi"],
            ok(""),
        );
        ops.set_cmd("systemctl", &["reboot"], ok(""));
        assert_eq!(
            run_mock(&ops, &["beonux-upgrade", "rollback", "--reboot"]).0,
            0
        );
        assert_eq!(
            run_mock(
                &ops,
                &["beonux-upgrade", "rollback", "--dry-run", "--reboot"]
            )
            .0,
            0
        );
        ops.set_cmd("systemctl", &["reboot"], fail("", "denied"));
        assert_eq!(
            run_mock(&ops, &["beonux-upgrade", "rollback", "--reboot"]).0,
            1
        );
        ops.set_cmd(
            "bootctl",
            &["set-default", "beonux-znver4_0.0.1.efi"],
            fail("", "efi locked"),
        );
        assert_eq!(run_mock(&ops, &["beonux-upgrade", "rollback"]).0, 1);

        ops.set_cmd("/usr/lib/systemd/systemd-sysupdate", &["update"], ok(""));
        assert_eq!(run_mock(&ops, &["beonux-upgrade", "apply"]).0, 0);
        ops.set_cmd(
            "bootctl",
            &["set-default", "beonux-znver4_0.0.1.efi"],
            ok(""),
        );
        assert_eq!(run_mock(&ops, &["beonux-upgrade", "rollback"]).0, 0);
        ops.set_cmd("/usr/lib/systemd/systemd-sysupdate", &["vacuum"], ok(""));
        assert_eq!(run_mock(&ops, &["beonux-upgrade", "clean"]).0, 0);
        ops.set_cmd(
            "/usr/lib/systemd/systemd-sysupdate",
            &["vacuum"],
            ok("cleaned"),
        );
        assert_eq!(run_mock(&ops, &["beonux-upgrade", "clean"]).0, 0);
        ops.set_cmd(
            "/usr/lib/systemd/systemd-sysupdate",
            &["vacuum"],
            fail("", "err"),
        );
        assert_eq!(run_mock(&ops, &["beonux-upgrade", "clean"]).0, 1);

        // Recovery CLI paths
        let rec_src = dir.join("rec.efi");
        fs::write(&rec_src, b"rec-data").unwrap();
        assert_eq!(
            run_mock(&ops, &["beonux-upgrade", "recovery", "status"]).0,
            0
        );
        assert_eq!(
            run_mock(&ops, &["beonux-upgrade", "recovery", "status", "--json"]).0,
            0
        );
        assert_eq!(
            run_mock(
                &ops,
                &[
                    "beonux-upgrade",
                    "recovery",
                    "upgrade",
                    "--source",
                    rec_src.to_str().unwrap(),
                    "--version",
                    "0.0.1",
                    "--dry-run"
                ]
            )
            .0,
            0
        );
        assert_eq!(
            run_mock(
                &ops,
                &[
                    "beonux-upgrade",
                    "recovery",
                    "upgrade",
                    "--source",
                    rec_src.to_str().unwrap(),
                    "--version",
                    "0.0.1"
                ]
            )
            .0,
            0
        );
        assert_eq!(
            run_mock(&ops, &["beonux-upgrade", "recovery", "status", "--json"]).0,
            0
        );
        assert_eq!(run_mock(&ops, &["beonux-upgrade", "status", "--json"]).0, 0);
        assert_eq!(
            run_mock(
                &ops,
                &[
                    "beonux-upgrade",
                    "recovery",
                    "upgrade",
                    "--source",
                    "/nonexistent-rec",
                    "--version",
                    "0.0.1"
                ]
            )
            .0,
            1
        );

        // Safe live HostOps dry-run / read-only smoke calls (never mutate host!)
        let host = HostOps;
        let _ = host.read_file(Path::new("/nonexistent-beonux-path"));
        assert!(!host.path_exists(Path::new("/nonexistent-beonux-path")));
        assert!(host.exec("uname", &["-s"]).unwrap().success);
        assert!(host.exec("nonexistent-beonux-bin", &[]).is_err());
        let started = std::time::Instant::now();
        host.wait_one_second();
        assert!(started.elapsed().as_secs() >= 1);
        let _ = host.efi_linux_dir();
        let _ = (host.recovery_paths(), host.failed_version_file());
        let _ = find_sysupdate_bin();
        assert!(run_sysupdate(&["check"], true).is_ok());
        assert!(set_boot_default("beonux_0.0.1.efi", true).is_ok());
        assert!(trigger_reboot(true).is_ok());
        let _ = run_live_health_checks();

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn six_languages_have_every_text_with_the_same_places() {
        assert_eq!(Locale::ALL.len(), 6);
        assert_eq!(Locale::parse("en_GB.UTF-8"), Some(Locale::EnGb));
        assert_eq!(Locale::parse("en_US.UTF-8"), Some(Locale::EnUs));
        assert_eq!(Locale::parse("fr-FR"), Some(Locale::FrFr));
        assert_eq!(Locale::parse("de_DE@euro"), Some(Locale::DeDe));
        assert_eq!(Locale::parse("es"), Some(Locale::EsEs));
        assert_eq!(Locale::parse("ja_JP.UTF-8"), Some(Locale::JaJp));
        assert_eq!(Locale::parse("C"), None);
        assert_eq!(
            Locale::from_env_vars(&[None, Some("C"), Some("fr")]),
            Locale::FrFr
        );
        assert_eq!(Locale::from_env_vars(&[None]), Locale::EnGb);
        for loc in Locale::ALL {
            assert!(!loc.code().is_empty());
            assert!(loc.posix().ends_with(".UTF-8"));
        }
        for key in MessageKey::ALL {
            let base = extract_placeholders(translate(Locale::EnGb, key));
            for loc in Locale::ALL {
                let text = translate(loc, key);
                assert!(!text.trim().is_empty());
                assert!(
                    !text.contains("Beonux"),
                    "capitalized brand in {loc:?}/{key:?}"
                );
                assert_eq!(
                    extract_placeholders(text),
                    base,
                    "placeholder mismatch {loc:?}/{key:?}"
                );
            }
        }
        assert_eq!(
            extract_placeholders("{0} {0} {x} {1} {999999999999999999999999999}"),
            vec![0, 1]
        );
        let msg = format_message(
            Locale::FrFr,
            MessageKey::UpdateAvailable,
            &["0.0.1", "0.0.2"],
        );
        assert!(msg.contains("0.0.1") && msg.contains("0.0.2"));
    }

    #[test]
    fn a_file_that_cannot_be_read_or_written_is_an_error() {
        use std::env;
        use std::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let tmp = env::temp_dir().join(format!(
            "beonux-upgrade-regions-{}-{}",
            std::process::id(),
            SEQ.fetch_add(1, AtomicOrdering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();

        // 1. version.rs:54 invalid second version
        assert!(compare_versions("0.0.1", "not-a-version").is_err());

        // 2. manifest.rs:163 read error (reading a directory returns EISDIR)
        assert!(crate::manifest::sha256_file(&tmp).is_err());

        // 3. recovery.rs:80 missing staged file
        assert!(
            verify_staged_recovery_file(&tmp.join("does-not-exist"), "0".repeat(64).as_str())
                .is_err()
        );

        // 4. sysupdate.rs:64 & 82 ops.exec Err propagation
        let ops_err = MockOps::new(&tmp);
        assert!(set_boot_default_with(&ops_err, "beonux_0.0.2.efi", false).is_err());
        assert!(trigger_reboot_with(&ops_err, false).is_err());

        // 5. lib.rs:140 run_status human text with present recovery image
        let mut ops_present = MockOps::new(&tmp);
        let src = tmp.join("src.efi");
        fs::write(&src, b"recovery-uki-bytes").unwrap();
        let rec_paths = ops_present.recovery_paths();
        let hash = upgrade_recovery_from_file(&src, "0.0.2", None, &rec_paths, false).unwrap();
        assert_eq!(hash.len(), 64);
        ops_present.files.insert(
            "/etc/os-release".into(),
            "NAME=\"Beonux\"\nVERSION_ID=\"0.0.2\"\n".into(),
        );
        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = execute_cli_with(
            ["beonux-upgrade", "status"],
            &ops_present,
            &mut out,
            &mut err,
        );
        assert_eq!(code, 0);
        let stdout_text = String::from_utf8(out).unwrap();
        assert!(stdout_text.contains("Recovery UKI:     present"));

        // 6. recovery.rs:96..112 commit_recovery_files filesystem error paths
        // 6a. efi_entries_dir cannot be created (parent is a regular file)
        let blocker_file = tmp.join("blocker");
        fs::write(&blocker_file, b"x").unwrap();
        let p_efi_err = RecoveryPaths {
            recovery_dir: tmp.join("rec_efi_err"),
            efi_entries_dir: blocker_file.join("entries"),
        };
        assert!(upgrade_recovery_from_file(&src, "0.0.2", None, &p_efi_err, false).is_err());

        // 6b. fs::copy fails when staged file target is a directory
        let rec_copy = tmp.join("rec_copy_err");
        fs::create_dir_all(rec_copy.join(".staging/beonux-recovery.efi.part")).unwrap();
        let p_copy_err = RecoveryPaths {
            recovery_dir: rec_copy,
            efi_entries_dir: tmp.join("entries_copy_err"),
        };
        assert!(upgrade_recovery_from_file(&src, "0.0.2", None, &p_copy_err, false).is_err());

        // 6c. fs::rename fails when final image path is a non-empty directory
        let rec_ren = tmp.join("rec_ren_err");
        fs::create_dir_all(rec_ren.join("beonux-recovery.efi/keep")).unwrap();
        let p_ren_err = RecoveryPaths {
            recovery_dir: rec_ren,
            efi_entries_dir: tmp.join("entries_ren_err"),
        };
        assert!(upgrade_recovery_from_file(&src, "0.0.2", None, &p_ren_err, false).is_err());

        // 6d. fs::write(version) fails when `version` is a directory
        let rec_ver = tmp.join("rec_ver_err");
        fs::create_dir_all(rec_ver.join("version")).unwrap();
        let p_ver_err = RecoveryPaths {
            recovery_dir: rec_ver,
            efi_entries_dir: tmp.join("entries_ver_err"),
        };
        assert!(upgrade_recovery_from_file(&src, "0.0.2", None, &p_ver_err, false).is_err());

        // 6e. fs::write(SHA256SUM) fails when `SHA256SUM` is a directory
        let rec_sha = tmp.join("rec_sha_err");
        fs::create_dir_all(rec_sha.join("SHA256SUM")).unwrap();
        let p_sha_err = RecoveryPaths {
            recovery_dir: rec_sha,
            efi_entries_dir: tmp.join("entries_sha_err"),
        };
        assert!(upgrade_recovery_from_file(&src, "0.0.2", None, &p_sha_err, false).is_err());

        // 6f. fs::write(beonux-recovery.conf) fails when conf target is a directory
        let entries_conf = tmp.join("entries_conf_err");
        fs::create_dir_all(entries_conf.join("beonux-recovery.conf")).unwrap();
        let p_conf_err = RecoveryPaths {
            recovery_dir: tmp.join("rec_conf_err"),
            efi_entries_dir: entries_conf,
        };
        assert!(upgrade_recovery_from_file(&src, "0.0.2", None, &p_conf_err, false).is_err());

        let _ = fs::remove_dir_all(&tmp);
    }
}
