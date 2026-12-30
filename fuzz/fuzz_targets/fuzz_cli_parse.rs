//! See `fuzz/checks/cli_parse.rs`.

#![no_main]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

#[path = "../checks/cli_parse.rs"]
mod cli_parse;

libfuzzer_sys::fuzz_target!(|data: &[u8]| cli_parse::check(data));
