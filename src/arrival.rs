//! What an update may bring, and what it brought.
//!
//! The list with both signatures decides before anything is written: which version is
//! installed, and that its start file is there once. `systemd-sysupdate` fetches the list
//! again and may get another one, so it is asked for exactly this version. After that,
//! every start file that was not there before has to be in the list, whatever its name is.

#![forbid(unsafe_code)]

use crate::manifest::{sha256_file, ChecksumEntry};
use crate::second_signature::Refusal;
use crate::slots::{parse_uki_slot, BootSlot};
use crate::version::{compare_versions, is_plain_version, version_rank_of};
use beonux_decisions::is_signed_image;
use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::path::Path;

/// What `systemd-sysupdate` calls a file that has not arrived whole. `systemd-boot` starts no file with a dot.
const UNFINISHED: [&str; 2] = [".sysupdate.partial.", ".sysupdate.pending."];

/// The names of all files in a folder.
pub type Names = BTreeSet<OsString>;

/// What may be installed on this computer.
#[derive(Debug, Clone, Copy)]
pub struct Allowed<'a> {
    /// The kind of system, such as `beonux-v3`.
    pub image_id: &'a str,
    /// The version that runs.
    pub running: &'a str,
    /// The list whose two signatures are right.
    pub list: &'a [ChecksumEntry],
}

/// The names of all start files. A folder that cannot be read whole is an error, as it could hide one.
pub fn start_files(folder: &Path) -> Result<Names, String> {
    let name = |file: io::Result<fs::DirEntry>| file.map(|file| file.file_name());
    let names = fs::read_dir(folder).and_then(|all| all.map(name).collect());
    names.map_err(|why| format!("the start files cannot be read: {why}"))
}

impl Allowed<'_> {
    /// The version to install: the one that was asked for, or the newest of the list.
    ///
    /// `None` if the list has nothing newer than the version that runs.
    pub fn version(&self, asked: Option<&str>) -> Result<Option<String>, Refusal> {
        let Some(version) = asked.or_else(|| self.newest()) else {
            return Ok(None);
        };
        if !is_plain_version(version) || !self.is_newer(version) {
            let why = format!("{version} is no version that can be installed here");
            return Err(Refusal::NotSigned(why));
        }
        match self.entries(version).len() {
            1 => Ok(Some(version.to_string())),
            // On the day of a release the new list may not be everywhere yet.
            0 => Err(Refusal::NotFetched(format!(
                "the signed list does not have {version} yet"
            ))),
            _ => Err(Refusal::NotSigned(format!(
                "the signed list has {version} more than once"
            ))),
        }
    }

    fn newest(&self) -> Option<&str> {
        let versions = self.list.iter().filter_map(|entry| {
            let rest = entry.filename.strip_prefix(self.image_id)?;
            rest.strip_prefix('_')?.strip_suffix(".efi")
        });
        let newer = versions.filter(|version| is_plain_version(version) && self.is_newer(version));
        newer.max_by_key(|version| version_rank_of(version))
    }

    fn is_newer(&self, version: &str) -> bool {
        compare_versions(version, self.running) == Ok(Ordering::Greater)
    }

    /// Where the list has the start file of this version.
    fn entries(&self, version: &str) -> Vec<&ChecksumEntry> {
        let name = format!("{}_{version}.efi", self.image_id);
        let fitting = self.list.iter().filter(|entry| entry.filename == name);
        fitting.collect()
    }

    /// Whether the list has this start file, once, with the checksum that it has on the disk.
    fn is_listed(&self, slot: &BootSlot, folder: &Path) -> bool {
        let fitting = self.entries(&slot.version);
        let listed = fitting.first().and_then(|entry| halves(&entry.sha256));
        let found = sha256_file(&folder.join(&slot.filename)).ok();
        let found = found.as_deref().and_then(halves);
        let entries = u32::try_from(fitting.len()).unwrap_or(u32::MAX);
        let is_ours = slot.image_id == self.image_id;
        match (listed, found) {
            (Some(l), Some(f)) => is_ours && is_signed_image(true, entries, l.0, l.1, f.0, f.1),
            _ => false,
        }
    }

    /// Whether this start file has to be in the list: it was not there before, or it is newer than the
    /// version that runs. The running version and older ones are left alone.
    fn is_checked(&self, name: &OsStr, slot: Option<&BootSlot>, before: &Names) -> bool {
        let is_newer =
            |slot: &BootSlot| slot.image_id == self.image_id && self.is_newer(&slot.version);
        !before.contains(name) || slot.is_some_and(is_newer)
    }

    /// Delete each start file that has to be in the signed list and is not. An error names it.
    ///
    /// The start file of `version` has to be there at the end.
    pub fn keep_only_listed(
        &self,
        folder: &Path,
        before: &Names,
        version: &str,
    ) -> Result<(), Refusal> {
        let (mut has_arrived, mut refused) = (false, Vec::new());
        for name in start_files(folder).map_err(Refusal::Failed)? {
            let slot = name.to_str().and_then(parse_uki_slot);
            if !self.is_checked(&name, slot.as_ref(), before) {
                continue;
            }
            if is_unfinished(&name) {
                // A download that broke off is no wrong signature. If it stays, nothing starts it.
                let _ = fs::remove_file(folder.join(&name));
                continue;
            }
            match slot.filter(|slot| self.is_listed(slot, folder)) {
                Some(slot) => has_arrived |= slot.version == version,
                None => refused.push(delete(folder, &name)),
            }
        }
        if !refused.is_empty() {
            return Err(Refusal::NotSigned(refused.join(". ")));
        }
        let missing = format!("the start file of {version} did not arrive");
        has_arrived.then_some(()).ok_or(Refusal::Failed(missing))
    }
}

fn is_unfinished(name: &OsStr) -> bool {
    let name = name.to_string_lossy();
    UNFINISHED.iter().any(|start| name.starts_with(start))
}

/// Delete a start file that is not signed twice, and say so.
fn delete(folder: &Path, name: &OsStr) -> String {
    let shown = name.to_string_lossy();
    match fs::remove_file(folder.join(name)) {
        Ok(()) => format!("the second signature does not cover {shown}. It is deleted"),
        Err(why) => format!("{shown} is not signed twice and cannot be deleted: {why}"),
    }
}

/// The two halves of a SHA-256 checksum.
fn halves(checksum: &str) -> Option<(u128, u128)> {
    let half = |part: Option<&str>| u128::from_str_radix(part?, 16).ok();
    Some((half(checksum.get(..32))?, half(checksum.get(32..))?))
}
