//! `cli.rs` module for `beonux-upgrade`.

#![forbid(unsafe_code)]

use crate::version::ReleaseChannel;
use std::path::PathBuf;

/// Recovery subcommand action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecoveryAction {
    /// Variant of `beonux-upgrade` enum.
    Status {
        /// Emit structured JSON output.
        /// Emit structured JSON output.
        json: bool,
    },
    /// Variant of `beonux-upgrade` enum.
    Upgrade {
        /// Path to the recovery UKI image file.
        source: PathBuf,
        /// Version label for the recovery image.
        version: String,
        /// Optional expected SHA-256 hex digest.
        sha256: Option<String>,
        /// Preview actions without modifying the system.
        dry_run: bool,
    },
}

/// Parsed `beonux-upgrade` CLI command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Variant of `beonux-upgrade` enum.
    Status {
        /// Emit structured JSON output.
        /// Emit structured JSON output.
        json: bool,
    },
    /// Variant of `beonux-upgrade` enum.
    Check {
        /// Release channel to query.
        channel: ReleaseChannel,
        /// Emit structured JSON output.
        json: bool,
        /// Preview actions without modifying the system.
        dry_run: bool,
    },
    /// Variant of `beonux-upgrade` enum.
    Apply {
        /// Optional pinned target version.
        version: Option<String>,
        /// Preview actions without modifying the system.
        dry_run: bool,
        /// Trigger an automatic reboot on completion.
        reboot: bool,
    },
    /// Variant of `beonux-upgrade` enum.
    Rollback {
        /// Preview actions without modifying the system.
        dry_run: bool,
        /// Trigger reboot after rollback.
        reboot: bool,
    },
    /// Variant of `beonux-upgrade` enum.
    Recovery(RecoveryAction),
    /// Variant of `beonux-upgrade` enum.
    Verify {
        /// Emit structured JSON output.
        json: bool,
    },
    /// Decide whether the system that just started may be kept.
    Health,
    /// Write down a newer version that was started here and never approved.
    Note,
    /// Variant of `beonux-upgrade` enum.
    Clean {
        /// Preview cleanup without deleting artifacts.
        dry_run: bool,
    },
    /// Variant of `beonux-upgrade` enum.
    Version,
    /// Variant of `beonux-upgrade` enum.
    Help,
}

impl Command {
    /// Public API item in `beonux-upgrade`.
    pub fn parse<I, S>(args: I) -> Result<Self, String>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let all: Vec<String> = args.into_iter().map(|s| s.as_ref().to_string()).collect();
        Self::parse_owned(&all)
    }

    fn parse_owned(all: &[String]) -> Result<Self, String> {
        let Some(cmd) = all.get(1) else {
            return Ok(Self::Help);
        };
        let rest = &all[2..];

        match cmd.as_str() {
            "status" => parse_flag("status", "--json", rest).map(|json| Self::Status { json }),
            "check" | "check-update" => parse_check(rest),
            "apply" | "update" => parse_apply(rest),
            "rollback" => parse_rollback(rest),
            "recovery" => parse_recovery(rest).map(Self::Recovery),
            "verify" => parse_flag("verify", "--json", rest).map(|json| Self::Verify { json }),
            "health" => alone("health", rest, Self::Health),
            "note" => alone("note", rest, Self::Note),
            "clean" | "vacuum" => {
                parse_flag("clean", "--dry-run", rest).map(|dry_run| Self::Clean { dry_run })
            },
            "-V" | "--version" | "version" => Ok(Self::Version),
            "-h" | "--help" | "help" => Ok(Self::Help),
            other => Err(format!("unknown command: {other}")),
        }
    }
}

/// A command that takes no arguments.
fn alone(cmd: &str, rest: &[String], command: Command) -> Result<Command, String> {
    match rest.first() {
        Some(other) => Err(format!("unknown flag for {cmd}: {other}")),
        None => Ok(command),
    }
}

/// Read the arguments of a command that takes one optional flag.
fn parse_flag(cmd: &str, flag: &str, rest: &[String]) -> Result<bool, String> {
    match rest.iter().find(|a| *a != flag) {
        Some(other) => Err(format!("unknown flag for {cmd}: {other}")),
        None => Ok(!rest.is_empty()),
    }
}

/// Take the value that follows a flag.
fn value(args: &mut std::slice::Iter<'_, String>, missing: &str) -> Result<String, String> {
    args.next().cloned().ok_or_else(|| missing.to_string())
}

fn parse_check(rest: &[String]) -> Result<Command, String> {
    let mut channel = ReleaseChannel::Stable;
    let mut json = false;
    let mut dry_run = false;
    let mut args = rest.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--json" => json = true,
            "--dry-run" => dry_run = true,
            "--channel" => {
                let val = value(&mut args, "--channel requires a value")?;
                channel =
                    ReleaseChannel::parse(&val).ok_or_else(|| format!("unknown channel: {val}"))?;
            },
            other => return Err(format!("unknown flag for check: {other}")),
        }
    }
    Ok(Command::Check {
        channel,
        json,
        dry_run,
    })
}

fn parse_apply(rest: &[String]) -> Result<Command, String> {
    let mut version = None;
    let mut dry_run = false;
    let mut reboot = false;
    let mut args = rest.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--dry-run" => dry_run = true,
            "--reboot" => reboot = true,
            "--version" => version = Some(value(&mut args, "--version requires a value")?),
            other => return Err(format!("unknown flag for apply: {other}")),
        }
    }
    Ok(Command::Apply {
        version,
        dry_run,
        reboot,
    })
}

fn parse_rollback(rest: &[String]) -> Result<Command, String> {
    let mut dry_run = false;
    let mut reboot = false;
    for arg in rest {
        match arg.as_str() {
            "--dry-run" => dry_run = true,
            "--reboot" => reboot = true,
            other => return Err(format!("unknown flag for rollback: {other}")),
        }
    }
    Ok(Command::Rollback { dry_run, reboot })
}

fn parse_recovery(rest: &[String]) -> Result<RecoveryAction, String> {
    let Some(sub) = rest.first() else {
        return Ok(RecoveryAction::Status { json: false });
    };
    match sub.as_str() {
        "status" | "check" => {
            let json = rest[1..].iter().any(|a| a == "--json");
            Ok(RecoveryAction::Status { json })
        },
        "upgrade" => parse_recovery_upgrade(&rest[1..]),
        other => Err(format!("unknown recovery subcommand: {other}")),
    }
}

fn parse_recovery_upgrade(rest: &[String]) -> Result<RecoveryAction, String> {
    let mut source = None;
    let mut version = None;
    let mut sha256 = None;
    let mut dry_run = false;
    let mut args = rest.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--source" => source = Some(value(&mut args, "--source requires a path")?),
            "--version" => version = Some(value(&mut args, "--version requires a version")?),
            "--sha256" => sha256 = Some(value(&mut args, "--sha256 requires a digest")?),
            "--dry-run" => dry_run = true,
            other => return Err(format!("unknown flag for recovery upgrade: {other}")),
        }
    }
    Ok(RecoveryAction::Upgrade {
        source: PathBuf::from(source.ok_or("recovery upgrade requires --source <path>")?),
        version: version.ok_or("recovery upgrade requires --version <ver>")?,
        sha256,
        dry_run,
    })
}
