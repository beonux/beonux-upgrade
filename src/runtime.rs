//! Dependency-injected OS probe and process execution trait for `beonux-upgrade`.

#![forbid(unsafe_code)]

use crate::recovery::RecoveryPaths;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command as ProcCommand;

/// Result of running an external system command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CmdResult {
    /// Whether the process exited with status 0.
    pub success: bool,
    /// Captured UTF-8 stdout (trimmed).
    pub stdout: String,
    /// Captured UTF-8 stderr (trimmed).
    pub stderr: String,
}

/// System operations abstraction enabling 100% deterministic unit testing without mutating the host.
pub trait SystemOps {
    /// Read a UTF-8 text file if present and readable.
    fn read_file(&self, path: &Path) -> Option<String>;
    /// Return `true` when `path` exists on disk.
    fn path_exists(&self, path: &Path) -> bool;
    /// Execute a command and capture its exit status, stdout, and stderr.
    fn exec(&self, bin: &str, args: &[&str]) -> Result<CmdResult, String>;
    /// Wait for at least one second.
    fn wait_one_second(&self);
    /// Directory containing `systemd-boot` Unified Kernel Images.
    fn efi_linux_dir(&self) -> PathBuf;
    /// The note about the version that failed its trial here (see [`crate::failed`]).
    fn failed_version_file(&self) -> PathBuf;
    /// Paths describing the local recovery partition.
    fn recovery_paths(&self) -> RecoveryPaths;
}

/// Production [`SystemOps`] backed by the live Linux host.
#[derive(Debug, Default, Clone, Copy)]
pub struct HostOps;

impl SystemOps for HostOps {
    fn read_file(&self, path: &Path) -> Option<String> {
        fs::read_to_string(path).ok()
    }

    fn path_exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn exec(&self, bin: &str, args: &[&str]) -> Result<CmdResult, String> {
        let output = ProcCommand::new(bin)
            .args(args)
            // We read a few of their words, which the language of the person would change.
            .env("LC_ALL", "C.UTF-8")
            .output()
            .map_err(|e| format!("failed to execute {bin}: {e}"))?;
        Ok(CmdResult {
            success: output.status.success(),
            stdout: String::from_utf8_lossy(&output.stdout).trim().to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
        })
    }

    fn wait_one_second(&self) {
        std::thread::sleep(std::time::Duration::from_secs(1));
    }

    fn efi_linux_dir(&self) -> PathBuf {
        PathBuf::from("/efi/EFI/Linux")
    }

    fn failed_version_file(&self) -> PathBuf {
        PathBuf::from("/var/lib/beonux/failed-version")
    }

    fn recovery_paths(&self) -> RecoveryPaths {
        RecoveryPaths::default()
    }
}
