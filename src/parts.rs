//! The list of everything that the newest Beonux is made of.
//!
//! System Settings asks for it when a person presses the button. It comes from the release that
//! an update would come from, and it is checked in the same way: both signatures on the list of
//! files, then the checksum. Nothing on this computer is changed, so no administrator is needed.

#![forbid(unsafe_code)]

use crate::manifest::{parse_sha256sums, sha256_bytes, ChecksumEntry};
use crate::runtime::SystemOps;
use crate::second_signature::{address, bring, confirm, first_there, run, KEYS};
use crate::version::{compare_versions, parse_os_release};
use std::cmp::Ordering;
use std::path::Path;

/// The keys for the first signature, in the order that systemd looks.
const RINGS: [&str; 2] = [
    "/etc/systemd/import-pubring.gpg",
    "/usr/lib/systemd/import-pubring.gpg",
];
/// How the one file ends that has the parts.
const END: &str = ".inventory.json";
/// The most bytes that such a file may have. The one of 0.0.1 has about one million.
const MOST: &str = "20000000";

/// Why there is no list. Each kind has its own status, so that a person is told the right thing.
#[derive(Debug, PartialEq, Eq)]
pub enum Without {
    /// A signature or the checksum is not right: status 3.
    NotSigned(String),
    /// Something did not arrive: status 4.
    NotFetched(String),
    /// Everything went well, and there is no newer list: status 5.
    NoneYet,
}

impl Without {
    /// The status and the sentence.
    pub fn told(&self) -> (u8, &str) {
        match self {
            Self::NotSigned(why) => (3, why),
            Self::NotFetched(why) => (4, why),
            Self::NoneYet => (5, "there is no newer list of parts yet"),
        }
    }
}

/// Fetch the list of the newest version and give it out once it is checked.
pub fn newest(ops: &dyn SystemOps) -> Result<String, Without> {
    let made = ops.exec("mktemp", &["-d"]).map_err(Without::NotFetched)?;
    if !made.success {
        return Err(Without::NotFetched("no room for the list".into()));
    }
    let list = checked(ops, &made.stdout);
    // It is in a folder for temporary files, so nothing is lost if this fails.
    let _ = ops.exec("rm", &["-r", "--", &made.stdout]);
    list
}

/// The same, with everything that arrives in this folder.
fn checked(ops: &dyn SystemOps, folder: &str) -> Result<String, Without> {
    let address = address(ops).map_err(Without::NotFetched)?;
    let place = |name: &str| format!("{folder}/{name}");
    let files = ["SHA256SUMS", "SHA256SUMS.gpg", "SHA256SUMS.mldsa"];
    for name in files {
        bring(ops, &address, name, &place(name), "1000000").map_err(missing)?;
    }
    let [sums, first, second] = files.map(place);
    signed_twice(ops, &sums, &first, &second).map_err(Without::NotSigned)?;
    let entries = parse_sha256sums(&ops.read_file(Path::new(&sums)).unwrap_or_default());
    let entries = entries.map_err(Without::NotSigned)?;
    let entry = the_one(&entries, &running(ops)).ok_or(Without::NoneYet)?;
    let parts = place("parts.json");
    bring(ops, &address, &entry.filename, &parts, MOST).map_err(missing)?;
    let text = ops.read_file(Path::new(&parts)).unwrap_or_default();
    if sha256_bytes(text.as_bytes()) == entry.sha256.to_lowercase() {
        Ok(text)
    } else {
        Err(Without::NotSigned(format!(
            "{} is not the file that was signed",
            entry.filename
        )))
    }
}

/// Before the first release the server knows no such file, and that is no fault.
fn missing(why: String) -> Without {
    if why.contains("error: 404") {
        Without::NoneYet
    } else {
        Without::NotFetched(why)
    }
}

/// Both signatures on the list of files.
fn signed_twice(ops: &dyn SystemOps, sums: &str, first: &str, second: &str) -> Result<(), String> {
    let ring = first_there(ops, RINGS).ok_or("this version has no key for the first signature")?;
    let key = first_there(ops, KEYS).ok_or("this version has no key for the second signature")?;
    let check = ["--keyring", ring, first, sums];
    run(ops, "gpgv", &check, "the first signature is not right")?;
    confirm(ops, key, sums, second)
}

/// The version that runs.
fn running(ops: &dyn SystemOps) -> String {
    let text = ops.read_file(Path::new("/usr/lib/os-release"));
    let mut told = parse_os_release(&text.unwrap_or_default());
    told.remove("IMAGE_VERSION").unwrap_or_default()
}

/// The only entry with parts, unless it is of a version older than the one that runs.
fn the_one<'a>(entries: &'a [ChecksumEntry], running: &str) -> Option<&'a ChecksumEntry> {
    let mut with_parts = entries
        .iter()
        .filter_map(|entry| Some((entry, entry.filename.strip_suffix(END)?)));
    let (Some((entry, stem)), None) = (with_parts.next(), with_parts.next()) else {
        return None;
    };
    let (_, version) = stem.rsplit_once('_')?;
    let order = compare_versions(version, running).ok()?;
    let is_plain = |c: char| c.is_ascii_alphanumeric() || "._-".contains(c);
    let fits = entry.filename.chars().all(is_plain) && order != Ordering::Less;
    fits.then_some(entry)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::second_signature::tests::{list, Desk};
    use std::fs;

    const PARTS: &str = r#"{"format": 1, "version": "0.0.3"}"#;
    const NAME: &str = "beonux-v3_0.0.3.inventory.json";

    /// A computer to which this list of files and these parts arrive.
    fn desk(name: &str, sums: &str) -> Desk {
        let desk = Desk::new(&format!("parts-{name}"));
        desk.write(RINGS[0], "ring");
        desk.write("/run/parts/SHA256SUMS", sums);
        desk.write("/run/parts/parts.json", PARTS);
        desk
    }

    /// What the program answers: its status, what it gives out, and what it says.
    fn asked(desk: &Desk) -> (u8, String, String) {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = crate::execute_cli_with(["beonux-upgrade", "parts"], desk, &mut out, &mut err);
        let text = |bytes| String::from_utf8(bytes).unwrap();
        (status, text(out), text(err))
    }

    #[test]
    fn a_list_that_is_signed_twice_is_given_out() {
        let desk = desk(
            "good",
            &list(&[("beonux-v3_0.0.3.efi", "new"), (NAME, PARTS)]),
        );
        assert_eq!(asked(&desk), (0, PARTS.to_owned(), String::new()));
        let steps = desk.asked.borrow().join("\n");
        let at = |words: &str| steps.find(words).expect(words);
        assert!(
            at("gpgv --keyring /etc/systemd/import-pubring.gpg") < at("openssl pkeyutl -verify")
        );
        assert!(at("openssl pkeyutl -verify") < at(&format!("https://example.com/new/{NAME}")));
        assert!(at("rm -r -- /run/parts") > at(NAME));
    }

    #[test]
    fn a_wrong_signature_or_checksum_gives_nothing_out() {
        for (broken, words) in [
            ("gpgv", "failed to execute gpgv"),
            ("--keyring", "the first signature is not right"),
            ("pkeyutl", "the second signature is not right"),
        ] {
            let mut desk = desk("wrong", &list(&[(NAME, PARTS)]));
            desk.broken = broken;
            let (status, out, said) = asked(&desk);
            assert_eq!((status, out.as_str()), (3, ""), "{said}");
            assert!(said.contains(words), "{said}");
            assert!(!desk.asked.borrow().join("\n").contains(NAME));
        }
        let (status, out, said) = asked(&desk("changed", &list(&[(NAME, "another")])));
        assert_eq!((status, out.as_str()), (3, ""));
        assert!(said.contains("is not the file that was signed"), "{said}");
        assert_eq!(asked(&desk("damaged", "no checksum")).0, 3);
    }

    #[test]
    fn a_version_without_a_key_gives_nothing_out() {
        for key in [RINGS[0], KEYS[1]] {
            let desk = desk("without", &list(&[(NAME, PARTS)]));
            fs::remove_file(desk.place(key)).unwrap();
            let (status, _, said) = asked(&desk);
            assert_eq!(status, 3);
            assert!(said.contains("this version has no key"), "{said}");
        }
    }

    #[test]
    fn what_does_not_arrive_has_its_own_status() {
        for (broken, words) in [
            ("mktemp", "failed to execute mktemp"),
            ("mktemp -d", "no room for the list"),
            (
                "SHA256SUMS.gpg",
                "SHA256SUMS.gpg did not arrive: it said no",
            ),
            (NAME, "did not arrive"),
        ] {
            let mut desk = desk("offline", &list(&[(NAME, PARTS)]));
            desk.broken = broken;
            let (status, _, said) = asked(&desk);
            assert_eq!(status, 4, "{said}");
            assert!(said.contains(words), "{said}");
        }
        let desk = desk("nowhere", "");
        fs::remove_file(desk.place("/usr/lib/sysupdate.d/90-uki.transfer")).unwrap();
        assert_eq!(asked(&desk).0, 4);
    }

    #[test]
    fn no_newer_list_is_no_fault() {
        let older = "beonux-v3_0.0.1.inventory.json";
        let odd = "beonux;v3_0.0.3.inventory.json";
        for sums in [
            list(&[]),
            list(&[(older, PARTS)]),
            list(&[(NAME, PARTS), (older, PARTS)]),
            list(&[(odd, PARTS)]),
            list(&[("beonux.inventory.json", PARTS)]),
            list(&[("beonux_new.inventory.json", PARTS)]),
        ] {
            let (status, _, said) = asked(&desk("none", &sums));
            assert_eq!(status, 5, "{sums}");
            assert!(said.contains("no newer list of parts yet"), "{said}");
        }
        let gone = "curl: (22) The requested URL returned error: 404";
        assert_eq!(missing(gone.into()), Without::NoneYet);
    }
}
