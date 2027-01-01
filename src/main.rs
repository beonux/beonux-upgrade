//! Binary entry point for `beonux-upgrade`.

#![forbid(unsafe_code)]
#![deny(clippy::all)]
#![warn(missing_docs)]

use beonux_upgrade::runtime::HostOps;
use beonux_upgrade::{alone, execute_cli_with};
use std::env;
use std::io;
use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let words: Vec<String> = env::args().collect();
    if env::var_os(alone::HELD).is_none() {
        let program = env::current_exe().unwrap_or_default();
        let lock = Path::new(alone::LOCK);
        let done = alone::run_alone(&words, program.as_os_str(), lock, &mut io::stderr());
        if let Some(code) = done {
            return ExitCode::from(code);
        }
    }
    let mut stdout = io::stdout().lock();
    let mut stderr = io::stderr().lock();
    let code = execute_cli_with(words, &HostOps, &mut stdout, &mut stderr);
    ExitCode::from(code)
}
