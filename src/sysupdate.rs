//! `systemd-sysupdate`, `bootctl`, and reboot orchestration for `beonux-upgrade`.

#![forbid(unsafe_code)]

use crate::runtime::{HostOps, SystemOps};
use std::path::Path;

const SYSUPDATE_CANDIDATES: &[&str] = &[
    "/usr/lib/systemd/systemd-sysupdate",
    "/lib/systemd/systemd-sysupdate",
    "/usr/bin/systemd-sysupdate",
];

/// Locate the `systemd-sysupdate` binary using `ops`.
pub fn find_sysupdate_bin_with(ops: &dyn SystemOps) -> Option<&'static str> {
    SYSUPDATE_CANDIDATES
        .iter()
        .copied()
        .find(|p| ops.path_exists(Path::new(p)))
}

/// Locate the `systemd-sysupdate` binary on the live host.
pub fn find_sysupdate_bin() -> Option<&'static str> {
    find_sysupdate_bin_with(&HostOps)
}

/// Invoke `systemd-sysupdate` using `ops` (or preview in `--dry-run` mode).
pub fn run_sysupdate_with(
    ops: &dyn SystemOps,
    args: &[&str],
    dry_run: bool,
) -> Result<String, String> {
    let bin = find_sysupdate_bin_with(ops).unwrap_or("/usr/lib/systemd/systemd-sysupdate");
    if dry_run {
        return Ok(format!("[dry-run] {bin} {}", args.join(" ")));
    }
    let res = ops.exec(bin, args)?;
    if res.success {
        Ok(res.stdout)
    } else {
        let msg = if res.stderr.is_empty() {
            res.stdout
        } else {
            res.stderr
        };
        Err(format!("{bin} {} failed: {msg}", args.join(" ")))
    }
}

/// Invoke `systemd-sysupdate` on the live host.
pub fn run_sysupdate(args: &[&str], dry_run: bool) -> Result<String, String> {
    run_sysupdate_with(&HostOps, args, dry_run)
}

/// Switch `systemd-boot` default entry using `ops`.
pub fn set_boot_default_with(
    ops: &dyn SystemOps,
    uki_filename: &str,
    dry_run: bool,
) -> Result<String, String> {
    if dry_run {
        return Ok(format!("[dry-run] bootctl set-default {uki_filename}"));
    }
    let res = ops.exec("bootctl", &["set-default", uki_filename])?;
    if res.success {
        Ok(format!("bootctl default set to {uki_filename}"))
    } else {
        Err(format!("bootctl set-default failed: {}", res.stderr))
    }
}

/// Switch `systemd-boot` default entry on the live host.
pub fn set_boot_default(uki_filename: &str, dry_run: bool) -> Result<String, String> {
    set_boot_default_with(&HostOps, uki_filename, dry_run)
}

/// Trigger a clean system reboot using `ops` (skipped in `--dry-run`).
pub fn trigger_reboot_with(ops: &dyn SystemOps, dry_run: bool) -> Result<String, String> {
    if dry_run {
        return Ok("[dry-run] systemctl reboot".to_string());
    }
    let res = ops.exec("systemctl", &["reboot"])?;
    if res.success {
        Ok("reboot initiated".to_string())
    } else {
        Err("systemctl reboot returned non-zero exit status".to_string())
    }
}

/// Trigger a clean system reboot on the live host.
pub fn trigger_reboot(dry_run: bool) -> Result<String, String> {
    trigger_reboot_with(&HostOps, dry_run)
}
