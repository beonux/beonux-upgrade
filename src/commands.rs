//! What each `beonux-upgrade` command does. Every function returns the exit code.

#![forbid(unsafe_code)]

use crate::arrival::{start_files, Allowed};
use crate::cli::RecoveryAction;
use crate::failed::{note_given_up, note_outcome, refused_offer, FailedVersion};
use crate::health::run_health_checks_with;
use crate::manifest::ChecksumEntry;
use crate::recovery::{inspect_recovery, upgrade_recovery_from_file};
use crate::runtime::SystemOps;
use crate::second_signature::{signed_list, Refusal};
use crate::slots::{discover_slots, select_rollback_slot};
use crate::sysupdate::{
    run_sysupdate_with, set_boot_default_with, trigger_reboot_with, NOTHING_NEW, NOT_SIGNED,
    NOT_THERE,
};
use crate::trial::watch;
use crate::version::{is_plain_version, json_escape, parse_os_release};
use std::io::Write;
use std::path::Path;

pub(crate) fn read_os_meta(ops: &dyn SystemOps) -> (String, String, String) {
    let raw = ops
        .read_file(Path::new("/usr/lib/os-release"))
        .unwrap_or_default();
    let meta = parse_os_release(&raw);
    let pretty = meta
        .get("PRETTY_NAME")
        .cloned()
        .unwrap_or_else(|| "beonux".to_string());
    let image_id = meta
        .get("IMAGE_ID")
        .cloned()
        .unwrap_or_else(|| "beonux-znver4".to_string());
    let version = meta
        .get("IMAGE_VERSION")
        .cloned()
        .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string());
    (pretty, image_id, version)
}

pub(crate) fn run_verify<W: Write>(ops: &dyn SystemOps, json: bool, stdout: &mut W) -> u8 {
    let report = run_health_checks_with(ops);
    if json {
        let _ = writeln!(stdout, "{}", report.to_json());
    } else {
        let _ = writeln!(stdout, "=== beonux Health Verification ===");
        for c in &report.checks {
            let tag = if c.passed {
                "PASS"
            } else if c.required {
                "FAIL"
            } else {
                "WARN"
            };
            let _ = writeln!(stdout, "[{tag}] {:<22} {}", c.name, c.detail);
        }
    }
    if report.all_required_passed() {
        0
    } else {
        1
    }
}

pub(crate) fn run_health<W: Write, E: Write>(
    ops: &dyn SystemOps,
    stdout: &mut W,
    stderr: &mut E,
) -> u8 {
    let outcome = watch(ops);
    // The trial itself decides, also when the note cannot be written.
    let (_, image_id, running) = read_os_meta(ops);
    if let Err(err) = note_outcome(
        ops,
        &image_id,
        &running,
        outcome.as_ref().copied().map_err(String::as_str),
    ) {
        fail(stderr, "health", &format!("{NOT_NOTED}: {err}"));
    }
    match outcome {
        Ok(()) => {
            let _ = writeln!(stdout, "This system passed its trial and can be kept.");
            0
        },
        Err(reason) => fail(stderr, "health", &reason),
    }
}

/// Look for a version that was given up. Every start does this, as `health` runs in a trial only.
pub(crate) fn run_note<E: Write>(ops: &dyn SystemOps, stderr: &mut E) -> u8 {
    let (_, image_id, running) = read_os_meta(ops);
    note_given_up(ops, &image_id, &running).map_or_else(
        |err| fail(stderr, "note", &format!("{NOT_NOTED}: {err}")),
        |()| 0,
    )
}

const UP_TO_DATE: &str = "This system is up to date.";
const NOT_NOTED: &str = "the failed version could not be noted";

/// Report a failed command and return its exit code.
fn fail<E: Write>(stderr: &mut E, command: &str, err: &str) -> u8 {
    let _ = writeln!(stderr, "beonux-upgrade {command}: {err}");
    1
}

/// Print the output of a command that worked, if it said anything.
pub(crate) fn print_output<W: Write>(stdout: &mut W, out: &str) {
    if !out.is_empty() {
        let _ = writeln!(stdout, "{out}");
    }
}

fn reboot_if<E: Write>(ops: &dyn SystemOps, reboot: bool, dry_run: bool, stderr: &mut E) -> u8 {
    if !reboot {
        return 0;
    }
    match trigger_reboot_with(ops, dry_run) {
        Ok(_) => 0,
        Err(e) => fail(stderr, "reboot", &e),
    }
}

/// What a person reads about a version that is not offered again.
pub(crate) fn sentence(failed: &FailedVersion) -> String {
    format!(
        "Version {} did not pass its trial on this computer ({}). It is not offered again.",
        failed.version, failed.reason
    )
}

/// The text of one field in the flat answer of systemd-sysupdate, or nothing.
fn json_text<'a>(answer: &'a str, field: &str) -> &'a str {
    let after = answer
        .split_once(&format!("\"{field}\":\""))
        .map_or("", |(_, rest)| rest);
    after.split('"').next().unwrap_or_default()
}

/// What a person reads about the version in the answer. A version that failed here is not offered again.
fn offer(ops: &dyn SystemOps, answer: &str) -> Result<String, String> {
    if answer.is_empty() || answer.contains(NOTHING_NEW) {
        return Ok(String::new());
    }
    let candidate = json_text(answer, "available");
    // The version stands on the screen and goes into the next command, and one signature is not enough for that.
    if !is_plain_version(candidate) {
        return Err(format!(
            "systemd-sysupdate gave an unknown answer: {answer}"
        ));
    }
    let failed = refused_offer(ops, &read_os_meta(ops).2, candidate);
    Ok(failed.map_or_else(|| candidate.to_string(), |failed| sentence(&failed)))
}

/// The same for a program: the answer as it came, without a version that failed here.
fn offer_json(ops: &dyn SystemOps, answer: String) -> String {
    let candidate = json_text(&answer, "available");
    let failed = refused_offer(ops, &read_os_meta(ops).2, candidate);
    failed.map_or(answer, |_| format!("{{{NOTHING_NEW}}}"))
}

pub(crate) fn run_check<W: Write, E: Write>(
    ops: &dyn SystemOps,
    json: bool,
    dry_run: bool,
    stdout: &mut W,
    stderr: &mut E,
) -> u8 {
    let answer = run_sysupdate_with(ops, &["check-new", "--json=short"], dry_run);
    let said = answer.and_then(|answer| match (dry_run, json) {
        (true, _) => Ok(answer),
        (false, true) => Ok(offer_json(ops, answer)),
        (false, false) => offer(ops, &answer),
    });
    match said {
        Ok(said) if said.is_empty() => {
            let _ = writeln!(stdout, "{UP_TO_DATE}");
            0
        },
        Ok(said) => {
            print_output(stdout, &said);
            0
        },
        Err(err) => fail_check(stderr, json, &err),
    }
}

/// Says why nothing was found: 3 for a signature that is not right, which is no fault of the network.
/// Before the first release a person needs no technical lines.
fn fail_check<E: Write>(stderr: &mut E, json: bool, err: &str) -> u8 {
    if err.contains(NOT_SIGNED) {
        fail(stderr, "check", err);
        return 3;
    }
    if json || !err.contains(NOT_THERE) {
        return fail(stderr, "check", err);
    }
    fail(stderr, "check", "nothing is released yet");
    5
}

pub(crate) fn run_apply<W: Write, E: Write>(
    ops: &dyn SystemOps,
    version: Option<&str>,
    dry_run: bool,
    reboot: bool,
    stdout: &mut W,
    stderr: &mut E,
) -> u8 {
    // A dry run asks nobody and writes nothing, so it has nothing to check.
    let done = if dry_run {
        install(ops, version, true).map(Some)
    } else {
        signed_list(ops).and_then(|list| install_signed(ops, version, &list))
    };
    match done {
        Ok(Some(said)) => {
            print_output(stdout, &said);
            reboot_if(ops, reboot, dry_run, stderr)
        },
        Ok(None) => {
            let _ = writeln!(stdout, "{UP_TO_DATE}");
            0
        },
        Err(why) => refuse(stderr, &why),
    }
}

fn install(ops: &dyn SystemOps, version: Option<&str>, dry_run: bool) -> Result<String, Refusal> {
    let mut args = vec!["update"];
    args.extend(version);
    run_sysupdate_with(ops, &args, dry_run).map_err(Refusal::Failed)
}

/// Install exactly the version that the signed list allows, or nothing if there is no newer one.
fn install_signed(
    ops: &dyn SystemOps,
    asked: Option<&str>,
    list: &[ChecksumEntry],
) -> Result<Option<String>, Refusal> {
    let (_, image_id, running) = read_os_meta(ops);
    let allowed = Allowed {
        image_id: &image_id,
        running: &running,
        list,
    };
    let Some(version) = allowed.version(asked)? else {
        return Ok(None);
    };
    let folder = ops.efi_linux_dir();
    let before = start_files(&folder).map_err(Refusal::Failed)?;
    let done = install(ops, Some(&version), false);
    // An installation that broke off can have left a start file too.
    match allowed.keep_only_listed(&folder, &before, &version) {
        Err(why @ Refusal::NotSigned(_)) => Err(why),
        kept => done.and_then(|said| kept.map(|()| Some(said))),
    }
}

/// How the system says that a disk or a partition is full.
const FULL: &str = "No space left on device";

/// Say why the update is not installed: 3 for a signature that is not right, 4 for one that did not arrive,
/// 6 when there is no room.
pub(crate) fn refuse<E: Write>(stderr: &mut E, refusal: &Refusal) -> u8 {
    let (status, why) = match refusal {
        Refusal::NotSigned(why) => (3, why),
        Refusal::NotFetched(why) => (4, why),
        // The list can be exchanged between the search and the installation.
        Refusal::Failed(why) if why.contains(NOT_SIGNED) => (3, why),
        Refusal::Failed(why) if why.contains(FULL) => (6, why),
        Refusal::Failed(why) => (1, why),
    };
    fail(stderr, "apply", why);
    status
}

pub(crate) fn run_rollback<W: Write, E: Write>(
    ops: &dyn SystemOps,
    dry_run: bool,
    reboot: bool,
    stdout: &mut W,
    stderr: &mut E,
) -> u8 {
    let (_pretty, image_id, current_ver) = read_os_meta(ops);
    let slots = discover_slots(&ops.efi_linux_dir());
    let Some(target) = select_rollback_slot(&slots, &image_id, &current_ver) else {
        let reason =
            format!("no older, verified copy of {image_id} to go back to (running {current_ver})");
        fail(stderr, "rollback", &reason);
        return 5;
    };
    match set_boot_default_with(ops, &target.filename, dry_run) {
        Ok(msg) => {
            let _ = writeln!(
                stdout,
                "Rollback target: {} ({})",
                target.filename, target.version
            );
            let _ = writeln!(stdout, "{msg}");
            reboot_if(ops, reboot, dry_run, stderr)
        },
        Err(err) => fail(stderr, "rollback", &err),
    }
}

pub(crate) fn run_recovery<W: Write, E: Write>(
    ops: &dyn SystemOps,
    action: &RecoveryAction,
    stdout: &mut W,
    stderr: &mut E,
) -> u8 {
    match action {
        RecoveryAction::Status { json } => run_recovery_status(ops, *json, stdout),
        RecoveryAction::Upgrade {
            source,
            version,
            sha256,
            dry_run,
        } => {
            let paths = ops.recovery_paths();
            match upgrade_recovery_from_file(source, version, sha256.as_deref(), &paths, *dry_run) {
                Ok(digest) if *dry_run => {
                    let _ = writeln!(
                        stdout,
                        "[dry-run] Verified recovery source ({version}), SHA-256: {digest}"
                    );
                    0
                },
                Ok(digest) => {
                    let _ = writeln!(
                        stdout,
                        "Recovery partition upgraded to {version} (SHA-256: {digest})"
                    );
                    0
                },
                Err(err) => fail(stderr, "recovery upgrade", &err),
            }
        },
    }
}

fn run_recovery_status<W: Write>(ops: &dyn SystemOps, json: bool, stdout: &mut W) -> u8 {
    let rec = inspect_recovery(&ops.recovery_paths());
    if json {
        let version = rec
            .version
            .as_deref()
            .map(|v| format!("\"{}\"", json_escape(v)))
            .unwrap_or_else(|| "null".to_string());
        let _ = writeln!(
            stdout,
            "{{\"present\":{},\"version\":{version},\"checksum_valid\":{}}}",
            rec.present, rec.checksum_valid
        );
    } else {
        let _ = writeln!(stdout, "Recovery present: {}", rec.present);
        let _ = writeln!(
            stdout,
            "Recovery version: {}",
            rec.version.as_deref().unwrap_or("none")
        );
        let _ = writeln!(stdout, "SHA-256 valid:    {}", rec.checksum_valid);
    }
    0
}

/// Print the checked list of what the newest version is made of. System Settings reads it.
pub(crate) fn run_parts<W: Write, E: Write>(
    ops: &dyn SystemOps,
    stdout: &mut W,
    stderr: &mut E,
) -> u8 {
    match crate::parts::newest(ops) {
        Ok(list) => u8::from(stdout.write_all(list.as_bytes()).is_err()),
        Err(without) => {
            let (status, why) = without.told();
            let _ = writeln!(stderr, "beonux-upgrade: {why}");
            status
        },
    }
}

pub(crate) fn run_clean<W: Write, E: Write>(
    ops: &dyn SystemOps,
    dry_run: bool,
    stdout: &mut W,
    stderr: &mut E,
) -> u8 {
    match run_sysupdate_with(ops, &["vacuum"], dry_run) {
        Ok(out) => {
            print_output(stdout, &out);
            0
        },
        Err(err) => fail(stderr, "clean", &err),
    }
}
