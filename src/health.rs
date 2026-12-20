//! `health.rs` module for `beonux-upgrade`.

#![forbid(unsafe_code)]

use crate::version::json_escape;
use std::path::Path;
use std::process::Command as ProcCommand;

/// Result of one individual boot or pre-upgrade health check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HealthCheck {
    /// Public API item in `beonux-upgrade`.
    pub name: &'static str,
    /// Public API item in `beonux-upgrade`.
    pub passed: bool,
    /// Public API item in `beonux-upgrade`.
    pub detail: String,
    /// Public API item in `beonux-upgrade`.
    pub required: bool,
}

/// Aggregated verification report used by `beonux-upgrade verify` and `beonux-health.service`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HealthReport {
    /// Public API item in `beonux-upgrade`.
    pub checks: Vec<HealthCheck>,
}

impl HealthReport {
    /// Public API item in `beonux-upgrade`.
    pub fn all_required_passed(&self) -> bool {
        self.checks.iter().filter(|c| c.required).all(|c| c.passed)
    }

    /// Public API item in `beonux-upgrade`.
    pub fn to_json(&self) -> String {
        let mut out = String::from("{\"healthy\":");
        out.push_str(if self.all_required_passed() {
            "true"
        } else {
            "false"
        });
        out.push_str(",\"checks\":[");
        for (i, c) in self.checks.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str(&format!(
                "{{\"name\":\"{}\",\"passed\":{},\"required\":{},\"detail\":\"{}\"}}",
                json_escape(c.name),
                c.passed,
                c.required,
                json_escape(&c.detail)
            ));
        }
        out.push_str("]}");
        out
    }
}

fn cmd_stdout(bin: &str, args: &[&str]) -> Option<String> {
    ProcCommand::new(bin)
        .args(args)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
}

fn cmd_ok(bin: &str, args: &[&str]) -> bool {
    ProcCommand::new(bin)
        .args(args)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Evaluate live host health checks for `beonux-health.service` and pre-upgrade verification.
pub fn run_live_health_checks() -> HealthReport {
    let mut checks = Vec::new();

    // 1. dm-verity on /usr
    let verity_ok = Path::new("/dev/mapper/usr").exists()
        || cmd_stdout("lsblk", &["-o", "NAME,TYPE"]).is_some_and(|s| s.contains("verity"));
    checks.push(HealthCheck {
        name: "dm-verity",
        passed: verity_ok,
        detail: if verity_ok {
            "active on /usr".to_string()
        } else {
            "not detected (non-verity host or dev environment)".to_string()
        },
        required: false,
    });

    // 2. Zero failed systemd units
    let failed_count = cmd_stdout("systemctl", &["--failed", "--no-legend", "--plain"])
        .map(|s| s.lines().filter(|l| !l.trim().is_empty()).count());
    checks.push(HealthCheck {
        name: "systemd-failed-units",
        passed: failed_count == Some(0),
        detail: failed_count.map_or_else(
            || "systemctl unavailable or failed".to_string(),
            |n| format!("{n} failed unit(s)"),
        ),
        required: true,
    });

    // 3. greetd active (required on graphical Beonux target)
    let greetd_active = cmd_ok("systemctl", &["is-active", "--quiet", "greetd.service"]);
    checks.push(HealthCheck {
        name: "greetd",
        passed: greetd_active,
        detail: if greetd_active {
            "active".to_string()
        } else {
            "inactive".to_string()
        },
        required: false,
    });

    // 4. nftables firewall active
    let nft_active = cmd_ok("systemctl", &["is-active", "--quiet", "nftables.service"]);
    checks.push(HealthCheck {
        name: "nftables",
        passed: nft_active,
        detail: if nft_active {
            "active".to_string()
        } else {
            "inactive".to_string()
        },
        required: false,
    });

    // 5. Listening sockets audit (zero non-loopback listening ports)
    checks.push(socket_check(cmd_stdout("ss", &["-tulnH"]).as_deref()));

    HealthReport { checks }
}

/// Count listening sockets in `ss -tulnH` output that bind outside loopback (`127.0.0.1` / `::1`).
pub fn count_non_loopback_sockets(ss_output: &str) -> usize {
    ss_output
        .lines()
        .filter(|line| !line.trim().is_empty())
        .filter(|line| {
            let cols: Vec<&str> = line.split_whitespace().collect();
            let Some(local_addr) = cols.get(4) else {
                return false;
            };
            !(local_addr.starts_with("127.")
                || local_addr.starts_with("[::1]:")
                || local_addr.starts_with("::1:"))
        })
        .count()
}

fn socket_check(output: Option<&str>) -> HealthCheck {
    let count = output.map(count_non_loopback_sockets);
    HealthCheck {
        name: "zero-listening-ports",
        passed: count == Some(0),
        detail: count.map_or_else(
            || "ss unavailable or failed".to_string(),
            |n| format!("{n} non-loopback listening socket(s)"),
        ),
        required: true,
    }
}

#[test]
fn failed_socket_probe_cannot_approve_a_boot() {
    assert!(!socket_check(None).passed);
    assert!(socket_check(Some("")).passed);
    assert!(!socket_check(Some("tcp LISTEN 0 100 0.0.0.0:80 0.0.0.0:*")).passed);
}
