//! See `fuzz/checks/os_release.rs`.

#![no_main]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

#[path = "../checks/os_release.rs"]
mod os_release;

libfuzzer_sys::fuzz_target!(|data: &[u8]| os_release::check(data));
