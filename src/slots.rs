//! `slots.rs` module for `beonux-upgrade`.

#![forbid(unsafe_code)]

use crate::version::compare_versions;
use std::cmp::Ordering;
use std::fs;
use std::path::Path;

/// Parsed `systemd-boot` automatic boot-assessment state for a UKI entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BootAssessment {
    /// Entry has no `+tries-done` suffix (blessed / known good).
    Good,
    /// Entry still has remaining tries (`+N-M` where `N > 0`).
    Pending {
        /// Remaining unblessed boot attempts.
        tries_left: u32,
        /// Completed boot attempts so far.
        tries_done: u32,
    },
    /// Entry exhausted all boot tries (`+0-M`).
    Failed {
        /// Total failed boot attempts recorded.
        tries_done: u32,
    },
}

/// One discovered UKI boot slot under `/efi/EFI/Linux`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BootSlot {
    /// Public API item in `beonux-upgrade`.
    pub filename: String,
    /// Public API item in `beonux-upgrade`.
    pub image_id: String,
    /// Public API item in `beonux-upgrade`.
    pub version: String,
    /// Public API item in `beonux-upgrade`.
    pub assessment: BootAssessment,
}

/// Parse a Beonux UKI filename such as:
/// - `beonux-znver4_0.0.1.efi` (Good)
/// - `beonux-znver4_0.0.2+3-0.efi` (Pending: 3 left, 0 done)
/// - `beonux-znver4_0.0.2+0-3.efi` (Failed: 0 left, 3 done)
pub fn parse_uki_slot(filename: &str) -> Option<BootSlot> {
    let stem = filename.strip_suffix(".efi")?;
    let (base, assessment) = match stem.rsplit_once('+') {
        Some((b, counts)) => {
            let (left_s, done_s) = match counts.split_once('-') {
                Some((l, d)) => (l, d),
                None => (counts, "0"),
            };
            let left = left_s.parse::<u32>().ok()?;
            let done = done_s.parse::<u32>().ok()?;
            let state = if left == 0 {
                BootAssessment::Failed { tries_done: done }
            } else {
                BootAssessment::Pending {
                    tries_left: left,
                    tries_done: done,
                }
            };
            (b, state)
        },
        None => (stem, BootAssessment::Good),
    };

    let (image_id, version) = base.rsplit_once('_')?;
    if image_id.is_empty() || version.is_empty() {
        return None;
    }
    compare_versions(version, "0").ok()?;
    Some(BootSlot {
        filename: filename.to_string(),
        image_id: image_id.to_string(),
        version: version.to_string(),
        assessment,
    })
}

/// Scan a UKI directory (typically `/efi/EFI/Linux`) and return slots sorted newest-first.
pub fn discover_slots(efi_linux_dir: &Path) -> Vec<BootSlot> {
    let Ok(rd) = fs::read_dir(efi_linux_dir) else {
        return Vec::new();
    };
    let mut slots: Vec<BootSlot> = rd
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter_map(|name| parse_uki_slot(&name))
        .collect();
    slots.sort_by(|a, b| {
        compare_versions(&b.version, &a.version)
            .unwrap_or(Ordering::Equal)
            .then_with(|| a.filename.cmp(&b.filename))
    });
    slots
}

/// Choose the best rollback target slot given all discovered slots and the currently running version.
/// Only selects a blessed slot; never selects a `Failed` slot (`+0-M`) or the currently running version.
pub fn select_rollback_slot<'a>(
    slots: &'a [BootSlot],
    current_image_id: &str,
    current_version: &str,
) -> Option<&'a BootSlot> {
    slots.iter().find(|s| {
        s.image_id == current_image_id
            && s.version != current_version
            && s.assessment == BootAssessment::Good
    })
}
