//! Binary entry point for `beonux-upgrade`.

#![forbid(unsafe_code)]
#![deny(clippy::all)]
#![deny(missing_docs)]

use beonux_upgrade::execute_cli_with;
use beonux_upgrade::runtime::HostOps;
use std::env;
use std::io;
use std::process::ExitCode;

fn main() -> ExitCode {
    let mut stdout = io::stdout().lock();
    let mut stderr = io::stderr().lock();
    let code = execute_cli_with(env::args(), &HostOps, &mut stdout, &mut stderr);
    ExitCode::from(code)
}
