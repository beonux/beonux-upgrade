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
    Rollback { /// Preview actions without modifying the system.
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
            "status" => {
                let mut json = false;
                for a in rest {
                    match a.as_str() {
                        "--json" => json = true,
                        other => return Err(format!("unknown flag for status: {other}")),
                    }
                }
                Ok(Self::Status { json })
            },
            "check" | "check-update" => {
                let mut channel = ReleaseChannel::Stable;
                let mut json = false;
                let mut dry_run = false;
                let mut i = 0;
                while i < rest.len() {
                    match rest[i].as_str() {
                        "--json" => json = true,
                        "--dry-run" => dry_run = true,
                        "--channel" => {
                            i += 1;
                            let val = rest.get(i).ok_or("--channel requires a value")?;
                            channel = ReleaseChannel::parse(val)
                                .ok_or_else(|| format!("unknown channel: {val}"))?;
                        },
                        other => return Err(format!("unknown flag for check: {other}")),
                    }
                    i += 1;
                }
                Ok(Self::Check {
                    channel,
                    json,
                    dry_run,
                })
            },
            "apply" | "update" => {
                let mut version = None;
                let mut dry_run = false;
                let mut reboot = false;
                let mut i = 0;
                while i < rest.len() {
                    match rest[i].as_str() {
                        "--dry-run" => dry_run = true,
                        "--reboot" => reboot = true,
                        "--version" => {
                            i += 1;
                            let val = rest.get(i).ok_or("--version requires a value")?;
                            version = Some(val.clone());
                        },
                        other => return Err(format!("unknown flag for apply: {other}")),
                    }
                    i += 1;
                }
                Ok(Self::Apply {
                    version,
                    dry_run,
                    reboot,
                })
            },
            "rollback" => {
                let mut dry_run = false;
                let mut reboot = false;
                for a in rest {
                    match a.as_str() {
                        "--dry-run" => dry_run = true,
                        "--reboot" => reboot = true,
                        other => return Err(format!("unknown flag for rollback: {other}")),
                    }
                }
                Ok(Self::Rollback { dry_run, reboot })
            },
            "recovery" => {
                let Some(sub) = rest.first() else {
                    return Ok(Self::Recovery(RecoveryAction::Status { json: false }));
                };
                match sub.as_str() {
                    "status" | "check" => {
                        let json = rest[1..].iter().any(|a| a == "--json");
                        Ok(Self::Recovery(RecoveryAction::Status { json }))
                    },
                    "upgrade" => {
                        let mut source: Option<PathBuf> = None;
                        let mut version: Option<String> = None;
                        let mut sha256: Option<String> = None;
                        let mut dry_run = false;
                        let mut i = 1;
                        while i < rest.len() {
                            match rest[i].as_str() {
                                "--source" => {
                                    i += 1;
                                    let val = rest.get(i).ok_or("--source requires a path")?;
                                    source = Some(PathBuf::from(val));
                                },
                                "--version" => {
                                    i += 1;
                                    let val = rest.get(i).ok_or("--version requires a version")?;
                                    version = Some(val.clone());
                                },
                                "--sha256" => {
                                    i += 1;
                                    let val = rest.get(i).ok_or("--sha256 requires a digest")?;
                                    sha256 = Some(val.clone());
                                },
                                "--dry-run" => dry_run = true,
                                other => {
                                    return Err(format!(
                                        "unknown flag for recovery upgrade: {other}"
                                    ))
                                },
                            }
                            i += 1;
                        }
                        let source = source.ok_or("recovery upgrade requires --source <path>")?;
                        let version = version.ok_or("recovery upgrade requires --version <ver>")?;
                        Ok(Self::Recovery(RecoveryAction::Upgrade {
                            source,
                            version,
                            sha256,
                            dry_run,
                        }))
                    },
                    other => Err(format!("unknown recovery subcommand: {other}")),
                }
            },
            "verify" => {
                let mut json = false;
                for a in rest {
                    match a.as_str() {
                        "--json" => json = true,
                        other => return Err(format!("unknown flag for verify: {other}")),
                    }
                }
                Ok(Self::Verify { json })
            },
            "clean" | "vacuum" => {
                let mut dry_run = false;
                for a in rest {
                    match a.as_str() {
                        "--dry-run" => dry_run = true,
                        other => return Err(format!("unknown flag for clean: {other}")),
                    }
                }
                Ok(Self::Clean { dry_run })
            },
            "-V" | "--version" | "version" => Ok(Self::Version),
            "-h" | "--help" | "help" => Ok(Self::Help),
            other => Err(format!("unknown command: {other}")),
        }
    }
}
