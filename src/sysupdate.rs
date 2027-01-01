//! `systemd-sysupdate`, `bootctl`, and reboot orchestration for `beonux-upgrade`.

#![forbid(unsafe_code)]

use crate::runtime::{HostOps, SystemOps};
use std::path::Path;

const SYSUPDATE_CANDIDATES: &[&str] = &[
    "/usr/lib/systemd/systemd-sysupdate",
    "/lib/systemd/systemd-sysupdate",
    "/usr/bin/systemd-sysupdate",
];

/// How `systemd-sysupdate check-new --json=short` says that there is no newer version.
pub(crate) const NOTHING_NEW: &str = "\"available\":null";

/// How systemd says that the server has no such file. Before the first release that is no fault.
pub(crate) const NOT_THERE: &str = "failed with code 404";

/// How systemd says that the first signature is not right. It says so in English in every language.
pub(crate) const NOT_SIGNED: &str = "DOWNLOAD INVALID: Signature verification failed";

/// Locate the `systemd-sysupdate` binary using `ops`.
pub fn find_sysupdate_bin_with(ops: &dyn SystemOps) -> Option<&'static str> {
    SYSUPDATE_CANDIDATES
        .iter()
        .copied()
        .find(|p| ops.path_exists(Path::new(p)))
}

/// Locate the `systemd-sysupdate` binary on the live host.
pub fn find_sysupdate_bin() -> Option<&'static str> {
    find_sysupdate_bin_with(&HostOps)
}

/// Invoke `systemd-sysupdate` using `ops` (or preview in `--dry-run` mode).
pub fn run_sysupdate_with(
    ops: &dyn SystemOps,
    args: &[&str],
    dry_run: bool,
) -> Result<String, String> {
    let bin = find_sysupdate_bin_with(ops).unwrap_or("/usr/lib/systemd/systemd-sysupdate");
    if dry_run {
        return Ok(format!("[dry-run] {bin} {}", args.join(" ")));
    }
    let res = ops.exec(bin, args)?;
    // "Nothing new" ends with the same exit status as a failure. Only the JSON answer tells them apart.
    if res.success || res.stdout.contains(NOTHING_NEW) {
        Ok(res.stdout)
    } else {
        let msg = if res.stderr.is_empty() {
            res.stdout
        } else {
            res.stderr
        };
        Err(format!("{bin} {} failed: {msg}", args.join(" ")))
    }
}

/// Invoke `systemd-sysupdate` on the live host.
pub fn run_sysupdate(args: &[&str], dry_run: bool) -> Result<String, String> {
    run_sysupdate_with(&HostOps, args, dry_run)
}

/// Switch `systemd-boot` default entry using `ops`.
pub fn set_boot_default_with(
    ops: &dyn SystemOps,
    uki_filename: &str,
    dry_run: bool,
) -> Result<String, String> {
    if dry_run {
        return Ok(format!("[dry-run] bootctl set-default {uki_filename}"));
    }
    let res = ops.exec("bootctl", &["set-default", uki_filename])?;
    if res.success {
        Ok(format!("bootctl default set to {uki_filename}"))
    } else {
        Err(format!("bootctl set-default failed: {}", res.stderr))
    }
}

/// Switch `systemd-boot` default entry on the live host.
pub fn set_boot_default(uki_filename: &str, dry_run: bool) -> Result<String, String> {
    set_boot_default_with(&HostOps, uki_filename, dry_run)
}

/// Trigger a clean system reboot using `ops` (skipped in `--dry-run`).
pub fn trigger_reboot_with(ops: &dyn SystemOps, dry_run: bool) -> Result<String, String> {
    if dry_run {
        return Ok("[dry-run] systemctl reboot".to_string());
    }
    let res = ops.exec("systemctl", &["reboot"])?;
    if res.success {
        Ok("reboot initiated".to_string())
    } else {
        Err("systemctl reboot returned non-zero exit status".to_string())
    }
}

/// Trigger a clean system reboot on the live host.
pub fn trigger_reboot(dry_run: bool) -> Result<String, String> {
    trigger_reboot_with(&HostOps, dry_run)
}

#[cfg(test)]
mod tests {
    use crate::runtime::CmdResult;
    use crate::tests::{run_mock, temp_dir, MockOps};

    #[test]
    fn a_computer_without_a_newer_version_is_up_to_date() {
        let dir = temp_dir("nothing-new");
        let mut ops = MockOps::new(&dir);
        let mut check = |answer: CmdResult, words: &[&str]| {
            let bin = "/usr/lib/systemd/systemd-sysupdate";
            ops.set_cmd(bin, &["check-new", "--json=short"], Ok(answer));
            run_mock(&ops, words)
        };
        let answer = |stdout: &str, stderr: &str| CmdResult {
            success: false,
            stdout: stdout.to_string(),
            stderr: stderr.to_string(),
        };
        // systemd 263 ends with status 1 in all three cases.
        let nothing = || answer("{\"available\":null}", "Determining available update sets…");
        let (code, said, _) = check(nothing(), &["beonux-upgrade", "check"]);
        assert_eq!((code, said.contains("is up to date")), (0, true), "{said}");
        let (code, said, _) = check(nothing(), &["beonux-upgrade", "check", "--json"]);
        assert_eq!((code, said.trim()), (0, "{\"available\":null}"));
        let offline = answer("", "'(sd-pull)' failed with exit status 1.");
        let (code, said, why) = check(offline, &["beonux-upgrade", "check"]);
        assert_eq!(
            (code, said.as_str(), why.contains("sd-pull")),
            (1, "", true)
        );
        // These are the words of systemd 263, and the same in every language. Those of gpg differ.
        let forged = || {
            answer(
                "",
                "gpg: Keine passende Signatur\nDOWNLOAD INVALID: Signature verification failed.\n'(sd-pull)' failed with exit status 1.",
            )
        };
        for words in [
            &["beonux-upgrade", "check"][..],
            &["beonux-upgrade", "check", "--json"],
        ] {
            let (code, said, why) = check(forged(), words);
            assert_eq!((code, said.as_str(), why.contains("gpg: ")), (3, "", true));
        }
        let none = || {
            let address = "https://example.org/SHA256SUMS";
            let lines =
                format!("Pulling.\nHTTP request to {address} failed with code 404.\nExiting.");
            answer("", &lines)
        };
        let (code, said, why) = check(none(), &["beonux-upgrade", "check"]);
        assert_eq!((code, said.as_str()), (5, ""));
        assert_eq!(why, "beonux-upgrade check: nothing is released yet\n");
        // A program gets the whole reason, as before.
        let (code, _, why) = check(none(), &["beonux-upgrade", "check", "--json"]);
        assert_eq!((code, why.contains("code 404")), (1, true));
        let mut strange = answer("[]", "");
        strange.success = true;
        let (code, said, why) = check(strange, &["beonux-upgrade", "check"]);
        assert_eq!(
            (code, said.as_str(), why.contains("unknown answer")),
            (1, "", true)
        );
    }
}
