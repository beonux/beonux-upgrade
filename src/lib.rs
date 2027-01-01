//! Memory-safe A/B OS and recovery partition upgrade library for `beonux`.

#![forbid(unsafe_code)]
#![deny(clippy::all)]
#![warn(missing_docs)]

/// Only one change of the versions at a time.
pub mod alone;
/// What an update may bring, and what it brought.
pub mod arrival;
/// CLI argument parsing for `beonux-upgrade`.
pub mod cli;
/// What each `beonux-upgrade` command does.
pub mod commands;
/// The version that did not pass its trial, and why it is not offered again.
pub mod failed;
/// Boot and pre-upgrade health verification probes.
pub mod health;
/// Built-in FIPS 180-4 SHA-256 and `SHA256SUMS` manifest verification.
pub mod manifest;
/// The list of everything that the newest version is made of.
pub mod parts;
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

/// What `--help` prints. The manual page is compared with it.
pub const HELP: &str = include_str!("help.txt");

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
        Ok(command) => run(command, ops, stdout, stderr),
        Err(err) => {
            let _ = writeln!(stderr, "beonux-upgrade: {err}");
            let _ = writeln!(stderr, "Try beonux-upgrade --help.");
            1
        },
    }
}

/// Do what a command asks for. Every command is named here, so that a new one cannot be forgotten.
fn run<W: Write, E: Write>(
    command: Command,
    ops: &dyn SystemOps,
    stdout: &mut W,
    stderr: &mut E,
) -> u8 {
    match command {
        Command::Status { json } => status::run_status(ops, json, stdout),
        Command::Verify { json } => commands::run_verify(ops, json, stdout),
        Command::Health => commands::run_health(ops, stdout, stderr),
        Command::Note => commands::run_note(ops, stderr),
        Command::Parts => commands::run_parts(ops, stdout, stderr),
        Command::Clean { dry_run } => commands::run_clean(ops, dry_run, stdout, stderr),
        Command::Recovery(action) => commands::run_recovery(ops, &action, stdout, stderr),
        Command::Check { .. }
        | Command::Apply { .. }
        | Command::Rollback { .. }
        | Command::Version
        | Command::Help => version_or_help(command, ops, stdout, stderr),
    }
}

/// Look for another version, install it, go back to the one before, or say which one this is.
fn version_or_help<W: Write, E: Write>(
    command: Command,
    ops: &dyn SystemOps,
    stdout: &mut W,
    stderr: &mut E,
) -> u8 {
    match command {
        Command::Check { json, dry_run } => commands::run_check(ops, json, dry_run, stdout, stderr),
        Command::Apply {
            version,
            dry_run,
            reboot,
        } => commands::run_apply(ops, version.as_deref(), dry_run, reboot, stdout, stderr),
        Command::Rollback { dry_run, reboot } => {
            commands::run_rollback(ops, dry_run, reboot, stdout, stderr)
        },
        other => introduce(&other, stdout),
    }
}

/// Print the version, or the help.
fn introduce<W: Write>(command: &Command, stdout: &mut W) -> u8 {
    let version = concat!("beonux-upgrade ", env!("CARGO_PKG_VERSION"), "\n");
    let text = if *command == Command::Version {
        version
    } else {
        HELP
    };
    let _ = write!(stdout, "{text}");
    0
}

#[cfg(test)]
mod tests;
