//! The second signature on an update, which a quantum computer cannot forge.
//!
//! `systemd-sysupdate` checks the OpenPGP signature of the list of files and the
//! hash of each file. This module checks a signature with ML-DSA (FIPS 204) on
//! the same list, with the OpenSSL of the system, before anything is written.
//! After that it compares the start file on the disk with the list. The start
//! file is copied as it is and names the hash of the whole system, so nothing
//! else starts with it. A server that shows two different lists gains nothing.

#![forbid(unsafe_code)]

use crate::manifest::{parse_sha256sums, sha256_file, ChecksumEntry};
use crate::runtime::SystemOps;
use crate::slots::{discover_slots, BootSlot};
use crate::version::compare_versions;
use beonux_decisions::is_signed_image;
use std::cmp::Ordering;
use std::fs;
use std::path::Path;

/// The public key: first the place where an administrator can put another one.
pub(crate) const KEYS: [&str; 2] = [
    "/etc/beonux/update-key.pem",
    "/usr/share/beonux/keys/update-key.pem",
];
/// Where updates come from, in the order that `systemd-sysupdate` looks.
const SOURCES: [&str; 2] = [
    "/etc/sysupdate.d/90-uki.transfer",
    "/usr/lib/sysupdate.d/90-uki.transfer",
];
const FOLDER: &str = "/run/beonux-upgrade";
const LIST: &str = "/run/beonux-upgrade/SHA256SUMS";
const SIGNATURE: &str = "/run/beonux-upgrade/SHA256SUMS.mldsa";
/// A signature made for something else does not count for an update.
const PURPOSE: &str = "context-string:beonux-update";

/// Why an update is not installed. Each kind has its own status, so that a person is told the right thing.
#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The list or its second signature did not arrive: status 4.
    NotFetched(String),
    /// The second signature does not allow this update: status 3.
    NotSigned(String),
}

/// The first of these files that is there.
pub(crate) fn first_there(ops: &dyn SystemOps, paths: [&'static str; 2]) -> Option<&'static str> {
    paths
        .into_iter()
        .find(|path| ops.path_exists(Path::new(path)))
}

/// Run a program that must work.
pub(crate) fn run(
    ops: &dyn SystemOps,
    program: &str,
    args: &[&str],
    what: &str,
) -> Result<(), String> {
    let done = ops.exec(program, args)?;
    if done.success {
        Ok(())
    } else {
        Err(format!("{what}: {}", done.stderr))
    }
}

/// The address of the folder with the updates.
pub(crate) fn address(ops: &dyn SystemOps) -> Result<String, String> {
    let source = first_there(ops, SOURCES).and_then(|path| ops.read_file(Path::new(path)));
    source
        .as_deref()
        .and_then(|text| text.lines().find_map(|line| line.strip_prefix("Path=http")))
        .map(|rest| format!("http{}", rest.trim_end_matches('/')))
        .ok_or_else(|| "the address of the updates is not known".to_string())
}

/// Fetch the list of files and its second signature.
fn fetch(ops: &dyn SystemOps) -> Result<(), String> {
    let address = address(ops)?;
    run(
        ops,
        "install",
        &["-d", "-m", "0700", FOLDER],
        "no room for the list",
    )?;
    for (name, place) in [("SHA256SUMS", LIST), ("SHA256SUMS.mldsa", SIGNATURE)] {
        bring(ops, &address, name, place, "1000000")?;
    }
    Ok(())
}

/// Fetch one file of the updates, of no more than `most` bytes.
///
/// curl only prints it, and `cat` writes the file: the AppArmor rules of curl forbid it to write in `/run`.
pub(crate) fn bring(
    ops: &dyn SystemOps,
    address: &str,
    name: &str,
    place: &str,
    most: &str,
) -> Result<(), String> {
    let from = format!("{address}/{name}");
    let print = [
        "-o",
        "pipefail",
        "-c",
        r#"curl "${@:2}" | cat > "$1""#,
        "fetch",
        place,
        "-fsSL",
    ];
    let limits = ["--proto", "=http,https", "--max-filesize", most];
    let time = ["--max-time", "60", from.as_str()];
    let args = [&print[..], &limits[..], &time[..]].concat();
    run(ops, "bash", &args, &format!("{name} did not arrive"))
}

/// The list of files whose second signature is right, or `None` when this version has no key for one.
pub fn signed_list(ops: &dyn SystemOps) -> Result<Option<Vec<ChecksumEntry>>, Refusal> {
    let Some(key) = first_there(ops, KEYS) else {
        return Ok(None);
    };
    fetch(ops).map_err(Refusal::NotFetched)?;
    checked_list(ops, key).map(Some).map_err(Refusal::NotSigned)
}

/// The fetched list, once this key confirms its signature.
fn checked_list(ops: &dyn SystemOps, key: &str) -> Result<Vec<ChecksumEntry>, String> {
    confirm(ops, key, LIST, SIGNATURE)?;
    let text = ops.read_file(Path::new(LIST)).unwrap_or_default();
    parse_sha256sums(&text)
}

/// Have OpenSSL check the second signature on a list with this key.
pub(crate) fn confirm(
    ops: &dyn SystemOps,
    key: &str,
    list: &str,
    signature: &str,
) -> Result<(), String> {
    let check = [
        "pkeyutl", "-verify", "-pubin", "-inkey", key, "-rawin", "-in", list, "-sigfile",
        signature, "-pkeyopt", PURPOSE,
    ];
    run(ops, "openssl", &check, "the second signature is not right")
}

/// The two halves of a SHA-256 checksum.
fn halves(checksum: &str) -> Option<(u128, u128)> {
    let half = |part: Option<&str>| u128::from_str_radix(part?, 16).ok();
    Some((half(checksum.get(..32))?, half(checksum.get(32..))?))
}

/// Whether the list has this start file, once, with the checksum that it has on the disk.
fn is_listed(slot: &BootSlot, folder: &Path, list: &[ChecksumEntry]) -> bool {
    let name = format!("{}_{}.efi", slot.image_id, slot.version);
    let fitting: Vec<&ChecksumEntry> = list.iter().filter(|entry| entry.filename == name).collect();
    let listed = fitting.first().and_then(|entry| halves(&entry.sha256));
    let found = sha256_file(&folder.join(&slot.filename)).ok();
    let found = found.as_deref().and_then(halves);
    let entries = u32::try_from(fitting.len()).unwrap_or(u32::MAX);
    match (listed, found) {
        (Some(l), Some(f)) => is_signed_image(true, entries, l.0, l.1, f.0, f.1),
        _ => false,
    }
}

/// Delete each start file newer than the running version that is not in the signed list.
///
/// An error names what was deleted. The running version and older ones are left alone.
pub fn keep_only_listed(
    ops: &dyn SystemOps,
    image_id: &str,
    running: &str,
    list: &[ChecksumEntry],
) -> Result<(), String> {
    let folder = ops.efi_linux_dir();
    let is_newer = |slot: &BootSlot| {
        slot.image_id == image_id
            && compare_versions(&slot.version, running) == Ok(Ordering::Greater)
    };
    let mut refused = Vec::new();
    for slot in discover_slots(&folder).into_iter().filter(is_newer) {
        if !is_listed(&slot, &folder, list) {
            fs::remove_file(folder.join(&slot.filename)).map_err(|why| {
                format!(
                    "{} is not signed twice and cannot be deleted: {why}",
                    slot.filename
                )
            })?;
            refused.push(slot.filename);
        }
    }
    if refused.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "the second signature does not cover {}. It is deleted",
            refused.join(", ")
        ))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::manifest::sha256_bytes;
    use crate::recovery::RecoveryPaths;
    use crate::runtime::{CmdResult, HostOps};
    use std::cell::RefCell;
    use std::path::PathBuf;

    /// A computer whose files lie in a folder, and whose programs fail when a test wants it.
    pub(crate) struct Desk {
        pub(crate) root: PathBuf,
        pub(crate) broken: &'static str,
        /// What systemd-sysupdate puts on the disk.
        pub(crate) arrives: Option<(&'static str, &'static str)>,
        pub(crate) asked: RefCell<Vec<String>>,
    }

    impl Desk {
        pub(crate) fn new(name: &str) -> Self {
            let root =
                std::env::temp_dir().join(format!("beonux-second-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            let desk = Self {
                root,
                broken: "",
                arrives: None,
                asked: RefCell::new(Vec::new()),
            };
            fs::create_dir_all(desk.efi_linux_dir()).unwrap();
            desk.write("/usr/share/beonux/keys/update-key.pem", "key");
            desk.write(
                "/usr/lib/sysupdate.d/90-uki.transfer",
                "[Source]\nPath=https://example.com/new/\n[Target]\nPath=/EFI",
            );
            desk.write(
                "/usr/lib/os-release",
                "IMAGE_ID=beonux-v3\nIMAGE_VERSION=0.0.2\n",
            );
            desk
        }

        pub(crate) fn place(&self, path: &str) -> PathBuf {
            self.root.join(path.trim_start_matches('/'))
        }

        pub(crate) fn write(&self, path: &str, text: &str) {
            fs::create_dir_all(self.place(path).parent().unwrap()).unwrap();
            fs::write(self.place(path), text).unwrap();
        }

        fn boot_files(&self) -> Vec<String> {
            discover_slots(&self.efi_linux_dir())
                .into_iter()
                .map(|slot| slot.filename)
                .collect()
        }

        /// Install an update and give the status with everything that was said.
        fn apply(&self) -> (u8, String) {
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let status =
                crate::execute_cli_with(["beonux-upgrade", "apply"], self, &mut out, &mut err);
            (status, String::from_utf8([out, err].concat()).unwrap())
        }
    }

    impl Drop for Desk {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    impl SystemOps for Desk {
        fn read_file(&self, path: &Path) -> Option<String> {
            HostOps.read_file(&self.place(path.to_str().unwrap()))
        }
        fn path_exists(&self, path: &Path) -> bool {
            self.place(path.to_str().unwrap()).exists()
        }
        fn exec(&self, bin: &str, args: &[&str]) -> Result<CmdResult, String> {
            if self.broken == bin {
                return Err(format!("failed to execute {bin}"));
            }
            self.asked
                .borrow_mut()
                .push(format!("{bin} {}", args.join(" ")));
            let success = self.broken.is_empty()
                || !format!("{bin} {}", args.join(" ")).contains(self.broken);
            if let (true, Some((name, text))) = (bin.contains("sysupdate") && success, self.arrives)
            {
                self.write(&format!("efi/EFI/Linux/{name}"), text);
            }
            Ok(CmdResult {
                success,
                stdout: if bin == "mktemp" {
                    "/run/parts".into()
                } else {
                    String::new()
                },
                stderr: "it said no".into(),
            })
        }
        fn wait_one_second(&self) {}
        fn efi_linux_dir(&self) -> PathBuf {
            self.root.join("efi/EFI/Linux")
        }
        fn failed_version_file(&self) -> PathBuf {
            self.root.join("failed-version")
        }
        fn recovery_paths(&self) -> RecoveryPaths {
            RecoveryPaths::default()
        }
    }

    /// A list with these files.
    pub(crate) fn list(files: &[(&str, &str)]) -> String {
        files
            .iter()
            .map(|(name, text)| format!("{}  {name}\n", sha256_bytes(text.as_bytes())))
            .collect()
    }

    #[test]
    fn an_update_signed_twice_is_installed() {
        let mut desk = Desk::new("good");
        desk.write(
            LIST,
            &list(&[
                ("beonux-v3_0.0.3.efi", "new"),
                ("beonux-znver4_0.0.3.efi", "other"),
            ]),
        );
        desk.arrives = Some(("beonux-v3_0.0.3+3-0.efi", "new"));
        assert_eq!(desk.apply().0, 0);
        assert_eq!(desk.boot_files(), ["beonux-v3_0.0.3+3-0.efi"]);
        let asked = desk.asked.borrow().join("\n");
        assert!(
            asked.contains("https://example.com/new/SHA256SUMS.mldsa"),
            "{asked}"
        );
        assert!(
            asked.find("openssl pkeyutl -verify") < asked.find("systemd-sysupdate"),
            "{asked}"
        );
    }

    #[test]
    fn a_fetched_file_is_written_as_it_is_and_a_missing_one_is_told() {
        let desk = Desk::new("fetched");
        desk.write("source/SHA256SUMS.mldsa", "\n two \r\n\n");
        let (from, place) = (desk.place("source/SHA256SUMS.mldsa"), desk.place("arrived"));
        assert!(desk.apply().1.is_ascii());
        let asked = desk
            .asked
            .borrow()
            .iter()
            .find(|line| line.starts_with("bash"))
            .cloned()
            .unwrap();
        let script = asked
            .split_once("-c ")
            .and_then(|(_, rest)| rest.split_once(" fetch "))
            .unwrap()
            .0;
        let place_text = place.to_str().unwrap();
        for (address, arrives) in [
            (format!("file://{}", from.display()), true),
            ("file:///not/there".into(), false),
        ] {
            let args = [
                "-o", "pipefail", "-c", script, "fetch", place_text, "-fsSL", &address,
            ];
            assert_eq!(HostOps.exec("bash", &args).unwrap().success, arrives);
            if arrives {
                assert_eq!(fs::read(&place).unwrap(), fs::read(&from).unwrap());
            }
        }
    }

    #[test]
    fn nothing_is_installed_when_the_second_signature_is_wrong_or_missing() {
        for (broken, number, words) in [
            ("openssl", 3, "failed to execute openssl"),
            (
                "pkeyutl",
                3,
                "the second signature is not right: it said no",
            ),
            ("SHA256SUMS.mldsa", 4, "SHA256SUMS.mldsa did not arrive"),
            ("install -d", 4, "no room for the list"),
        ] {
            let mut desk = Desk::new("wrong");
            desk.broken = broken;
            let (status, said) = desk.apply();
            assert_eq!(status, number, "{said}");
            assert!(said.contains(words), "{said}");
            assert!(!desk.asked.borrow().join("\n").contains("sysupdate"));
        }
    }

    #[test]
    fn a_start_file_that_the_list_does_not_have_is_deleted() {
        let name = "beonux-v3_0.0.3.efi";
        let twice = list(&[(name, "new"), (name, "new")]);
        for text in [list(&[(name, "another")]), list(&[]), twice] {
            let mut desk = Desk::new("swapped");
            desk.write(LIST, &text);
            desk.write("efi/EFI/Linux/beonux-v3_0.0.1.efi", "old");
            desk.write("efi/EFI/Linux/beonux-v3_0.0.2.efi", "running");
            desk.arrives = Some(("beonux-v3_0.0.3+3-0.efi", "new"));
            let (status, said) = desk.apply();
            assert_eq!(status, 3, "{said}");
            assert!(
                said.contains("does not cover beonux-v3_0.0.3+3-0.efi. It is deleted"),
                "{said}"
            );
            assert_eq!(
                desk.boot_files(),
                ["beonux-v3_0.0.2.efi", "beonux-v3_0.0.1.efi"]
            );
        }
    }

    #[test]
    fn a_start_file_that_cannot_be_deleted_is_named() {
        let desk = Desk::new("stuck");
        fs::create_dir(desk.efi_linux_dir().join("beonux-v3_0.0.3.efi")).unwrap();
        let said = keep_only_listed(&desk, "beonux-v3", "0.0.2", &[]).unwrap_err();
        assert!(
            said.contains("beonux-v3_0.0.3.efi is not signed twice and cannot be deleted"),
            "{said}"
        );
    }

    #[test]
    fn a_computer_without_recovery_says_so() {
        let desk = Desk::new("recovery");
        desk.wait_one_second();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        crate::execute_cli_with(
            ["beonux-upgrade", "recovery", "status"],
            &desk,
            &mut out,
            &mut err,
        );
        assert!(!out.is_empty());
        out.clear();
        crate::execute_cli_with(["beonux-upgrade", "status"], &desk, &mut out, &mut err);
        assert!(!String::from_utf8(out).unwrap().contains("did not pass"));
    }

    #[test]
    fn a_version_without_a_key_installs_with_one_signature() {
        let desk = Desk::new("without");
        fs::remove_file(desk.place(KEYS[1])).unwrap();
        assert_eq!(desk.apply().0, 0);
        assert!(!desk.asked.borrow().join("\n").contains("openssl"));
    }

    #[test]
    fn an_unknown_address_or_a_damaged_list_is_refused() {
        let desk = Desk::new("damaged");
        desk.write(LIST, "no checksum");
        assert!(
            matches!(signed_list(&desk), Err(Refusal::NotSigned(why)) if why.contains("line 1"))
        );
        desk.write(
            "/etc/sysupdate.d/90-uki.transfer",
            "[Source]\nPath=/a/folder\n",
        );
        let unknown = "the address of the updates is not known".to_string();
        assert_eq!(
            signed_list(&desk).unwrap_err(),
            Refusal::NotFetched(unknown)
        );
        assert_eq!(halves("short"), None);
        assert_eq!(halves(&"z".repeat(64)), None);
        assert_eq!(
            halves(&format!("{}{}", "0".repeat(32), "z".repeat(32))),
            None
        );
    }
}
