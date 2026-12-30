//! Every input that the fuzzer kept, and every one that once found a fault, without a fuzzer.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

#[path = "../fuzz/checks/cli_parse.rs"]
mod cli_parse;
#[path = "../fuzz/checks/compare_versions.rs"]
mod compare_versions;
#[path = "../fuzz/checks/os_release.rs"]
mod os_release;
#[path = "../fuzz/checks/sha256_bytes.rs"]
mod sha256_bytes;
#[path = "../fuzz/checks/sha256sums.rs"]
mod sha256sums;
#[path = "../fuzz/checks/sockets.rs"]
mod sockets;
#[path = "../fuzz/checks/uki_slot.rs"]
mod uki_slot;

fn replay(name: &str, check: fn(&[u8])) {
    let folder = format!("{}/fuzz/corpus/fuzz_{name}", env!("CARGO_MANIFEST_DIR"));
    let mut count = 0;
    for file in std::fs::read_dir(&folder).expect(&folder) {
        check(&std::fs::read(file.unwrap().path()).unwrap());
        count += 1;
    }
    assert!(count > 1, "{folder} holds only {count} inputs");
}

#[test]
fn any_command_line_is_understood_or_refused() {
    replay("cli_parse", cli_parse::check);
}

#[test]
fn two_versions_have_one_order_both_ways() {
    replay("compare_versions", compare_versions::check);
}

#[test]
fn any_file_about_the_system_can_be_read() {
    replay("os_release", os_release::check);
}

#[test]
fn every_checksum_has_64_digits() {
    replay("sha256_bytes", sha256_bytes::check);
}

#[test]
fn no_name_in_the_signed_list_leaves_its_folder() {
    replay("sha256sums", sha256sums::check);
}

#[test]
fn any_list_of_connections_can_be_counted() {
    replay("sockets", sockets::check);
}

#[test]
fn any_name_of_a_start_file_is_a_slot_or_none() {
    replay("uki_slot", uki_slot::check);
}
