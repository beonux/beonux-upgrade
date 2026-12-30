//! See `fuzz/checks/sockets.rs`.

#![no_main]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

#[path = "../checks/sockets.rs"]
mod sockets;

libfuzzer_sys::fuzz_target!(|data: &[u8]| sockets::check(data));
