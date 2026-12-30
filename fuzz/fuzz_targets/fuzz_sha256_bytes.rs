//! See `fuzz/checks/sha256_bytes.rs`.

#![no_main]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

#[path = "../checks/sha256_bytes.rs"]
mod sha256_bytes;

libfuzzer_sys::fuzz_target!(|data: &[u8]| sha256_bytes::check(data));
