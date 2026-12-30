//! See `fuzz/checks/uki_slot.rs`.

#![no_main]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

#[path = "../checks/uki_slot.rs"]
mod uki_slot;

libfuzzer_sys::fuzz_target!(|data: &[u8]| uki_slot::check(data));
