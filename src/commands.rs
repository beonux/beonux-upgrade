//! What each `beonux-upgrade` command does. Every function returns the exit code.

#![forbid(unsafe_code)]

use crate::cli::RecoveryAction;
use crate::failed::{failed_version, note_given_up, note_outcome, refused_offer, FailedVersion};
use crate::health::run_health_checks_with;
use crate::recovery::{inspect_recovery, upgrade_recovery_from_file};
use crate::runtime::SystemOps;
use crate::slots::{discover_slots, select_rollback_slot, BootAssessment};
use crate::second_signature::{Refusal, keep_only_listed, signed_list};
use crate::sysupdate::{run_sysupdate_with, set_boot_default_with, trigger_reboot_with};
use crate::trial::watch;
use crate::version::{json_escape, parse_os_release, ReleaseChannel};
use std::io::Write;
use std::path::Path;

fn read_os_meta(ops: &dyn SystemOps) -> (String, String, String) {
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

fn assessment_str(a: &BootAssessment) -> String {
    match a {
        BootAssessment::Good => "good".to_string(),
        BootAssessment::Pending {
            tries_left,
            tries_done,
        } => format!("pending({tries_left} left, {tries_done} done)"),
        BootAssessment::Failed { tries_done } => format!("failed({tries_done} tries)"),
    }
}

pub(crate) fn print_help<W: Write>(w: &mut W) {
    let _ = writeln!(
        w,
        "beonux-upgrade {} - Atomic A/B OS & Recovery Partition Upgrade Utility\n\n\
Usage:\n  \
  beonux-upgrade status [--json]\n  \
  beonux-upgrade check [--channel stable|testing] [--json] [--dry-run]\n  \
  beonux-upgrade apply [--version <ver>] [--dry-run] [--reboot]\n  \
  beonux-upgrade rollback [--dry-run] [--reboot]\n  \
  beonux-upgrade recovery status [--json]\n  \
  beonux-upgrade recovery upgrade --source <file> --version <ver> [--sha256 <hex>] [--dry-run]\n  \
  beonux-upgrade verify [--json]\n  \
  beonux-upgrade health\n  \
  beonux-upgrade note\n  \
  beonux-upgrade clean [--dry-run]",
        env!("CARGO_PKG_VERSION")
    );
}

pub(crate) fn run_status<W: Write>(ops: &dyn SystemOps, json: bool, stdout: &mut W) -> u8 {
    let (pretty, image_id, version) = read_os_meta(ops);
    let efi_dir = ops.efi_linux_dir();
    let slots = discover_slots(&efi_dir);
    let rec = inspect_recovery(&ops.recovery_paths());
    let failed = failed_version(ops);

    if json {
        let mut slots_json = String::from("[");
        for (i, s) in slots.iter().enumerate() {
            if i > 0 {
                slots_json.push(',');
            }
            slots_json.push_str(&format!(
                "{{\"filename\":\"{}\",\"image_id\":\"{}\",\"version\":\"{}\",\"state\":\"{}\"}}",
                json_escape(&s.filename),
                json_escape(&s.image_id),
                json_escape(&s.version),
                json_escape(&assessment_str(&s.assessment)),
            ));
        }
        slots_json.push(']');
        let rec_ver = rec
            .version
            .as_deref()
            .map(|v| format!("\"{}\"", json_escape(v)))
            .unwrap_or_else(|| "null".to_string());
        let _ = writeln!(
            stdout,
            "{{\"pretty_name\":\"{}\",\"image_id\":\"{}\",\"image_version\":\"{}\",\"slots\":{},\"failed\":{},\"recovery\":{{\"present\":{},\"version\":{},\"checksum_valid\":{}}}}}",
            json_escape(&pretty),
            json_escape(&image_id),
            json_escape(&version),
            slots_json,
            failed.map_or_else(|| "null".to_string(), |f| format!(
                "{{\"version\":\"{}\",\"reason\":\"{}\"}}",
                json_escape(&f.version),
                json_escape(&f.reason)
            )),
            rec.present,
            rec_ver,
            rec.checksum_valid
        );
    } else {
        let _ = writeln!(stdout, "=== beonux A/B Upgrade Status ===");
        let _ = writeln!(stdout, "OS:               {pretty}");
        let _ = writeln!(stdout, "Image ID:         {image_id}");
        let _ = writeln!(stdout, "Running Version:  {version}");
        let _ = writeln!(stdout, "Boot Slots:       {}", slots.len());
        for s in &slots {
            let _ = writeln!(
                stdout,
                "  - {} ({}, {})",
                s.filename,
                s.version,
                assessment_str(&s.assessment)
            );
        }
        if let Some(failed) = &failed {
            print_output(stdout, &sentence(failed));
        }
        let _ = writeln!(
            stdout,
            "Recovery UKI:     {} (version={}, checksum_valid={})",
            if rec.present { "present" } else { "missing" },
            rec.version.as_deref().unwrap_or("none"),
            rec.checksum_valid
        );
    }
    0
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
    if let Err(err) = note_outcome(ops, &image_id, &running, outcome.as_ref().copied().map_err(String::as_str)) {
        fail(stderr, "health", &format!("{NOT_NOTED}: {err}"));
    }
    match outcome {
        Ok(()) => {
            let _ = writeln!(stdout, "This system passed its trial and can be kept.");
            0
        }
        Err(reason) => fail(stderr, "health", &reason),
    }
}

/// Look for a version that was given up. Every start does this, as `health` runs in a trial only.
pub(crate) fn run_note<E: Write>(ops: &dyn SystemOps, stderr: &mut E) -> u8 {
    let (_, image_id, running) = read_os_meta(ops);
    note_given_up(ops, &image_id, &running)
        .map_or_else(|err| fail(stderr, "note", &format!("{NOT_NOTED}: {err}")), |()| 0)
}

const NOT_NOTED: &str = "the failed version could not be noted";

/// Report a failed command and return its exit code.
fn fail<E: Write>(stderr: &mut E, command: &str, err: &str) -> u8 {
    let _ = writeln!(stderr, "beonux-upgrade {command}: {err}");
    1
}

/// Print the output of a command that worked, if it said anything.
fn print_output<W: Write>(stdout: &mut W, out: &str) {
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
fn sentence(failed: &FailedVersion) -> String {
    format!(
        "Version {} did not pass its trial on this computer ({}). It is not offered again.",
        failed.version, failed.reason
    )
}

/// The text of one field in the flat answer of systemd-sysupdate, or nothing.
fn json_text<'a>(answer: &'a str, field: &str) -> &'a str {
    let after = answer.split_once(&format!("\"{field}\":\"")).map_or("", |(_, rest)| rest);
    after.split('"').next().unwrap_or_default()
}

pub(crate) fn run_check<W: Write, E: Write>(
    ops: &dyn SystemOps,
    channel: ReleaseChannel,
    json: bool,
    dry_run: bool,
    stdout: &mut W,
    stderr: &mut E,
) -> u8 {
    let mut args = vec!["check-new"];
    if json {
        args.push("--json=short");
    }
    match run_sysupdate_with(ops, &args, dry_run) {
        Ok(out) if out.is_empty() => {
            let _ = writeln!(
                stdout,
                "Channel '{}' checked: system is up to date.",
                channel.as_str()
            );
            0
        }
        Ok(out) => {
            let candidate = if json { json_text(&out, "available") } else { out.as_str() };
            let running = read_os_meta(ops).2;
            match refused_offer(ops, &running, candidate) {
                Some(_) if json => print_output(stdout, "{\"available\":null}"),
                Some(failed) => print_output(stdout, &sentence(&failed)),
                None => print_output(stdout, &out),
            }
            0
        }
        Err(err) => fail(stderr, "check", &err),
    }
}

pub(crate) fn run_apply<W: Write, E: Write>(
    ops: &dyn SystemOps,
    version: Option<&str>,
    dry_run: bool,
    reboot: bool,
    stdout: &mut W,
    stderr: &mut E,
) -> u8 {
    let mut args = vec!["update"];
    args.extend(version);
    // A dry run asks nobody and writes nothing, so it has nothing to check.
    let list = match if dry_run { Ok(None) } else { signed_list(ops) } {
        Ok(list) => list,
        Err(why) => return refuse(stderr, &why),
    };
    if let Err(err) = run_sysupdate_with(ops, &args, dry_run).map(|out| print_output(stdout, &out)) {
        return fail(stderr, "apply", &err);
    }
    if let Some(list) = list {
        let (_, image_id, running) = read_os_meta(ops);
        if let Err(err) = keep_only_listed(ops, &image_id, &running, &list) {
            return refuse(stderr, &Refusal::NotSigned(err));
        }
    }
    reboot_if(ops, reboot, dry_run, stderr)
}

/// Say why the update is not installed: 3 for a signature that is not right, 4 for one that did not arrive.
fn refuse<E: Write>(stderr: &mut E, refusal: &Refusal) -> u8 {
    let (status, why) = match refusal {
        Refusal::NotSigned(why) => (3, why),
        Refusal::NotFetched(why) => (4, why),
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
        let reason = format!(
            "no older, verified copy of {image_id} to go back to (running {current_ver})"
        );
        return fail(stderr, "rollback", &reason);
    };
    match set_boot_default_with(ops, &target.filename, dry_run) {
        Ok(msg) => {
            let _ = writeln!(stdout, "Rollback target: {} ({})", target.filename, target.version);
            let _ = writeln!(stdout, "{msg}");
            reboot_if(ops, reboot, dry_run, stderr)
        }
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
                }
                Ok(digest) => {
                    let _ = writeln!(
                        stdout,
                        "Recovery partition upgraded to {version} (SHA-256: {digest})"
                    );
                    0
                }
                Err(err) => fail(stderr, "recovery upgrade", &err),
            }
        }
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
        }
        Err(err) => fail(stderr, "clean", &err),
    }
}
