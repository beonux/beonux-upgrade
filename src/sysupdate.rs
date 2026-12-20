//! `sysupdate.rs` module for `beonux-upgrade`.

#![forbid(unsafe_code)]

use std::path::Path;
use std::process::Command as ProcCommand;

/// Locate the `systemd-sysupdate` binary across standard FHS paths.
pub fn find_sysupdate_bin() -> Option<&'static str> {
    const CANDIDATES: &[&str] = &[
        "/usr/lib/systemd/systemd-sysupdate",
        "/lib/systemd/systemd-sysupdate",
        "systemd-sysupdate",
    ];
    for c in CANDIDATES {
        if c.starts_with('/') {
            if Path::new(c).is_file() {
                return Some(c);
            }
        } else if ProcCommand::new(c)
            .arg("--version")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
        {
            return Some(c);
        }
    }
    None
}

/// Run a `systemd-sysupdate` subcommand (or print the exact command in `--dry-run`).
pub fn run_sysupdate(args: &[&str], dry_run: bool) -> Result<String, String> {
    let bin = find_sysupdate_bin().unwrap_or("/usr/lib/systemd/systemd-sysupdate");
    if dry_run {
        return Ok(format!("[dry-run] {bin} {}", args.join(" ")));
    }
    let output = ProcCommand::new(bin)
        .args(args)
        .output()
        .map_err(|e| format!("failed to execute {bin}: {e}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if output.status.success() {
        Ok(stdout)
    } else {
        let msg = if stderr.is_empty() { stdout } else { stderr };
        Err(format!("{bin} {} failed: {msg}", args.join(" ")))
    }
}

/// Switch `systemd-boot` default entry to a verified rollback UKI filename.
pub fn set_boot_default(uki_filename: &str, dry_run: bool) -> Result<String, String> {
    if dry_run {
        return Ok(format!("[dry-run] bootctl set-default {uki_filename}"));
    }
    let output = ProcCommand::new("bootctl")
        .args(["set-default", uki_filename])
        .output()
        .map_err(|e| format!("failed to execute bootctl: {e}"))?;
    if output.status.success() {
        Ok(format!("bootctl default set to {uki_filename}"))
    } else {
        Err(format!(
            "bootctl set-default failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

/// Trigger a clean system reboot (skipped in `--dry-run`).
pub fn trigger_reboot(dry_run: bool) -> Result<String, String> {
    if dry_run {
        return Ok("[dry-run] systemctl reboot".to_string());
    }
    let status = ProcCommand::new("systemctl")
        .arg("reboot")
        .status()
        .map_err(|e| format!("failed to run systemctl reboot: {e}"))?;
    if status.success() {
        Ok("reboot initiated".to_string())
    } else {
        Err("systemctl reboot returned non-zero exit status".to_string())
    }
}
