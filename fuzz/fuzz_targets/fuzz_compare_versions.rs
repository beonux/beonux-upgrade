//! See `fuzz/checks/compare_versions.rs`.

#![no_main]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

#[path = "../checks/compare_versions.rs"]
mod compare_versions;

libfuzzer_sys::fuzz_target!(|data: &[u8]| compare_versions::check(data));
