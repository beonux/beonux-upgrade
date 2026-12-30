//! What `beonux-upgrade status` says.

#![forbid(unsafe_code)]

use crate::commands::{print_output, read_os_meta, sentence};
use crate::failed::{failed_version, FailedVersion};
use crate::recovery::{inspect_recovery, RecoveryStatus};
use crate::runtime::SystemOps;
use crate::slots::{discover_slots, BootAssessment, BootSlot};
use crate::version::json_escape;
use std::io::{ErrorKind, Write};
use std::path::Path;

/// Everything the status names. A part that this person may not read is `None`:
/// the boot partition belongs to administrators, and "none" would be wrong.
struct Status {
    pretty: String,
    image_id: String,
    version: String,
    slots: Option<Vec<BootSlot>>,
    failed: Option<FailedVersion>,
    recovery: Option<RecoveryStatus>,
}

/// Whether the system refuses this person a look into the folder.
fn is_refused(folder: &Path) -> bool {
    std::fs::read_dir(folder).is_err_and(|e| e.kind() == ErrorKind::PermissionDenied)
}

fn assessment_str(a: &BootAssessment) -> String {
    match a {
        BootAssessment::Good => "good".to_string(),
        BootAssessment::Pending {
            tries_left,
            tries_done,
        } => format!("pending({tries_left} left, {tries_done} done)"),
        BootAssessment::Failed { tries_done } => format!("failed({tries_done} tries)"),
    }
}

fn quoted_or_null(text: Option<&str>) -> String {
    text.map_or_else(|| "null".to_string(), |t| format!("\"{}\"", json_escape(t)))
}

fn slot_as_json(slot: &BootSlot) -> String {
    format!(
        "{{\"filename\":\"{}\",\"image_id\":\"{}\",\"version\":\"{}\",\"state\":\"{}\"}}",
        json_escape(&slot.filename),
        json_escape(&slot.image_id),
        json_escape(&slot.version),
        json_escape(&assessment_str(&slot.assessment)),
    )
}

fn status_as_json(status: &Status) -> String {
    let null = || "null".to_string();
    let slots = status.slots.as_ref().map_or_else(null, |slots| {
        let slots: Vec<String> = slots.iter().map(slot_as_json).collect();
        format!("[{}]", slots.join(","))
    });
    let failed = status.failed.as_ref().map_or_else(null, |f| {
        format!(
            "{{\"version\":\"{}\",\"reason\":\"{}\"}}",
            json_escape(&f.version),
            json_escape(&f.reason)
        )
    });
    let recovery = status.recovery.as_ref().map_or_else(null, |r| {
        format!(
            "{{\"present\":{},\"version\":{},\"checksum_valid\":{}}}",
            r.present,
            quoted_or_null(r.version.as_deref()),
            r.checksum_valid
        )
    });
    format!(
        "{{\"pretty_name\":\"{}\",\"image_id\":\"{}\",\"image_version\":\"{}\",\"slots\":{slots},\"failed\":{failed},\"recovery\":{recovery}}}",
        json_escape(&status.pretty),
        json_escape(&status.image_id),
        json_escape(&status.version),
    )
}

const REFUSED: &str = "only an administrator can see this (sudo beonux-upgrade status)";

fn write_status<W: Write>(status: &Status, stdout: &mut W) {
    let _ = writeln!(stdout, "=== beonux A/B Upgrade Status ===");
    let _ = writeln!(stdout, "OS:               {}", status.pretty);
    let _ = writeln!(stdout, "Image ID:         {}", status.image_id);
    let _ = writeln!(stdout, "Running Version:  {}", status.version);
    let count = status.slots.as_ref().map(|slots| slots.len().to_string());
    let _ = writeln!(
        stdout,
        "Boot Slots:       {}",
        count.as_deref().unwrap_or(REFUSED)
    );
    for s in status.slots.iter().flatten() {
        let _ = writeln!(
            stdout,
            "  - {} ({}, {})",
            s.filename,
            s.version,
            assessment_str(&s.assessment)
        );
    }
    if let Some(failed) = &status.failed {
        print_output(stdout, &sentence(failed));
    }
    let recovery = status.recovery.as_ref().map_or_else(
        || REFUSED.to_string(),
        |r| {
            format!(
                "{} (version={}, checksum_valid={})",
                if r.present { "present" } else { "missing" },
                r.version.as_deref().unwrap_or("none"),
                r.checksum_valid
            )
        },
    );
    let _ = writeln!(stdout, "Recovery UKI:     {recovery}");
}

pub(crate) fn run_status<W: Write>(ops: &dyn SystemOps, json: bool, stdout: &mut W) -> u8 {
    let (pretty, image_id, version) = read_os_meta(ops);
    let (slots, recovery) = (ops.efi_linux_dir(), ops.recovery_paths());
    let status = Status {
        pretty,
        image_id,
        version,
        slots: (!is_refused(&slots)).then(|| discover_slots(&slots)),
        failed: failed_version(ops),
        recovery: (!is_refused(&recovery.recovery_dir)).then(|| inspect_recovery(&recovery)),
    };
    if json {
        let _ = writeln!(stdout, "{}", status_as_json(&status));
    } else {
        write_status(&status, stdout);
    }
    0
}

#[cfg(test)]
mod tests {
    use super::run_status;
    use crate::tests::MockOps;
    use std::fs::{create_dir_all, remove_dir_all, set_permissions, write, Permissions};
    use std::os::unix::fs::PermissionsExt;

    /// Does not hold for root, whom no folder refuses.
    #[test]
    fn a_folder_that_a_person_may_not_read_is_not_an_empty_one() {
        let root = std::env::temp_dir().join(format!("beonux-status-{}", std::process::id()));
        let (starts, recovery) = (root.join("efi/EFI/Linux"), root.join("recovery"));
        create_dir_all(&starts).unwrap();
        create_dir_all(&recovery).unwrap();
        write(starts.join("beonux-v3_0.0.1.efi"), "").unwrap();
        let ops = MockOps::new(&root);
        let says = |json| {
            let mut out = Vec::new();
            assert_eq!(run_status(&ops, json, &mut out), 0);
            String::from_utf8(out).unwrap()
        };
        assert!(says(false).contains("Boot Slots:       1\n"));
        assert!(says(false).contains("Recovery UKI:     missing"));
        let closed = |mode| {
            for folder in [&root.join("efi"), &recovery] {
                set_permissions(folder, Permissions::from_mode(mode)).unwrap();
            }
        };
        closed(0);
        let (text, json) = (says(false), says(true));
        closed(0o700);
        remove_dir_all(&root).unwrap();
        assert!(
            text.contains("Boot Slots:       only an administrator can see this"),
            "{text}"
        );
        assert!(
            text.contains("Recovery UKI:     only an administrator can see this"),
            "{text}"
        );
        assert!(
            json.contains(r#""slots":null"#) && json.contains(r#""recovery":null"#),
            "{json}"
        );
    }
}
