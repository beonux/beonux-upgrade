//! A computer that answers as each test wants, for the tests of every module.

mod arrival;
mod commands;
mod faults;
mod files;

use crate::execute_cli_with;
use crate::recovery::RecoveryPaths;
use crate::runtime::{CmdResult, SystemOps};
use std::cell::Cell;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub(crate) fn temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("beonux-upgrade-test-{tag}-{nanos}"));
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// What a mocked command prints at a given second, or `None` if it fails.
pub(crate) type Timeline = Box<dyn Fn(u32, &[&str]) -> Option<String>>;

pub(crate) struct MockOps {
    /// Seconds waited so far.
    pub(crate) now: Cell<u32>,
    /// Answers every command when set, in place of `cmds`.
    pub(crate) timeline: Option<Timeline>,
    pub(crate) files: HashMap<PathBuf, String>,
    pub(crate) paths: Vec<PathBuf>,
    cmds: HashMap<(String, Vec<String>), Result<CmdResult, String>>,
    efi_dir: PathBuf,
    rec_paths: RecoveryPaths,
}

impl MockOps {
    pub(crate) fn new(root: &Path) -> Self {
        Self {
            now: Cell::new(0),
            timeline: None,
            files: HashMap::new(),
            paths: Vec::new(),
            cmds: HashMap::new(),
            efi_dir: root.join("efi/EFI/Linux"),
            rec_paths: RecoveryPaths {
                recovery_dir: root.join("recovery"),
                efi_entries_dir: root.join("efi/loader/entries"),
            },
        }
    }

    pub(crate) fn set_cmd(&mut self, bin: &str, args: &[&str], res: Result<CmdResult, String>) {
        self.cmds.insert(
            (
                bin.to_string(),
                args.iter().map(|s| (*s).to_string()).collect(),
            ),
            res,
        );
    }
}

impl SystemOps for MockOps {
    fn read_file(&self, path: &Path) -> Option<String> {
        self.files.get(path).cloned()
    }

    fn path_exists(&self, path: &Path) -> bool {
        self.paths.iter().any(|p| p == path)
    }

    fn exec(&self, bin: &str, args: &[&str]) -> Result<CmdResult, String> {
        if let Some(timeline) = &self.timeline {
            let answer = timeline(self.now.get(), args);
            return Ok(CmdResult {
                success: answer.is_some(),
                stdout: answer.unwrap_or_default(),
                stderr: String::new(),
            });
        }
        let key = (
            bin.to_string(),
            args.iter().map(|s| (*s).to_string()).collect(),
        );
        self.cmds
            .get(&key)
            .cloned()
            .unwrap_or_else(|| Err(format!("unmocked command: {bin}")))
    }

    fn wait_one_second(&self) {
        self.now.set(self.now.get() + 1);
    }

    fn efi_linux_dir(&self) -> PathBuf {
        self.efi_dir.clone()
    }

    fn failed_version_file(&self) -> PathBuf {
        self.efi_dir.join("../../../var/failed-version")
    }

    fn recovery_paths(&self) -> RecoveryPaths {
        self.rec_paths.clone()
    }
}

pub(crate) fn run_mock(ops: &MockOps, args: &[&str]) -> (u8, String, String) {
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = execute_cli_with(args, ops, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}
