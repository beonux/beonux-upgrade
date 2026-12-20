//! Zero-dependency, memory-safe A/B OS and recovery partition upgrade library for `beonux`.

#![forbid(unsafe_code)]
#![deny(clippy::all)]
#![deny(missing_docs)]

pub mod cli;
pub mod health;
pub mod i18n;
pub mod manifest;
pub mod recovery;
pub mod slots;
pub mod sysupdate;
pub mod version;

#[cfg(test)]
mod tests {
    use crate::cli::{Command, RecoveryAction};
    use crate::health::count_non_loopback_sockets;
    use crate::manifest::{
        parse_sha256sums, resolve_latest_bundle, sha256_bytes, verify_file_checksum,
    };
    use crate::recovery::{inspect_recovery, upgrade_recovery_from_file, RecoveryPaths};
    use crate::slots::{parse_uki_slot, select_rollback_slot, BootAssessment};
    use crate::version::{compare_versions, parse_os_release, ReleaseChannel};
    use std::cmp::Ordering;
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("beonux-upgrade-test-{tag}-{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn sha256_matches_nist_fips_180_4_vectors() {
        assert_eq!(
            sha256_bytes(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_bytes(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_bytes(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    #[test]
    fn version_ordering_and_rollover() {
        assert_eq!(compare_versions("0.0.1", "0.0.2").unwrap(), Ordering::Less);
        assert_eq!(
            compare_versions("0.0.999", "0.1.0").unwrap(),
            Ordering::Less
        );
        assert_eq!(
            compare_versions("v0.1.0", "0.1.0").unwrap(),
            Ordering::Equal
        );
        assert!(compare_versions("0.0.abc", "0.0.1").is_err());
    }

    #[test]
    fn os_release_parsing() {
        let parsed =
            parse_os_release("NAME=\"Beonux\"\nIMAGE_ID=beonux-znver4\nIMAGE_VERSION='0.0.1'\n");
        assert_eq!(parsed.get("NAME").map(String::as_str), Some("Beonux"));
        assert_eq!(
            parsed.get("IMAGE_ID").map(String::as_str),
            Some("beonux-znver4")
        );
        assert_eq!(
            parsed.get("IMAGE_VERSION").map(String::as_str),
            Some("0.0.1")
        );
    }

    #[test]
    fn sha256sums_manifest_and_bundle_resolution() {
        let h1 = "a".repeat(64);
        let h2 = "b".repeat(64);
        let h3 = "c".repeat(64);
        let manifest = format!(
            "# Beonux SHA256SUMS\n\
             {h1}  beonux-znver4_0.0.1.efi\n\
             {h2}  beonux-znver4_0.0.1.usr.raw.zst\n\
             {h3}  beonux-znver4_0.0.1.usr-verity.raw.zst\n\
             {h1}  beonux-znver4_0.0.2.efi\n\
             {h2}  beonux-znver4_0.0.2.usr.raw.zst\n\
             {h3}  beonux-znver4_0.0.2.usr-verity.raw.zst\n"
        );
        let entries = parse_sha256sums(&manifest).expect("valid manifest");
        let latest = resolve_latest_bundle(&entries, "beonux-znver4").expect("bundle");
        assert_eq!(latest.version, "0.0.2");
        assert_eq!(latest.uki.filename, "beonux-znver4_0.0.2.efi");

        // Reject path traversal & invalid hex
        assert!(parse_sha256sums(&format!("{h1}  ../evil.efi")).is_err());
        assert!(parse_sha256sums("short  beonux.efi").is_err());
    }

    #[test]
    fn uki_slot_parsing_and_rollback_selection() {
        let good = parse_uki_slot("beonux-znver4_0.0.1.efi").unwrap();
        assert_eq!(good.assessment, BootAssessment::Good);

        let pending = parse_uki_slot("beonux-znver4_0.0.2+3-0.efi").unwrap();
        assert_eq!(
            pending.assessment,
            BootAssessment::Pending {
                tries_left: 3,
                tries_done: 0
            }
        );

        let failed = parse_uki_slot("beonux-znver4_0.0.3+0-3.efi").unwrap();
        assert_eq!(failed.assessment, BootAssessment::Failed { tries_done: 3 });

        let slots = vec![failed, pending, good.clone()];
        let target = select_rollback_slot(&slots, "beonux-znver4", "0.0.2").unwrap();
        assert_eq!(target.filename, good.filename);
    }

    #[test]
    fn recovery_upgrade_stages_verifies_and_commits_atomically() {
        let dir = temp_dir("recovery");
        let src = dir.join("source.efi");
        fs::write(&src, b"beonux-recovery-uki-payload-v0.0.2").unwrap();
        let expected = sha256_bytes(b"beonux-recovery-uki-payload-v0.0.2");

        let paths = RecoveryPaths {
            recovery_dir: dir.join("recovery"),
            efi_entries_dir: dir.join("efi/loader/entries"),
        };

        // Reject wrong checksum
        assert!(
            upgrade_recovery_from_file(&src, "0.0.2", Some(&"0".repeat(64)), &paths, false)
                .is_err()
        );

        // Dry run writes nothing
        let dry_hash =
            upgrade_recovery_from_file(&src, "0.0.2", Some(&expected), &paths, true).unwrap();
        assert_eq!(dry_hash, expected);
        assert!(!inspect_recovery(&paths).present);

        // Real atomic upgrade
        let committed =
            upgrade_recovery_from_file(&src, "0.0.2", Some(&expected), &paths, false).unwrap();
        assert_eq!(committed, expected);

        let status = inspect_recovery(&paths);
        assert!(status.present);
        assert!(status.checksum_valid);
        assert_eq!(status.version.as_deref(), Some("0.0.2"));
        assert!(verify_file_checksum(&status.image_path, &expected).is_ok());

        let loader =
            fs::read_to_string(paths.efi_entries_dir.join("beonux-recovery.conf")).unwrap();
        assert!(loader.contains("Beonux OS Recovery (0.0.2)"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn health_socket_counter_allows_loopback_and_flags_exposed_ports() {
        let clean = "tcp LISTEN 0 128 127.0.0.1:11434 0.0.0.0:*\n\
                     tcp LISTEN 0 128 [::1]:5355 [::]:*\n";
        assert_eq!(count_non_loopback_sockets(clean), 0);

        let exposed = "tcp LISTEN 0 128 0.0.0.0:22 0.0.0.0:*\n\
                       tcp LISTEN 0 128 127.0.0.1:11434 0.0.0.0:*\n";
        assert_eq!(count_non_loopback_sockets(exposed), 1);
    }

    #[test]
    fn cli_command_parsing() {
        assert_eq!(Command::parse(["beonux-upgrade"]).unwrap(), Command::Help);
        assert_eq!(
            Command::parse(["beonux-upgrade", "status", "--json"]).unwrap(),
            Command::Status { json: true }
        );
        assert_eq!(
            Command::parse([
                "beonux-upgrade",
                "check",
                "--channel",
                "testing",
                "--dry-run"
            ])
            .unwrap(),
            Command::Check {
                channel: ReleaseChannel::Testing,
                json: false,
                dry_run: true,
            }
        );
        assert_eq!(
            Command::parse([
                "beonux-upgrade",
                "apply",
                "--version",
                "0.0.2",
                "--dry-run",
                "--reboot"
            ])
            .unwrap(),
            Command::Apply {
                version: Some("0.0.2".to_string()),
                dry_run: true,
                reboot: true,
            }
        );
        assert_eq!(
            Command::parse(["beonux-upgrade", "rollback", "--dry-run"]).unwrap(),
            Command::Rollback {
                dry_run: true,
                reboot: false,
            }
        );
        assert_eq!(
            Command::parse([
                "beonux-upgrade",
                "recovery",
                "upgrade",
                "--source",
                "/tmp/r.efi",
                "--version",
                "0.0.2",
                "--dry-run"
            ])
            .unwrap(),
            Command::Recovery(RecoveryAction::Upgrade {
                source: PathBuf::from("/tmp/r.efi"),
                version: "0.0.2".to_string(),
                sha256: None,
                dry_run: true,
            })
        );
        assert_eq!(
            Command::parse(["beonux-upgrade", "verify", "--json"]).unwrap(),
            Command::Verify { json: true }
        );
        assert_eq!(
            Command::parse(["beonux-upgrade", "clean", "--dry-run"]).unwrap(),
            Command::Clean { dry_run: true }
        );
    }

    #[test]
    fn localization_100_percent_completeness_and_placeholder_parity() {
        use crate::i18n::{extract_placeholders, format_message, translate, Locale, MessageKey};
        assert_eq!(Locale::ALL.len(), 6);
        assert_eq!(Locale::parse("en_GB.UTF-8"), Some(Locale::EnGb));
        assert_eq!(Locale::parse("en_US.UTF-8"), Some(Locale::EnUs));
        assert_eq!(Locale::parse("fr-FR"), Some(Locale::FrFr));
        assert_eq!(Locale::parse("de_DE@euro"), Some(Locale::DeDe));
        assert_eq!(Locale::parse("es"), Some(Locale::EsEs));
        assert_eq!(Locale::parse("ja_JP.UTF-8"), Some(Locale::JaJp));
        assert_eq!(Locale::parse("C"), None);
        assert_eq!(
            Locale::from_env_vars(&[None, Some("C"), Some("fr")]),
            Locale::FrFr
        );
        assert_eq!(Locale::from_env_vars(&[None]), Locale::EnGb);
        for loc in Locale::ALL {
            assert!(!loc.code().is_empty());
            assert!(loc.posix().ends_with(".UTF-8"));
        }
        for key in MessageKey::ALL {
            let base = extract_placeholders(translate(Locale::EnGb, key));
            for loc in Locale::ALL {
                let text = translate(loc, key);
                assert!(!text.trim().is_empty());
                assert!(
                    !text.contains("Beonux"),
                    "capitalized brand in {loc:?}/{key:?}"
                );
                assert_eq!(
                    extract_placeholders(text),
                    base,
                    "placeholder mismatch {loc:?}/{key:?}"
                );
            }
        }
        let msg = format_message(
            Locale::FrFr,
            MessageKey::UpdateAvailable,
            &["0.0.1", "0.0.2"],
        );
        assert!(msg.contains("0.0.1") && msg.contains("0.0.2"));
    }
}
