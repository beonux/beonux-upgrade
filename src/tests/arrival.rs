//! What an update may bring, on a computer whose server or network belongs to somebody else.

use crate::arrival::{start_files, Allowed, Names};
use crate::manifest::parse_sha256sums;
use crate::runtime::SystemOps;
use crate::second_signature::tests::{list, Desk};
use crate::second_signature::Refusal;
use crate::version::is_plain_version;
use std::fs;

const LIST: &str = "/run/beonux-upgrade/SHA256SUMS";
/// `systemd-sysupdate` takes each of these for a version.
const STRANGE: [&str; 9] = [
    "9.0.0-rc1",
    "9.0.0a",
    "0.0.2.0",
    "0.0.3_1",
    "99999999999999999999.0.0",
    "v9.0.0",
    "0.0.03",
    "0.0.+3",
    "0.0.3-dev.007",
];

/// A computer with 0.0.2, whose signed list has these files.
fn desk(name: &str, files: &[(&str, &str)]) -> Desk {
    let desk = Desk::new(name);
    desk.write(LIST, &list(files));
    desk.write("efi/EFI/Linux/beonux-v3_0.0.1.efi", "old");
    desk.write("efi/EFI/Linux/beonux-v3_0.0.2.efi", "running");
    desk.write("efi/EFI/Linux/linux.efi", "of the person");
    desk
}

/// Whether anything was asked to write an update.
fn has_begun(desk: &Desk) -> bool {
    desk.asked
        .borrow()
        .iter()
        .any(|line| line.contains("sysupdate"))
}

fn names(desk: &Desk) -> Names {
    start_files(&desk.efi_linux_dir()).unwrap()
}

const SIGNED: [(&str, &str); 1] = [("beonux-v3_0.0.3.efi", "new")];

#[test]
fn a_start_file_that_nobody_signed_twice_is_deleted_whatever_its_name_is() {
    let versions = STRANGE.map(|version| format!("beonux-v3_{version}+3-0.efi"));
    let others = [
        "beonux-v3_0.0.3+3-0.efi",
        "beonux-v3_0.0.4.efi",
        "beonux-v3_0.0.1+3-0.efi",
        "beonux-znver4_0.0.3.efi",
        "shell.efi",
        "a",
    ];
    for name in versions.iter().map(String::as_str).chain(others) {
        let mut desk = desk("strange", &SIGNED);
        let before = names(&desk);
        desk.arrives = Some((name.to_string().leak(), "of somebody else"));
        let (status, said) = desk.apply();
        assert_eq!(status, 3, "{name}: {said}");
        let words = format!("does not cover {name}. It is deleted");
        assert!(said.contains(&words), "{said}");
        assert_eq!(names(&desk), before, "{name}");
        // Another list was served to systemd-sysupdate, but it was asked for the signed version only.
        let asked = desk.asked.borrow().join("\n");
        assert!(asked.contains("systemd-sysupdate update 0.0.3"), "{asked}");
    }
}

#[test]
fn a_version_that_the_signed_list_does_not_allow_is_never_asked_for() {
    let desk = desk("asked", &SIGNED);
    for version in STRANGE.iter().chain(&["0.0.1", "0.0.2", "", "../0.0.3"]) {
        let (status, said) = desk.run(&["beonux-upgrade", "apply", "--version", version]);
        assert_eq!(status, 3, "{version}: {said}");
    }
    let (status, said) = desk.run(&["beonux-upgrade", "apply", "--version", "0.0.4"]);
    assert_eq!(status, 4, "{said}");
    assert!(said.contains("does not have 0.0.4 yet"), "{said}");
    desk.write(LIST, &list(&[SIGNED[0], SIGNED[0]]));
    let (status, said) = desk.apply();
    assert_eq!(
        (status, said.contains("more than once")),
        (3, true),
        "{said}"
    );
    assert!(!has_begun(&desk));
}

#[test]
fn the_newest_signed_version_for_this_computer_is_chosen() {
    let desk = desk(
        "newest",
        &[
            ("beonux-v3_0.0.3-dev.9.efi", "a"),
            ("beonux-v3_0.0.3.efi", "b"),
            ("beonux-v3_0.0.3-dev.10.efi", "c"),
            ("beonux-v3_9.0.0-rc1.efi", "d"),
            ("beonux-znver4_0.0.9.efi", "e"),
            ("beonux-v3x_0.0.9.efi", "f"),
            ("beonux-v3_0.0.8.usr.raw.zst", "g"),
        ],
    );
    let entries = parse_sha256sums(&desk.read_file(LIST.as_ref()).unwrap()).unwrap();
    let mut allowed = Allowed {
        image_id: "beonux-v3",
        running: "0.0.2",
        list: &entries,
    };
    assert_eq!(allowed.version(None), Ok(Some("0.0.3".to_string())));
    allowed.running = "0.0.3";
    assert_eq!(allowed.version(None), Ok(None));
}

#[test]
fn a_list_without_a_newer_version_installs_nothing() {
    let desk = desk("nothing", &[("beonux-v3_0.0.2.efi", "running")]);
    let (status, said) = desk.apply();
    assert_eq!((status, said.as_str()), (0, "This system is up to date.\n"));
    assert!(!has_begun(&desk));
}

#[test]
fn a_folder_that_cannot_be_read_is_no_yes() {
    let desk = desk("unread", &SIGNED);
    fs::remove_dir_all(desk.efi_linux_dir()).unwrap();
    let (status, said) = desk.apply();
    assert_eq!(status, 1, "{said}");
    assert!(said.contains("the start files cannot be read"), "{said}");
    assert!(!has_begun(&desk));
    let allowed = Allowed {
        image_id: "beonux-v3",
        running: "0.0.2",
        list: &[],
    };
    let done = allowed.keep_only_listed(&desk.efi_linux_dir(), &Names::new(), "0.0.3");
    assert!(matches!(done, Err(Refusal::Failed(_))), "{done:?}");
}

#[test]
fn a_start_file_that_never_arrived_is_no_update() {
    let mut desk = desk("missing", &SIGNED);
    let (status, said) = desk.apply();
    assert_eq!(status, 1, "{said}");
    assert!(
        said.contains("the start file of 0.0.3 did not arrive"),
        "{said}"
    );
    // A second try finds it, and there is nothing left to bring.
    desk.write("efi/EFI/Linux/beonux-v3_0.0.3+3-0.efi", "new");
    assert_eq!(desk.apply().0, 0);
    // The reason of systemd-sysupdate is the one that counts when it failed.
    desk.broken = "sysupdate";
    let (status, said) = desk.apply();
    assert_eq!((status, said.contains("it said no")), (1, true), "{said}");
    desk.broken = "/usr/lib/systemd/systemd-sysupdate";
    let (status, said) = desk.apply();
    let words = "failed to execute";
    assert_eq!((status, said.contains(words)), (1, true), "{said}");
}

#[test]
fn an_installation_that_broke_off_leaves_nothing_unsigned() {
    let mut desk = desk("broken", &SIGNED);
    // It lay there before, as after a cut of the power.
    desk.write("efi/EFI/Linux/beonux-v3_0.0.4+3-0.efi", "of somebody else");
    desk.broken = "sysupdate";
    let (status, said) = desk.apply();
    assert_eq!(status, 3, "{said}");
    assert!(!names(&desk).contains("beonux-v3_0.0.4+3-0.efi".as_ref() as &std::ffi::OsStr));
}

#[test]
fn a_start_file_that_cannot_be_deleted_is_named() {
    let desk = desk("stuck", &SIGNED);
    fs::create_dir(desk.efi_linux_dir().join("beonux-v3_0.0.3.efi")).unwrap();
    let (status, said) = desk.apply();
    assert_eq!(status, 3, "{said}");
    let words = "beonux-v3_0.0.3.efi is not signed twice and cannot be deleted";
    assert!(said.contains(words), "{said}");
}

#[test]
fn a_checksum_that_is_none_allows_nothing() {
    for checksum in [
        "short",
        &"z".repeat(64),
        &format!("{}{}", "0".repeat(32), "z".repeat(32)),
    ] {
        let mut entries = parse_sha256sums(&list(&SIGNED)).unwrap();
        entries[0].sha256 = checksum.to_string();
        let desk = desk("checksum", &SIGNED);
        desk.write("efi/EFI/Linux/beonux-v3_0.0.3.efi", "new");
        let allowed = Allowed {
            image_id: "beonux-v3",
            running: "0.0.2",
            list: &entries,
        };
        let done = allowed.keep_only_listed(&desk.efi_linux_dir(), &Names::new(), "0.0.3");
        assert!(matches!(done, Err(Refusal::NotSigned(_))), "{done:?}");
    }
}

#[test]
fn a_release_writes_its_version_in_one_way() {
    for version in ["0.0.2", "0.0.2-dev.7", "10.20.30", "0.0.0"] {
        assert!(is_plain_version(version), "{version}");
    }
    let more = [
        "",
        "1",
        "1.2",
        "0.0.2-dev",
        "0.0.2-dev.",
        "0.0.2-dev.1-dev.2",
        " 0.0.2",
        "0.0.2\n",
        "0.0.4294967296",
        "0.0.2-dev.4294967295",
    ];
    for version in STRANGE.iter().chain(&more) {
        assert!(!is_plain_version(version), "{version:?}");
    }
}

#[test]
fn a_download_that_broke_off_is_no_wrong_signature() {
    let desk = desk("partial", &SIGNED);
    let entries = parse_sha256sums(&list(&SIGNED)).unwrap();
    let before = names(&desk);
    let allowed = Allowed {
        image_id: "beonux-v3",
        running: "0.0.2",
        list: &entries,
    };
    for kind in ["partial", "pending"] {
        let name = format!("efi/EFI/Linux/.sysupdate.{kind}.beonux-v3_0.0.3+3-0.efi");
        desk.write(&name, "ne");
        let done = allowed.keep_only_listed(&desk.efi_linux_dir(), &before, "0.0.3");
        assert!(matches!(done, Err(Refusal::Failed(_))), "{done:?}");
        assert_eq!(names(&desk), before);
    }
}

#[test]
fn an_image_without_the_second_key_installs_nothing() {
    let mut desk = desk("keyless", &SIGNED);
    fs::remove_file(desk.place("/usr/share/beonux/keys/update-key.pem")).unwrap();
    desk.arrives = Some(("beonux-v3_9.0.0a+3-0.efi", "of somebody else"));
    let (status, said) = desk.apply();
    assert_eq!(status, 1, "{said}");
    assert!(said.contains("no key for the second signature"), "{said}");
    assert!(!has_begun(&desk));
}

#[test]
fn an_update_restarts_only_when_it_is_installed() {
    let mut desk = desk("restart", &SIGNED);
    let whole = ["beonux-upgrade", "apply", "--version", "0.0.3", "--reboot"];
    let has_restarted = |desk: &Desk| {
        desk.asked
            .borrow()
            .contains(&"systemctl reboot".to_string())
    };
    assert_eq!(desk.run(&whole).0, 1);
    assert_eq!(
        desk.run(&["beonux-upgrade", "apply", "--dry-run", "--reboot"])
            .0,
        0
    );
    assert!(!has_restarted(&desk));
    desk.arrives = Some(("beonux-v3_0.0.3+3-0.efi", "new"));
    assert_eq!(desk.run(&whole).0, 0);
    assert!(has_restarted(&desk));
    desk.broken = "systemctl reboot";
    assert_eq!(desk.run(&whole).0, 1);
}

#[test]
fn each_kind_of_refusal_has_a_status_of_its_own() {
    let full = "systemd-sysupdate failed: Failed to write: No space left on device";
    let forged = "gpg: no\nDOWNLOAD INVALID: Signature verification failed.\nExiting.";
    for (refusal, status) in [
        (Refusal::Failed("broke off".into()), 1),
        (Refusal::NotSigned("wrong".into()), 3),
        (Refusal::NotFetched("offline".into()), 4),
        (Refusal::Failed(full.into()), 6),
        // The list was exchanged between the search and the installation.
        (Refusal::Failed(forged.into()), 3),
    ] {
        let mut said = Vec::new();
        assert_eq!(crate::commands::refuse(&mut said, &refusal), status);
        assert!(!said.is_empty());
    }
}
