//! The words on the command line.

#![forbid(unsafe_code)]

use std::path::PathBuf;

/// Recovery subcommand action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecoveryAction {
    /// Show the version that runs, those on the disk and the recovery system.
    Status {
        /// Emit structured JSON output.
        json: bool,
    },
    /// Replace the recovery system.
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
    /// Show the version that runs, those on the disk and the recovery system.
    Status {
        /// Emit structured JSON output.
        json: bool,
    },
    /// Look for a newer version.
    Check {
        /// Emit structured JSON output.
        json: bool,
        /// Preview actions without modifying the system.
        dry_run: bool,
    },
    /// Install a version beside the one that runs.
    Apply {
        /// Optional pinned target version.
        version: Option<String>,
        /// Preview actions without modifying the system.
        dry_run: bool,
        /// Trigger an automatic reboot on completion.
        reboot: bool,
    },
    /// Start the version before from now on.
    Rollback {
        /// Preview actions without modifying the system.
        dry_run: bool,
        /// Trigger reboot after rollback.
        reboot: bool,
    },
    /// Look at the recovery system, or replace it.
    Recovery(RecoveryAction),
    /// Show how well this computer has started.
    Verify {
        /// Emit structured JSON output.
        json: bool,
    },
    /// Decide whether the system that just started may be kept.
    Health,
    /// Write down a newer version that was started here and never approved.
    Note,
    /// Fetch the list of everything that the newest version is made of.
    Parts,
    /// Remove what is left of old versions.
    Clean {
        /// Preview cleanup without deleting artifacts.
        dry_run: bool,
    },
    /// Print the version.
    Version,
    /// Print the help.
    Help,
}

impl Command {
    /// Read the words behind the name of the program, which is the first one.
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
            "status" | "verify" | "clean" | "vacuum" => parse_one_flag(cmd, rest),
            "check" | "check-update" => parse_check(rest),
            "apply" | "update" => parse_apply(rest),
            "rollback" => parse_rollback(rest),
            "recovery" => parse_recovery(rest).map(Self::Recovery),
            "health" | "parts" | "note" => alone(cmd, rest),
            "-V" | "--version" | "version" => Ok(Self::Version),
            "-h" | "--help" | "help" => Ok(Self::Help),
            other => Err(format!("unknown command: {other}")),
        }
    }
}

/// A command that takes no arguments.
fn alone(cmd: &str, rest: &[String]) -> Result<Command, String> {
    match (rest.first(), cmd) {
        (Some(other), _) => Err(format!("unknown flag for {cmd}: {other}")),
        (None, "health") => Ok(Command::Health),
        (None, "parts") => Ok(Command::Parts),
        (None, _) => Ok(Command::Note),
    }
}

/// A command that takes one optional flag.
fn parse_one_flag(cmd: &str, rest: &[String]) -> Result<Command, String> {
    match cmd {
        "status" => parse_flag(cmd, "--json", rest).map(|json| Command::Status { json }),
        "verify" => parse_flag(cmd, "--json", rest).map(|json| Command::Verify { json }),
        _ => parse_flag("clean", "--dry-run", rest).map(|dry_run| Command::Clean { dry_run }),
    }
}

/// Whether the one flag that a command takes is there. Any other word is an error.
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
    let mut json = false;
    let mut dry_run = false;
    for arg in rest {
        match arg.as_str() {
            "--json" => json = true,
            "--dry-run" => dry_run = true,
            other => return Err(format!("unknown flag for check: {other}")),
        }
    }
    Ok(Command::Check { json, dry_run })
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
    let source = source.ok_or("recovery upgrade requires --source <path>");
    let version = version.ok_or("recovery upgrade requires --version <ver>");
    recovery_upgrade(source, version, sha256, dry_run).map_err(str::to_string)
}

/// The replacement of the recovery system, when both words that it needs are there.
fn recovery_upgrade(
    source: Result<String, &'static str>,
    version: Result<String, &'static str>,
    sha256: Option<String>,
    dry_run: bool,
) -> Result<RecoveryAction, &'static str> {
    Ok(RecoveryAction::Upgrade {
        source: PathBuf::from(source?),
        version: version?,
        sha256,
        dry_run,
    })
}
