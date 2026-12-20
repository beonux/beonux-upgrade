//! `main.rs` module for `beonux-upgrade`.

#![forbid(unsafe_code)]
#![deny(clippy::all)]
#![deny(missing_docs)]

use beonux_upgrade::cli::{Command, RecoveryAction};
use beonux_upgrade::health::run_live_health_checks;
use beonux_upgrade::recovery::{inspect_recovery, upgrade_recovery_from_file, RecoveryPaths};
use beonux_upgrade::slots::{discover_slots, select_rollback_slot, BootAssessment};
use beonux_upgrade::sysupdate::{run_sysupdate, set_boot_default, trigger_reboot};
use beonux_upgrade::version::{json_escape, parse_os_release};
use std::env;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

fn read_os_meta() -> (String, String, String) {
    let raw = fs::read_to_string("/usr/lib/os-release").unwrap_or_default();
    let meta = parse_os_release(&raw);
    let pretty = meta
        .get("PRETTY_NAME")
        .cloned()
        .unwrap_or_else(|| "unknown".to_string());
    let image_id = meta
        .get("IMAGE_ID")
        .cloned()
        .unwrap_or_else(|| "unknown".to_string());
    let version = meta
        .get("IMAGE_VERSION")
        .cloned()
        .unwrap_or_else(|| "unknown".to_string());
    (pretty, image_id, version)
}

fn print_help() {
    println!(
        "beonux-upgrade {} - Atomic A/B OS & Recovery Partition Upgrader for Beonux\n\n\
Usage:\n  \
  beonux-upgrade status [--json]                             Show OS version, A/B slots, and recovery status\n  \
  beonux-upgrade check [--channel stable|testing] [--dry-run] Check for verified A/B OS updates\n  \
  beonux-upgrade apply [--version <ver>] [--dry-run] [--reboot] Apply atomic A/B update via systemd-sysupdate\n  \
  beonux-upgrade rollback [--dry-run] [--reboot]             Switch systemd-boot default to previous verified slot\n  \
  beonux-upgrade recovery status [--json]                    Inspect Beonux recovery partition integrity\n  \
  beonux-upgrade recovery upgrade --source <file> --version <ver> [--sha256 <hex>] [--dry-run]\n  \
  beonux-upgrade verify [--json]                             Run post-boot / pre-bless health checks\n  \
  beonux-upgrade clean [--dry-run]                           Prune stale temporary update artefacts",
        env!("CARGO_PKG_VERSION")
    );
}

fn cmd_status(json: bool) -> ExitCode {
    let (pretty, image_id, version) = read_os_meta();
    let slots = discover_slots(Path::new("/efi/EFI/Linux"));
    let rec = inspect_recovery(&RecoveryPaths::default());

    if json {
        println!(
            "{{\"pretty_name\":\"{}\",\"image_id\":\"{}\",\"version\":\"{}\",\"slots\":{},\"recovery_present\":{},\"recovery_valid\":{}}}",
            json_escape(&pretty),
            json_escape(&image_id),
            json_escape(&version),
            slots.len(),
            rec.present,
            rec.checksum_valid
        );
        return ExitCode::SUCCESS;
    }

    println!("=== Beonux Upgrade Status ===");
    println!("OS:        {pretty}");
    println!("Image ID:  {image_id}");
    println!("Version:   {version}");
    println!("A/B Slots: {} discovered", slots.len());
    for s in &slots {
        let state = match s.assessment {
            BootAssessment::Good => "good".to_string(),
            BootAssessment::Pending {
                tries_left,
                tries_done,
            } => format!("pending (+{tries_left}-{tries_done})"),
            BootAssessment::Failed { tries_done } => format!("failed (+0-{tries_done})"),
        };
        println!("  - {} ({}, {})", s.filename, s.version, state);
    }
    println!(
        "Recovery:  {}",
        if rec.present {
            format!(
                "v{} (SHA-256 {})",
                rec.version.as_deref().unwrap_or("unknown"),
                if rec.checksum_valid {
                    "valid"
                } else {
                    "INVALID"
                }
            )
        } else {
            "not mounted".to_string()
        }
    );
    ExitCode::SUCCESS
}

fn cmd_verify(json: bool) -> ExitCode {
    let report = run_live_health_checks();
    if json {
        println!("{}", report.to_json());
    } else {
        println!("=== Beonux Health Verification ===");
        for c in &report.checks {
            let mark = if c.passed {
                "PASS"
            } else if c.required {
                "FAIL"
            } else {
                "WARN"
            };
            println!("[{mark}] {}: {}", c.name, c.detail);
        }
    }
    if report.all_required_passed() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn main() -> ExitCode {
    match Command::parse(env::args()) {
        Ok(Command::Version) => {
            println!("beonux-upgrade {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        },
        Ok(Command::Help) => {
            print_help();
            ExitCode::SUCCESS
        },
        Ok(Command::Status { json }) => cmd_status(json),
        Ok(Command::Verify { json }) => cmd_verify(json),
        Ok(Command::Check {
            channel,
            json,
            dry_run,
        }) => match run_sysupdate(&["check-new"], dry_run) {
            Ok(out) => {
                if json {
                    println!(
                        "{{\"channel\":\"{}\",\"update_available\":true,\"output\":\"{}\"}}",
                        channel.as_str(),
                        json_escape(&out)
                    );
                } else if out.is_empty() {
                    println!(
                        "No newer Beonux release available on channel '{}'.",
                        channel.as_str()
                    );
                } else {
                    println!("{out}");
                }
                ExitCode::SUCCESS
            },
            Err(err) => {
                eprintln!("beonux-upgrade check: {err}");
                ExitCode::FAILURE
            },
        },
        Ok(Command::Apply {
            version,
            dry_run,
            reboot,
        }) => {
            let mut args = vec!["update"];
            if let Some(ref v) = version {
                args.push(v.as_str());
            }
            match run_sysupdate(&args, dry_run) {
                Ok(out) => {
                    if !out.is_empty() {
                        println!("{out}");
                    }
                    if reboot {
                        match trigger_reboot(dry_run) {
                            Ok(msg) => println!("{msg}"),
                            Err(e) => {
                                eprintln!("beonux-upgrade reboot: {e}");
                                return ExitCode::FAILURE;
                            },
                        }
                    }
                    ExitCode::SUCCESS
                },
                Err(err) => {
                    eprintln!("beonux-upgrade apply: {err}");
                    ExitCode::FAILURE
                },
            }
        },
        Ok(Command::Rollback { dry_run, reboot }) => {
            let (_pretty, image_id, current_ver) = read_os_meta();
            let slots = discover_slots(Path::new("/efi/EFI/Linux"));
            let Some(target) = select_rollback_slot(&slots, &image_id, &current_ver) else {
                eprintln!(
                    "beonux-upgrade rollback: no verified fallback slot found for {image_id} (current {current_ver})"
                );
                return ExitCode::FAILURE;
            };
            match set_boot_default(&target.filename, dry_run) {
                Ok(msg) => {
                    println!("Rollback target: {} ({})", target.filename, target.version);
                    println!("{msg}");
                    if reboot {
                        if let Err(e) = trigger_reboot(dry_run) {
                            eprintln!("beonux-upgrade reboot: {e}");
                            return ExitCode::FAILURE;
                        }
                    }
                    ExitCode::SUCCESS
                },
                Err(err) => {
                    eprintln!("beonux-upgrade rollback: {err}");
                    ExitCode::FAILURE
                },
            }
        },
        Ok(Command::Recovery(RecoveryAction::Status { json })) => {
            let rec = inspect_recovery(&RecoveryPaths::default());
            if json {
                println!(
                    "{{\"present\":{},\"version\":{},\"checksum_valid\":{}}}",
                    rec.present,
                    rec.version
                        .as_deref()
                        .map(|v| format!("\"{}\"", json_escape(v)))
                        .unwrap_or_else(|| "null".to_string()),
                    rec.checksum_valid
                );
            } else {
                println!("Recovery present: {}", rec.present);
                println!(
                    "Recovery version: {}",
                    rec.version.as_deref().unwrap_or("none")
                );
                println!("SHA-256 valid:    {}", rec.checksum_valid);
            }
            ExitCode::SUCCESS
        },
        Ok(Command::Recovery(RecoveryAction::Upgrade {
            source,
            version,
            sha256,
            dry_run,
        })) => {
            match upgrade_recovery_from_file(
                &source,
                &version,
                sha256.as_deref(),
                &RecoveryPaths::default(),
                dry_run,
            ) {
                Ok(digest) => {
                    if dry_run {
                        println!(
                            "[dry-run] Verified recovery source ({version}), SHA-256: {digest}"
                        );
                    } else {
                        println!("Recovery partition upgraded to {version} (SHA-256: {digest})");
                    }
                    ExitCode::SUCCESS
                },
                Err(err) => {
                    eprintln!("beonux-upgrade recovery upgrade: {err}");
                    ExitCode::FAILURE
                },
            }
        },
        Ok(Command::Clean { dry_run }) => match run_sysupdate(&["vacuum"], dry_run) {
            Ok(out) => {
                if !out.is_empty() {
                    println!("{out}");
                }
                ExitCode::SUCCESS
            },
            Err(err) => {
                eprintln!("beonux-upgrade clean: {err}");
                ExitCode::FAILURE
            },
        },
        Err(err) => {
            eprintln!("beonux-upgrade: {err}");
            ExitCode::FAILURE
        },
    }
}
