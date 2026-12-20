//! `recovery.rs` module for `beonux-upgrade`.

#![forbid(unsafe_code)]

use crate::manifest::{sha256_file, verify_file_checksum};
use std::fs;
use std::path::{Path, PathBuf};

/// Paths used by the Beonux recovery partition manager.
#[derive(Debug, Clone)]
pub struct RecoveryPaths {
    /// Public API item in `beonux-upgrade`.
    pub recovery_dir: PathBuf,
    /// Public API item in `beonux-upgrade`.
    pub efi_entries_dir: PathBuf,
}

impl Default for RecoveryPaths {
    fn default() -> Self {
        Self {
            recovery_dir: PathBuf::from("/recovery"),
            efi_entries_dir: PathBuf::from("/efi/loader/entries"),
        }
    }
}

/// Inspected state of the Beonux recovery partition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryStatus {
    /// Public API item in `beonux-upgrade`.
    pub present: bool,
    /// Public API item in `beonux-upgrade`.
    pub version: Option<String>,
    /// Public API item in `beonux-upgrade`.
    pub sha256_recorded: Option<String>,
    /// Public API item in `beonux-upgrade`.
    pub checksum_valid: bool,
    /// Public API item in `beonux-upgrade`.
    pub image_path: PathBuf,
}

/// Inspect recovery partition presence, version metadata, and SHA-256 integrity.
pub fn inspect_recovery(paths: &RecoveryPaths) -> RecoveryStatus {
    let image_path = paths.recovery_dir.join("beonux-recovery.efi");
    let present = image_path.is_file();
    let version = fs::read_to_string(paths.recovery_dir.join("version"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let sha256_recorded = fs::read_to_string(paths.recovery_dir.join("SHA256SUM"))
        .ok()
        .and_then(|s| s.split_whitespace().next().map(str::to_string));

    let checksum_valid = match (&present, &sha256_recorded) {
        (true, Some(expected)) => verify_file_checksum(&image_path, expected).is_ok(),
        _ => false,
    };

    RecoveryStatus {
        present,
        version,
        sha256_recorded,
        checksum_valid,
        image_path,
    }
}

/// Generate the `systemd-boot` loader entry for the Beonux Recovery image.
pub fn render_recovery_loader_entry(version: &str) -> String {
    format!(
        "title   Beonux OS Recovery ({version})\n\
         version {version}\n\
         efi     /EFI/Beonux/beonux-recovery.efi\n"
    )
}

/// Atomically upgrade the Beonux recovery partition from a local verified UKI/image file.
///
/// Steps:
/// 1. Verify source file exists and matches `expected_sha256` (if provided).
/// 2. Copy to `<recovery_dir>/.staging/beonux-recovery.efi.part`.
/// 3. Re-hash the staged copy on the destination filesystem to detect media corruption.
/// 4. Atomically rename into `<recovery_dir>/beonux-recovery.efi`.
/// 5. Write `version`, `SHA256SUM`, and `<efi_entries_dir>/beonux-recovery.conf`.
pub fn upgrade_recovery_from_file(
    source: &Path,
    version: &str,
    expected_sha256: Option<&str>,
    paths: &RecoveryPaths,
    dry_run: bool,
) -> Result<String, String> {
    if !source.is_file() {
        return Err(format!(
            "recovery source does not exist: {}",
            source.display()
        ));
    }
    if version.trim().is_empty() || version.contains('\n') || version.contains('\r') {
        return Err("invalid recovery version string".to_string());
    }

    let source_hash = sha256_file(source)
        .map_err(|e| format!("failed to hash recovery source '{}': {e}", source.display()))?;

    if let Some(exp) = expected_sha256 {
        if source_hash != exp.to_ascii_lowercase() {
            return Err(format!(
                "recovery source checksum mismatch: expected {}, got {source_hash}",
                exp.to_ascii_lowercase()
            ));
        }
    }

    if dry_run {
        return Ok(source_hash);
    }

    let staging_dir = paths.recovery_dir.join(".staging");
    fs::create_dir_all(&staging_dir)
        .map_err(|e| format!("failed to create '{}': {e}", staging_dir.display()))?;
    fs::create_dir_all(&paths.efi_entries_dir).map_err(|e| {
        format!(
            "failed to create '{}': {e}",
            paths.efi_entries_dir.display()
        )
    })?;

    let staged_file = staging_dir.join("beonux-recovery.efi.part");
    fs::copy(source, &staged_file).map_err(|e| format!("failed to stage recovery image: {e}"))?;

    if let Err(err) = verify_file_checksum(&staged_file, &source_hash) {
        let _ = fs::remove_file(&staged_file);
        return Err(format!("post-copy integrity check failed: {err}"));
    }

    let final_image = paths.recovery_dir.join("beonux-recovery.efi");
    fs::rename(&staged_file, &final_image)
        .map_err(|e| format!("failed to commit recovery image atomically: {e}"))?;

    fs::write(paths.recovery_dir.join("version"), format!("{version}\n"))
        .map_err(|e| format!("failed to write recovery version: {e}"))?;
    fs::write(
        paths.recovery_dir.join("SHA256SUM"),
        format!("{source_hash}  beonux-recovery.efi\n"),
    )
    .map_err(|e| format!("failed to write recovery SHA256SUM: {e}"))?;

    let entry_path = paths.efi_entries_dir.join("beonux-recovery.conf");
    fs::write(&entry_path, render_recovery_loader_entry(version))
        .map_err(|e| format!("failed to write '{}': {e}", entry_path.display()))?;

    let _ = fs::remove_dir(&staging_dir);
    Ok(source_hash)
}
