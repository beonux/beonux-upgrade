//! The version that did not pass its trial on this computer.
//!
//! A new version that fails gives way to the one before it, by itself. Without
//! a note, nobody would learn which one it was, and it would be offered again.
//! The note is one file with two lines: the version, and what kept it from
//! passing. Everybody may read it, as the desktop does.
//! `beonux_decisions::may_offer` decides what is offered.

#![forbid(unsafe_code)]

use crate::runtime::SystemOps;
use crate::slots::{discover_slots, BootAssessment, BootSlot};
use crate::version::version_rank_of;
use beonux_decisions::may_offer;
use std::fs;
use std::io;

/// A version that did not pass its trial.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailedVersion {
    /// The version, such as `0.0.2`.
    pub version: String,
    /// What kept it from passing, in one line.
    pub reason: String,
}

/// Read the note. A missing or empty one means that no version has failed.
pub fn failed_version(ops: &dyn SystemOps) -> Option<FailedVersion> {
    let text = fs::read_to_string(ops.failed_version_file()).ok()?;
    let mut lines = text.lines();
    let version = lines
        .next()
        .filter(|v| version_rank_of(v).is_some())?
        .to_string();
    let reason = lines
        .next()
        .unwrap_or("the reason is not known")
        .to_string();
    Some(FailedVersion { version, reason })
}

/// Write the note whole or not at all: a computer may stop at any moment of a trial.
fn write(ops: &dyn SystemOps, failed: &FailedVersion) -> io::Result<()> {
    let path = ops.failed_version_file();
    let new = path.with_extension("new");
    fs::create_dir_all(path.with_file_name(""))
        .and_then(|()| fs::write(&new, format!("{}\n{}\n", failed.version, failed.reason)))
        .and_then(|()| fs::File::open(&new))
        .and_then(|file| file.sync_all())
        .and_then(|()| fs::rename(&new, path))
}

/// The number of starts of a copy that has not been approved.
fn unapproved_starts(slot: &BootSlot) -> u32 {
    match slot.assessment {
        BootAssessment::Good => 0,
        BootAssessment::Pending { tries_done, .. } | BootAssessment::Failed { tries_done } => {
            tries_done
        },
    }
}

/// A newer copy on this computer that was started and never approved. This finds
/// one that stopped too early to write anything itself.
fn given_up(slots: &[BootSlot], image_id: &str, running: &str) -> Option<FailedVersion> {
    let running = version_rank_of(running)?;
    slots
        .iter()
        .filter(|s| s.image_id == image_id && version_rank_of(&s.version) > Some(running))
        .find(|s| unapproved_starts(s) > 0)
        .map(|s| FailedVersion {
            version: s.version.clone(),
            reason: format!(
                "started {} time(s) and never approved",
                unapproved_starts(s)
            ),
        })
}

/// Whether the running copy still has to be approved.
fn is_on_trial(slots: &[BootSlot], image_id: &str, running: &str) -> bool {
    slots.iter().any(|s| {
        s.image_id == image_id && s.version == running && s.assessment != BootAssessment::Good
    })
}

/// Keep the note right after a trial that ended with `outcome`.
///
/// A copy that was approved before and has a bad day is not a failed version:
/// it is the one the computer goes back to.
pub fn note_outcome(
    ops: &dyn SystemOps,
    image_id: &str,
    running: &str,
    outcome: Result<(), &str>,
) -> io::Result<()> {
    let slots = discover_slots(&ops.efi_linux_dir());
    let known = failed_version(ops);
    match outcome {
        Err(reason) if is_on_trial(&slots, image_id, running) => write(
            ops,
            &FailedVersion {
                version: running.to_string(),
                reason: reason.to_string(),
            },
        ),
        Ok(()) if known.as_ref().is_some_and(|f| f.version == running) => {
            fs::remove_file(ops.failed_version_file())
        },
        _ => note_given_up(ops, image_id, running),
    }
}

/// Write down a newer copy that was started here and never approved, unless its note is there.
pub fn note_given_up(ops: &dyn SystemOps, image_id: &str, running: &str) -> io::Result<()> {
    match given_up(&discover_slots(&ops.efi_linux_dir()), image_id, running) {
        // The note of that version itself says more than its name does.
        Some(found) if failed_version(ops).is_none_or(|f| f.version != found.version) => {
            write(ops, &found)
        },
        _ => Ok(()),
    }
}

/// The failed version, if it is the one that would be offered now.
///
/// A version whose place in the order is not known is left to systemd-sysupdate.
pub fn refused_offer(ops: &dyn SystemOps, running: &str, candidate: &str) -> Option<FailedVersion> {
    let failed = failed_version(ops)?;
    let (running, candidate) = (version_rank_of(running)?, version_rank_of(candidate)?);
    // `failed_version` gives no version without a rank.
    let rank = version_rank_of(&failed.version).unwrap_or_default();
    (!may_offer(running, candidate, true, rank)).then_some(failed)
}

#[cfg(test)]
mod tests {
    use super::{failed_version, note_outcome, refused_offer, FailedVersion};
    use crate::execute_cli_with;
    use crate::runtime::SystemOps;
    use crate::tests::MockOps;
    use std::fs;
    use std::path::PathBuf;

    /// A computer with these start files, in a folder of its own that goes away with it.
    struct Computer {
        ops: MockOps,
        root: PathBuf,
    }

    impl Computer {
        fn new(name: &str, running: &str, files: &[&str]) -> Self {
            let root =
                std::env::temp_dir().join(format!("beonux-failed-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            let mut ops = MockOps::new(&root);
            ops.files.insert(
                PathBuf::from("/usr/lib/os-release"),
                format!("IMAGE_ID=beonux-v3\nIMAGE_VERSION={running}\n"),
            );
            fs::create_dir_all(ops.efi_linux_dir()).unwrap();
            for file in files {
                fs::write(ops.efi_linux_dir().join(file), "").unwrap();
            }
            Self { ops, root }
        }

        fn note(&self, running: &str, outcome: Result<(), &str>) -> Option<(String, String)> {
            note_outcome(&self.ops, "beonux-v3", running, outcome).unwrap();
            failed_version(&self.ops).map(|f| (f.version, f.reason))
        }

        /// Run a command on a computer whose programs answer like this.
        fn run(
            &mut self,
            args: &[&str],
            answers: fn(&[&str]) -> Option<&'static str>,
        ) -> (u8, String) {
            self.ops.timeline = Some(Box::new(move |_, args| answers(args).map(str::to_string)));
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let code = execute_cli_with(
                [&["beonux-upgrade"], args].concat(),
                &self.ops,
                &mut out,
                &mut err,
            );
            (code, String::from_utf8([out, err].concat()).unwrap())
        }
    }

    impl Drop for Computer {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    fn pair(version: &str, reason: &str) -> Option<(String, String)> {
        Some((version.to_string(), reason.to_string()))
    }

    #[test]
    fn a_version_that_fails_its_trial_is_noted_and_forgotten_when_it_passes() {
        let computer = Computer::new(
            "trial",
            "0.0.2",
            &["beonux-v3_0.0.1.efi", "beonux-v3_0.0.2+2-1.efi"],
        );
        assert_eq!(computer.note("0.0.2", Ok(())), None);
        let failed = pair("0.0.2", "the login screen keeps restarting");
        assert_eq!(
            computer.note("0.0.2", Err("the login screen keeps restarting")),
            failed
        );
        assert_eq!(computer.note("0.0.2", Ok(())), None);
    }

    #[test]
    fn an_approved_version_with_a_bad_day_is_not_a_failed_one() {
        let computer = Computer::new(
            "approved",
            "0.0.1",
            &["beonux-v3_0.0.1.efi", "beonux-znver4_0.0.2+0-3.efi"],
        );
        assert_eq!(
            computer.note("0.0.1", Err("failed services: a.service")),
            None
        );
    }

    #[test]
    fn a_version_that_stopped_before_it_could_write_is_found_by_the_next_start() {
        let computer = Computer::new(
            "silent",
            "0.0.1",
            &["beonux-v3_0.0.1.efi", "beonux-v3_0.0.2+0-3.efi"],
        );
        let found = pair("0.0.2", "started 3 time(s) and never approved");
        assert_eq!(computer.note("0.0.1", Ok(())), found);
        // Its own note says more, so the next start leaves that as it is.
        fs::write(
            computer.ops.failed_version_file(),
            "0.0.2\nfailed services: a.service\n",
        )
        .unwrap();
        let own = pair("0.0.2", "failed services: a.service");
        assert_eq!(computer.note("0.0.1", Ok(())), own);
        assert_eq!(computer.note("a version nobody can place", Ok(())), own);
    }

    #[test]
    fn an_update_that_waits_or_was_left_by_choice_has_not_failed() {
        // Somebody kept 0.0.2 and went back to 0.0.1 later.
        let left = Computer::new(
            "left",
            "0.0.1",
            &["beonux-v3_0.0.1.efi", "beonux-v3_0.0.2.efi"],
        );
        assert_eq!(left.note("0.0.1", Ok(())), None);
        let computer = Computer::new(
            "waiting",
            "0.0.1",
            &["beonux-v3_0.0.1.efi", "beonux-v3_0.0.2+3.efi"],
        );
        assert_eq!(computer.note("0.0.1", Ok(())), None);
    }

    #[test]
    fn a_damaged_note_counts_as_none() {
        let computer = Computer::new("damaged", "0.0.1", &[]);
        fs::create_dir_all(computer.ops.failed_version_file().with_file_name("")).unwrap();
        for (text, expected) in [
            ("", None),
            ("\n", None),
            ("rm -rf\nx\n", None),
            ("0.0.2", pair("0.0.2", "the reason is not known")),
        ] {
            fs::write(computer.ops.failed_version_file(), text).unwrap();
            assert_eq!(
                failed_version(&computer.ops).map(|f| (f.version, f.reason)),
                expected,
                "{text:?}"
            );
        }
    }

    #[test]
    fn only_the_version_that_failed_is_refused() {
        let computer = Computer::new("offer", "0.0.1", &["beonux-v3_0.0.2+0-3.efi"]);
        assert_eq!(refused_offer(&computer.ops, "0.0.1", "0.0.2"), None);
        computer.note("0.0.1", Ok(()));
        let failed = FailedVersion {
            version: "0.0.2".into(),
            reason: "started 3 time(s) and never approved".into(),
        };
        assert_eq!(refused_offer(&computer.ops, "0.0.1", "0.0.2"), Some(failed));
        for (running, candidate) in [
            ("0.0.1", "0.0.3"),
            ("?", "0.0.2"),
            ("0.0.1", "?"),
            ("0.0.1", ""),
        ] {
            assert_eq!(
                refused_offer(&computer.ops, running, candidate),
                None,
                "{running} {candidate}"
            );
        }
    }

    #[test]
    fn a_person_reads_which_version_failed_and_is_offered_the_next_one() {
        let mut computer = Computer::new(
            "words",
            "0.0.1",
            &["beonux-v3_0.0.1.efi", "beonux-v3_0.0.2+0-3.efi"],
        );
        let said = "Version 0.0.2 did not pass its trial on this computer (started 3 time(s) and never approved). \
                    It is not offered again.\n";
        assert_eq!(
            computer.run(&["check"], |_| Some("{\"available\":\"0.0.2\"}")),
            (0, "0.0.2\n".to_string())
        );
        let steady = |args: &[&str]| {
            Some(if args[0] == "--failed" {
                ""
            } else {
                "ActiveState=active\nInvocationID=1"
            })
        };
        assert_eq!(computer.run(&["health"], steady).0, 0);
        assert_eq!(
            computer.run(&["check"], |_| Some("{\"available\":\"0.0.2\"}")),
            (0, said.to_string())
        );
        assert_eq!(
            computer.run(&["check"], |_| Some("{\"available\":\"0.0.3\"}")),
            (0, "0.0.3\n".to_string())
        );
        for (answer, printed) in [
            (
                (|_| Some("{\"available\":\"0.0.2\"}")) as fn(&[&str]) -> Option<&'static str>,
                "{\"available\":null}\n",
            ),
            (
                |_| Some("{\"available\":\"0.0.3\"}"),
                "{\"available\":\"0.0.3\"}\n",
            ),
            (|_| Some("[]"), "[]\n"),
        ] {
            assert_eq!(
                computer.run(&["check", "--json"], answer),
                (0, printed.to_string())
            );
        }
        assert!(computer.run(&["status"], |_| None).1.contains(said));
        let status = computer.run(&["status", "--json"], |_| None).1;
        assert!(
            status.contains("\"failed\":{\"version\":\"0.0.2\",\"reason\":\"started 3 time(s)"),
            "{status}"
        );
    }

    #[test]
    fn a_trial_is_judged_even_when_the_note_cannot_be_written() {
        let mut computer = Computer::new("full", "0.0.2", &["beonux-v3_0.0.2+2-1.efi"]);
        // A file where the folder of the note belongs.
        fs::write(computer.root.join("var"), "").unwrap();
        let (code, said) = computer.run(&["health"], |_| None);
        assert_eq!(code, 1);
        assert!(said.contains("could not be noted"), "{said}");
        assert!(said.contains("could not ask systemd"), "{said}");
        assert_eq!(failed_version(&computer.ops), None);
    }

    #[test]
    fn every_start_looks_for_a_version_that_was_given_up() {
        let mut computer = Computer::new(
            "note",
            "0.0.1",
            &["beonux-v3_0.0.1.efi", "beonux-v3_0.0.2+2-1.efi"],
        );
        assert_eq!(computer.run(&["note"], |_| None), (0, String::new()));
        assert_eq!(failed_version(&computer.ops).unwrap().version, "0.0.2");
        assert_eq!(computer.run(&["note", "--json"], |_| None).0, 1);
        fs::remove_dir_all(computer.root.join("var")).unwrap();
        fs::write(computer.root.join("var"), "").unwrap();
        let (code, said) = computer.run(&["note"], |_| None);
        assert_eq!(code, 1);
        assert!(said.contains("could not be noted"), "{said}");
    }
}
