//! Recovery partition inspection and atomic upgrade staging for `beonux-upgrade`.

#![forbid(unsafe_code)]

use crate::manifest::{sha256_file, verify_file_checksum};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Paths used by the Beonux recovery partition manager.
#[derive(Debug, Clone)]
pub struct RecoveryPaths {
    /// Directory storing the recovery UKI and its checksum, where beonux-recovery looks for them.
    pub recovery_dir: PathBuf,
    /// Directory storing `systemd-boot` loader entries.
    pub efi_entries_dir: PathBuf,
}

impl Default for RecoveryPaths {
    fn default() -> Self {
        Self {
            recovery_dir: PathBuf::from("/efi/EFI/Linux"),
            efi_entries_dir: PathBuf::from("/efi/loader/entries"),
        }
    }
}

/// Inspected state of the Beonux recovery partition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryStatus {
    /// Whether `beonux-recovery.efi` exists on the recovery partition.
    pub present: bool,
    /// Recorded recovery image version, if present.
    pub version: Option<String>,
    /// Recorded SHA-256 digest from `beonux-recovery.sha256`, if present.
    pub sha256_recorded: Option<String>,
    /// Whether the on-disk recovery UKI matches `sha256_recorded`.
    pub checksum_valid: bool,
    /// Full path to `beonux-recovery.efi`.
    pub image_path: PathBuf,
}

/// Inspect recovery partition presence, version metadata, and SHA-256 integrity.
pub fn inspect_recovery(paths: &RecoveryPaths) -> RecoveryStatus {
    let image_path = paths.recovery_dir.join("beonux-recovery.efi");
    let present = image_path.is_file();
    let version = fs::read_to_string(paths.efi_entries_dir.join("beonux-recovery.conf"))
        .ok()
        .and_then(|entry| version_of_entry(&entry));
    let sha256_recorded = fs::read_to_string(paths.recovery_dir.join("beonux-recovery.sha256"))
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

/// The version that a line of the start menu names.
fn version_of_entry(entry: &str) -> Option<String> {
    let mut lines = entry.lines().filter_map(|l| l.strip_prefix("version "));
    lines.next().map(|v| v.trim().to_string())
}

/// Generate the `systemd-boot` loader entry for the Beonux Recovery image.
pub fn render_recovery_loader_entry(version: &str) -> String {
    format!(
        "title   Beonux Recovery\n\
         version {version}\n\
         efi     /EFI/Linux/beonux-recovery.efi\n\
         options rd.beonux.recovery=1 systemd.unit=rescue.target\n"
    )
}

/// Verify a staged recovery file matches `expected_hash`, removing it on corruption.
pub fn verify_staged_recovery_file(staged_file: &Path, expected_hash: &str) -> io::Result<()> {
    let staged_hash = sha256_file(staged_file)?;
    if staged_hash != expected_hash {
        let _ = fs::remove_file(staged_file);
        return Err(io::Error::other("post-copy integrity check failed"));
    }
    Ok(())
}

fn commit_recovery_files(
    source: &Path,
    version: &str,
    source_hash: &str,
    paths: &RecoveryPaths,
) -> io::Result<()> {
    fs::create_dir_all(&paths.recovery_dir)?;
    fs::create_dir_all(&paths.efi_entries_dir)?;

    let staged_file = paths.recovery_dir.join(".beonux-recovery.efi.part");
    fs::copy(source, &staged_file)?;
    verify_staged_recovery_file(&staged_file, source_hash)?;

    let final_image = paths.recovery_dir.join("beonux-recovery.efi");
    fs::rename(&staged_file, &final_image)?;
    fs::write(
        paths.recovery_dir.join("beonux-recovery.sha256"),
        format!("{source_hash}  beonux-recovery.efi\n"),
    )?;
    fs::write(
        paths.efi_entries_dir.join("beonux-recovery.conf"),
        render_recovery_loader_entry(version),
    )?;
    Ok(())
}

/// The checksum of the new recovery system. An error when it is not the expected one.
fn checked_hash(source: &Path, expected: Option<&str>) -> Result<String, String> {
    let found = sha256_file(source).map_err(|e| format!("failed to hash source: {e}"))?;
    match expected.map(str::to_ascii_lowercase) {
        Some(wanted) if wanted != found => Err(format!(
            "recovery source checksum mismatch: expected {wanted}, got {found}"
        )),
        _ => Ok(found),
    }
}

/// Atomically upgrade the Beonux recovery partition from a local verified UKI/image file.
pub fn upgrade_recovery_from_file(
    source: &Path,
    version: &str,
    expected_sha256: Option<&str>,
    paths: &RecoveryPaths,
    dry_run: bool,
) -> Result<String, String> {
    if version.trim().is_empty() || version.contains('\n') || version.contains('\r') {
        return Err("invalid recovery version string".to_string());
    }

    let source_hash = checked_hash(source, expected_sha256)?;
    if dry_run {
        return Ok(source_hash);
    }

    commit_recovery_files(source, version, &source_hash, paths)
        .map_err(|e| format!("failed to commit recovery partition: {e}"))?;

    Ok(source_hash)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    #[test]
    fn commit_recovery_files_rejects_mismatched_staged_hash() {
        let dir = env::temp_dir().join(format!("beonux-rec-mismatch-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let src = dir.join("src.efi");
        fs::write(&src, b"payload").unwrap();
        let paths = RecoveryPaths {
            recovery_dir: dir.join("rec"),
            efi_entries_dir: dir.join("entries"),
        };
        assert!(commit_recovery_files(&src, "0.0.2", &"0".repeat(64), &paths).is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}
