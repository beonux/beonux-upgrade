//! Only one change of the versions at a time. A second one would take the half-written files of the first
//! for leftovers, and delete them.

#![forbid(unsafe_code)]

use crate::cli::{Command, RecoveryAction};
use std::ffi::OsStr;
use std::io::Write;
use std::path::Path;
use std::process::Command as ProcCommand;

/// The file that is locked. The system forgets it when the computer ends.
pub const LOCK: &str = "/run/beonux-upgrade.lock";
/// The exit status when another change is at work.
pub const BUSY: u8 = 7;
/// How the program knows that it holds the lock already.
pub const HELD: &str = "BEONUX_UPGRADE_LOCKED";
/// How `flock` says that it cannot open the file.
const NO_RIGHT: u8 = 66;

/// Whether this command changes a version, a start file or what starts next.
fn is_change(command: &Command) -> bool {
    matches!(
        command,
        Command::Apply { dry_run: false, .. }
            | Command::Rollback { dry_run: false, .. }
            | Command::Clean { dry_run: false }
            | Command::Recovery(RecoveryAction::Upgrade { dry_run: false, .. })
    )
}

/// Run `program` with these words again, behind the lock, if they change something. `None`: they do not.
pub fn run_alone<E: Write>(
    words: &[String],
    program: &OsStr,
    lock: &Path,
    stderr: &mut E,
) -> Option<u8> {
    Command::parse(words).ok().filter(is_change)?;
    let conflict = BUSY.to_string();
    let done = ProcCommand::new("flock")
        .args(["--nonblock", "--conflict-exit-code", &conflict])
        .arg(lock)
        .arg(program)
        .args(words.iter().skip(1))
        .env(HELD, "1")
        .status();
    let code = done.ok().and_then(|status| status.code());
    let code = code.and_then(|code| u8::try_from(code).ok()).unwrap_or(1);
    let why = match code {
        BUSY => "another change of the versions is at work",
        NO_RIGHT => "only an administrator can change the versions: use sudo",
        _ => return Some(code),
    };
    let _ = writeln!(stderr, "beonux-upgrade: {why}");
    Some(code)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn asked(words: &[&str], program: &str, lock: &Path) -> (Option<u8>, String) {
        let words: Vec<_> = words.iter().map(|word| (*word).to_owned()).collect();
        let mut said = Vec::new();
        let code = run_alone(&words, OsStr::new(program), lock, &mut said);
        (code, String::from_utf8(said).unwrap())
    }

    fn lock(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("beonux-lock-{name}-{}", std::process::id()))
    }

    #[test]
    fn only_what_changes_something_waits_for_the_lock() {
        let lock = lock("words");
        for words in [
            &["x", "status"][..],
            &["x", "apply", "--dry-run"],
            &["x", "rollback", "--dry-run"],
            &["x", "clean", "--dry-run"],
            &["x", "recovery", "status"],
            &[
                "x",
                "recovery",
                "upgrade",
                "--source",
                "fixture",
                "--version",
                "1",
                "--dry-run",
            ],
            &["x", "check"],
            &["x", "nonsense"],
        ] {
            assert_eq!(asked(words, "true", &lock).0, None, "{words:?}");
        }
        assert!(!lock.exists());
        for words in [
            &["x", "apply"][..],
            &["x", "rollback"],
            &["x", "clean"],
            &[
                "x",
                "recovery",
                "upgrade",
                "--source",
                "fixture",
                "--version",
                "1",
            ],
        ] {
            assert_eq!(asked(words, "true", &lock), (Some(0), String::new()));
            assert_eq!(asked(words, "false", &lock).0, Some(1));
        }
        std::fs::remove_file(lock).unwrap();
    }

    #[test]
    fn a_second_change_ends_while_the_first_one_works() {
        let lock = lock("busy");
        let mut first = ProcCommand::new("flock")
            .arg(&lock)
            .args(["sh", "-c", "echo; exec sleep 60"])
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let mut ready = [0];
        let out = first.stdout.as_mut().unwrap();
        std::io::Read::read_exact(out, &mut ready).unwrap();
        let (code, said) = asked(&["x", "apply"], "true", &lock);
        assert_eq!(code, Some(BUSY));
        assert!(said.contains("another change"), "{said}");
        // Both hold it: flock itself, and the program that it has started.
        let kill = ProcCommand::new("pkill")
            .args(["-P", &first.id().to_string()])
            .status();
        assert!(kill.unwrap().success());
        first.wait().unwrap();
        assert_eq!(asked(&["x", "apply"], "true", &lock).0, Some(0));
        std::fs::remove_file(lock).unwrap();
    }

    #[test]
    fn who_may_not_change_it_reads_what_to_do() {
        let (code, said) = asked(&["x", "clean"], "true", Path::new("/nowhere/at/all"));
        assert_eq!(code, Some(NO_RIGHT));
        assert!(said.contains("use sudo"), "{said}");
    }
}
