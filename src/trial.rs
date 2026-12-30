//! The trial a new system must pass before it is kept.
//!
//! `beonux-health.service` runs this once per start. It only gathers facts:
//! `beonux_decisions::has_passed_trial` decides.

#![forbid(unsafe_code)]

use crate::health::{cmd_stdout, failed_units};
use crate::runtime::SystemOps;
use beonux_decisions::has_passed_trial;

/// How many times to look, a second apart. `TimeoutStartSec` in
/// `beonux-health.service` must stay longer than this.
const LOOKS: u32 = 60;

/// Watch the system until it passes its trial, or say why it did not.
pub fn watch(ops: &dyn SystemOps) -> Result<(), String> {
    let mut login: Option<String> = None;
    let mut login_seconds = 0;
    let mut failed = None;
    for _ in 0..LOOKS {
        let now = login_run(ops);
        let same_run = now.is_some() && now == login;
        login_seconds = if same_run { login_seconds + 1 } else { 0 };
        login = now;

        failed = failed_units(ops);
        let failures = failed.as_ref().map_or(0, |units| units.len() as u32);
        if has_passed_trial(failed.is_some(), failures, login.is_some(), login_seconds) {
            return Ok(());
        }
        ops.wait_one_second();
    }
    Err(reason(failed, login.is_some()))
}

/// Identify the current run of the login screen, or `None` when it is not running.
///
/// greetd stops when its login screen does, and systemd gives every start of a
/// service a new ID. So while the ID stays the same, the login screen has not
/// restarted.
fn login_run(ops: &dyn SystemOps) -> Option<String> {
    let shown = cmd_stdout(
        ops,
        "systemctl",
        &[
            "show",
            "greetd.service",
            "--property=ActiveState,InvocationID",
        ],
    )?;
    let property = |name: &str| shown.lines().find_map(|line| line.strip_prefix(name));
    let run = property("InvocationID=").filter(|id| !id.is_empty())?;
    (property("ActiveState=") == Some("active")).then(|| run.to_string())
}

/// Say what kept the system from passing.
fn reason(failed: Option<Vec<String>>, login_running: bool) -> String {
    match failed {
        None => "could not ask systemd which services failed".to_string(),
        Some(units) if !units.is_empty() => format!("failed services: {}", units.join(", ")),
        Some(_) if !login_running => "the login screen is not running".to_string(),
        Some(_) => "the login screen keeps restarting".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::{watch, LOOKS};
    use crate::execute_cli_with;
    use crate::tests::MockOps;
    use std::path::Path;

    /// A computer whose services change over time. Each function takes the
    /// seconds since the watch began; `None` means that `systemctl` failed.
    fn machine(
        failed: fn(u32) -> Option<&'static str>,
        login: fn(u32) -> Option<String>,
    ) -> MockOps {
        let mut ops = MockOps::new(Path::new("/nonexistent"));
        ops.timeline = Some(Box::new(move |now, args| match args[0] {
            "--failed" => failed(now).map(str::to_string),
            _ => login(now),
        }));
        ops
    }

    fn no_failures(_: u32) -> Option<&'static str> {
        Some("")
    }

    fn login(state: &str, run: u32) -> Option<String> {
        Some(format!("InvocationID=run{run}\nActiveState={state}"))
    }

    fn steady(_: u32) -> Option<String> {
        login("active", 1)
    }

    #[test]
    fn a_steady_login_screen_passes_after_ten_seconds() {
        let machine = machine(no_failures, steady);
        assert_eq!(watch(&machine), Ok(()));
        assert_eq!(machine.now.get(), 10);
    }

    #[test]
    fn a_login_screen_that_keeps_restarting_never_passes() {
        // Up every time anyone looks, but never the same run for ten seconds.
        let machine = machine(no_failures, |now| login("active", now / 10));
        let reason = watch(&machine).unwrap_err();
        assert!(reason.contains("keeps restarting"), "{reason}");
        assert_eq!(machine.now.get(), LOOKS);
    }

    #[test]
    fn a_restart_starts_the_count_again() {
        let machine = machine(no_failures, |now| login("active", u32::from(now >= 9)));
        assert_eq!(watch(&machine), Ok(()));
        assert_eq!(machine.now.get(), 19);
    }

    #[test]
    fn a_login_screen_that_is_not_running_never_passes() {
        for login in [
            (|_| login("failed", 1)) as fn(u32) -> Option<String>,
            |_| login("activating", 1),
            |_| Some("ActiveState=active\nInvocationID=".to_string()),
            |_| Some("InvocationID=run1".to_string()),
            |_| None,
        ] {
            let reason = watch(&machine(no_failures, login)).unwrap_err();
            assert!(reason.contains("not running"), "{reason}");
        }
    }

    #[test]
    fn a_failed_service_is_named() {
        let machine = machine(
            |_| {
                Some("nftables.service loaded failed failed Firewall\na.mount loaded failed failed A")
            },
            steady,
        );
        let reason = watch(&machine).unwrap_err();
        assert_eq!(reason, "failed services: nftables.service, a.mount");
    }

    #[test]
    fn a_service_that_recovers_in_time_does_not_count() {
        let machine = machine(
            |now| {
                Some(if now < 20 {
                    "a.service loaded failed"
                } else {
                    ""
                })
            },
            steady,
        );
        assert_eq!(watch(&machine), Ok(()));
        assert_eq!(machine.now.get(), 20);
    }

    #[test]
    fn a_silent_systemd_never_passes() {
        let reason = watch(&machine(|_| None, steady)).unwrap_err();
        assert!(reason.contains("could not ask systemd"), "{reason}");
    }

    #[test]
    fn the_command_reports_through_its_exit_code() {
        let run = |login: fn(u32) -> Option<String>, args: &[&str]| {
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let machine = machine(no_failures, login);
            let code = execute_cli_with(args, &machine, &mut out, &mut err);
            (code, out.is_empty(), err.is_empty())
        };
        let health = ["beonux-upgrade", "health"];
        assert_eq!(run(steady, &health), (0, false, true));
        assert_eq!(run(|_| None, &health), (1, true, false));
        let extra = ["beonux-upgrade", "health", "--json"];
        assert_eq!(run(steady, &extra), (1, true, false));
    }
}
