//! See `fuzz/checks/sha256sums.rs`.

#![no_main]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

#[path = "../checks/sha256sums.rs"]
mod sha256sums;

libfuzzer_sys::fuzz_target!(|data: &[u8]| sha256sums::check(data));
