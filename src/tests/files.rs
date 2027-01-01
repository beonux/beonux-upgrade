//! What is read from files: checksums, versions, lists, and the systems on the disk.

use super::temp_dir;
use crate::manifest::{
    parse_sha256sums, resolve_latest_bundle, sha256_bytes, verify_file_checksum, Sha256,
};
use crate::recovery::{
    inspect_recovery, render_recovery_loader_entry, upgrade_recovery_from_file,
    verify_staged_recovery_file, RecoveryPaths,
};
use crate::slots::{discover_slots, parse_uki_slot, select_rollback_slot, BootAssessment};
use crate::version::{compare_versions, json_escape, parse_os_release};
use std::cmp::Ordering;
use std::fs;

#[test]
fn sha256_matches_the_examples_of_nist_whole_and_in_parts() {
    assert_eq!(
        sha256_bytes(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_bytes(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        sha256_bytes(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );
    // Exercise multi-block and >=56 byte padding wrap path
    let mut h = Sha256::default();
    h.update(b"abc");
    h.update(b"def");
    h.update(&[b'x'; 130]);
    assert_eq!(h.finalize_hex().len(), 64);
    assert_eq!(sha256_bytes(&[b'y'; 60]).len(), 64);
}

#[test]
fn versions_and_system_files_are_read_exactly() {
    assert_eq!(compare_versions("0.0.1", "0.0.2").unwrap(), Ordering::Less);
    assert_eq!(
        compare_versions("0.0.999", "0.1.0").unwrap(),
        Ordering::Less
    );
    assert_eq!(
        compare_versions("0.1.0", "0.0.999").unwrap(),
        Ordering::Greater
    );
    assert_eq!(
        compare_versions("v0.1.0", "0.1.0").unwrap(),
        Ordering::Equal
    );
    assert_eq!(compare_versions("1.0", "1.0.0").unwrap(), Ordering::Equal);
    assert_eq!(
        compare_versions("0.0.1-dev.1", "0.0.1-dev.2").unwrap(),
        Ordering::Less
    );
    assert_eq!(
        compare_versions("0.0.1-dev.2", "0.0.1").unwrap(),
        Ordering::Less
    );
    assert_eq!(
        compare_versions("0.0.1", "0.0.1-dev.2").unwrap(),
        Ordering::Greater
    );
    assert!(compare_versions("", "0.0.1").is_err());
    assert!(compare_versions("0.0.abc", "0.0.1").is_err());
    assert!(compare_versions("0.0.1-dev.bad", "0.0.1").is_err());
    assert!(compare_versions("0.0.1", "0.0.1-dev.bad").is_err());

    let meta = parse_os_release("# c\n\nNAME=\"beonux\"\nBAD-KEY=1\n=no\nNOEQ\nID='beonux'\n");
    assert_eq!(meta.get("NAME").map(String::as_str), Some("beonux"));
    assert_eq!(meta.get("ID").map(String::as_str), Some("beonux"));

    assert_eq!(
        json_escape("a\"b\\c\nd\re\tf\x01"),
        "a\\\"b\\\\c\\nd\\re\\tf\\u0001"
    );
}

#[test]
fn the_newest_complete_release_is_chosen_and_its_checksums_checked() {
    let d = "a".repeat(64);
    let manifest = format!(
        "# comment\n\n\
         {d}  beonux-znver4_0.0.1.efi\n\
         {d}  beonux-znver4_0.0.2.efi\n\
         {d}  beonux-znver4_0.0.1.efi\n\
         {d}  beonux-znver4_0.0.0.efi\n\
         {d} *beonux-znver4_0.0.2.usr.raw.zst\n\
         {d}  beonux-znver4_0.0.2.usr-verity.raw.zst\n\
         {d}  beonux-znver4_0.0.2.usr-verity-sig.raw.zst\n\
         {d}  other-file.txt\n"
    );
    let entries = parse_sha256sums(&manifest).unwrap();
    assert_eq!(entries.len(), 8);
    let bundle = resolve_latest_bundle(&entries, "beonux-znver4").unwrap();
    assert_eq!(bundle.version, "0.0.2");
    assert!(bundle.verity_sig.is_some());

    // Error branches in parse_sha256sums
    assert!(parse_sha256sums(&d).is_err());
    assert!(parse_sha256sums(&format!("{d}  a.efi extra")).is_err());
    assert!(parse_sha256sums("deadbeef  a.efi").is_err());
    assert!(parse_sha256sums(&format!("{d}  ../evil.efi")).is_err());
    assert!(parse_sha256sums(&format!("{d}  /etc/passwd")).is_err());
    assert!(parse_sha256sums(&format!("{d}  a\\b.efi")).is_err());
    assert!(parse_sha256sums(&format!("{d}  \x07a.efi")).is_err());
    assert!(parse_sha256sums(&format!("{d}  *")).is_err());

    // One version in two ways of writing: the way that comes last for the first time is taken.
    let ends = ["efi", "usr.raw.zst", "usr-verity.raw.zst"];
    let files = |version: &str| ends.map(|end| format!("{d}  b_{version}.{end}\n")).concat();
    let twice = ["v0.0.2", "0.0.2", "v0.0.2"].map(files).concat();
    let bundle = resolve_latest_bundle(&parse_sha256sums(&twice).unwrap(), "b").unwrap();
    assert_eq!(bundle.version, "0.0.2");

    // Error branches in resolve_latest_bundle
    assert!(resolve_latest_bundle(&[], "beonux-znver4").is_err());
    let only_uki = parse_sha256sums(&format!("{d}  beonux-znver4_0.0.3.efi\n")).unwrap();
    assert!(resolve_latest_bundle(&only_uki, "beonux-znver4").is_err());
    let missing_verity = parse_sha256sums(&format!(
        "{d}  beonux-znver4_0.0.3.efi\n{d}  beonux-znver4_0.0.3.usr.raw.zst\n"
    ))
    .unwrap();
    assert!(resolve_latest_bundle(&missing_verity, "beonux-znver4").is_err());

    let dir = temp_dir("verify");
    let f = dir.join("payload.bin");
    fs::write(&f, b"abc").unwrap();
    assert!(verify_file_checksum(
        &f,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    )
    .is_ok());
    assert!(verify_file_checksum(&f, &"0".repeat(64)).is_err());
    assert!(verify_file_checksum(&dir.join("missing.bin"), &"0".repeat(64)).is_err());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_rollback_chooses_an_older_system_that_started_well() {
    assert_eq!(parse_uki_slot("beonux.txt"), None);
    assert_eq!(parse_uki_slot("beonux_0.0.1+abc.efi"), None);
    assert_eq!(parse_uki_slot("beonux_0.0.1+2-xyz.efi"), None);
    assert_eq!(parse_uki_slot("no-underscore.efi"), None);
    assert_eq!(parse_uki_slot("_0.0.1.efi"), None);
    assert_eq!(parse_uki_slot("beonux_.efi"), None);
    assert_eq!(parse_uki_slot("beonux_badver.efi"), None);

    let p_nodash = parse_uki_slot("beonux-znver4_0.0.2+3.efi").unwrap();
    assert_eq!(
        p_nodash.assessment,
        BootAssessment::Pending {
            tries_left: 3,
            tries_done: 0
        }
    );

    let dir = temp_dir("slots");
    assert!(discover_slots(&dir.join("missing")).is_empty());
    fs::write(dir.join("beonux-znver4_0.0.1.efi"), b"").unwrap();
    fs::write(dir.join("beonux-znver4_0.0.1+2-0.efi"), b"").unwrap();
    fs::write(dir.join("beonux-znver4_0.0.2+3-0.efi"), b"").unwrap();
    fs::write(dir.join("beonux-znver4_0.0.3+0-3.efi"), b"").unwrap();
    fs::write(dir.join("ignore.txt"), b"").unwrap();

    let slots = discover_slots(&dir);
    assert_eq!(slots.len(), 4);
    let rb = select_rollback_slot(&slots, "beonux-znver4", "0.0.2").unwrap();
    assert_eq!(rb.assessment, BootAssessment::Good);
    let trials = [parse_uki_slot("beonux-v3_0.0.1-dev.18+3.efi").unwrap()];
    assert!(select_rollback_slot(&trials, "beonux-v3", "0.0.1-dev.19").is_none());
    assert_eq!(rb.version, "0.0.1");
    assert!(select_rollback_slot(&slots, "other-id", "0.0.1").is_none());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn recovery_is_replaced_whole_or_not_at_all() {
    let image = inspect_recovery(&RecoveryPaths::default()).image_path;
    let named = image.strip_prefix("/efi").unwrap().to_str().unwrap();
    assert_eq!(named, "EFI/Linux/beonux-recovery.efi");
    let entry = render_recovery_loader_entry("0.0.1");
    assert!(
        entry.contains(&format!("efi     /{named}\n")),
        "the start menu names the file that is there: {entry}"
    );

    let dir = temp_dir("recovery");
    let paths = RecoveryPaths {
        recovery_dir: dir.join("recovery"),
        efi_entries_dir: dir.join("efi/entries"),
    };
    let empty = inspect_recovery(&paths);
    assert!(!empty.present && !empty.checksum_valid);

    assert!(upgrade_recovery_from_file(&dir.join("nope"), "0.0.1", None, &paths, false).is_err());
    let src = dir.join("src.efi");
    fs::write(&src, b"recovery-uki-payload").unwrap();
    let digest = sha256_bytes(b"recovery-uki-payload");

    assert!(upgrade_recovery_from_file(&src, "  ", None, &paths, false).is_err());
    assert!(upgrade_recovery_from_file(&src, "0.0.1\n", None, &paths, false).is_err());
    assert!(
        upgrade_recovery_from_file(&src, "0.0.1", Some(&"0".repeat(64)), &paths, false).is_err()
    );
    assert_eq!(
        upgrade_recovery_from_file(&src, "0.0.1", Some(&digest), &paths, true).unwrap(),
        digest
    );
    assert_eq!(
        upgrade_recovery_from_file(&src, "0.0.1", Some(&digest), &paths, false).unwrap(),
        digest
    );
    let bad_staged = dir.join("corrupt.part");
    fs::write(&bad_staged, b"corrupt").unwrap();
    assert!(verify_staged_recovery_file(&bad_staged, &"0".repeat(64)).is_err());
    let blocker = dir.join("blocker_file");
    fs::write(&blocker, b"x").unwrap();
    let bad_paths = RecoveryPaths {
        recovery_dir: blocker.clone(),
        efi_entries_dir: dir.join("e"),
    };
    assert!(upgrade_recovery_from_file(&src, "0.0.1", None, &bad_paths, false).is_err());
    let st = inspect_recovery(&paths);
    assert!(st.present && st.checksum_valid && st.version.as_deref() == Some("0.0.1"));
    let _ = fs::remove_dir_all(&dir);
}
