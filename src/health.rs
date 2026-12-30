//! Boot and pre-upgrade health verification for `beonux-upgrade`.

#![forbid(unsafe_code)]

use crate::runtime::{HostOps, SystemOps};
use crate::version::json_escape;
use std::path::Path;

/// Result of one individual boot or pre-upgrade health check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HealthCheck {
    /// Machine-readable check identifier.
    pub name: &'static str,
    /// Whether the check passed.
    pub passed: bool,
    /// Human-readable detail string.
    pub detail: String,
    /// Whether failure blocks boot blessing.
    pub required: bool,
}

/// Aggregated verification report used by `beonux-upgrade verify` and `beonux-health.service`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HealthReport {
    /// Ordered list of individual health check outcomes.
    pub checks: Vec<HealthCheck>,
}

impl HealthReport {
    /// Return `true` iff every required health check passed.
    pub fn all_required_passed(&self) -> bool {
        self.checks.iter().filter(|c| c.required).all(|c| c.passed)
    }

    /// Serialize the health report to deterministic JSON.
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

pub(crate) fn cmd_stdout(ops: &dyn SystemOps, bin: &str, args: &[&str]) -> Option<String> {
    ops.exec(bin, args)
        .ok()
        .filter(|r| r.success)
        .map(|r| r.stdout)
}

/// List the failed services, or `None` when systemd cannot be asked.
pub(crate) fn failed_units(ops: &dyn SystemOps) -> Option<Vec<String>> {
    let list = cmd_stdout(ops, "systemctl", &["--failed", "--no-legend", "--plain"])?;
    Some(
        list.lines()
            .filter_map(|line| line.split_whitespace().next())
            .map(str::to_string)
            .collect(),
    )
}

fn cmd_ok(ops: &dyn SystemOps, bin: &str, args: &[&str]) -> bool {
    ops.exec(bin, args).is_ok_and(|r| r.success)
}

/// Evaluate health checks using a custom [`SystemOps`] provider.
pub fn run_health_checks_with(ops: &dyn SystemOps) -> HealthReport {
    let mut checks = Vec::new();

    let verity_ok = ops.path_exists(Path::new("/dev/mapper/usr"))
        || cmd_stdout(ops, "lsblk", &["-o", "NAME,TYPE"]).is_some_and(|s| s.contains("verity"));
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

    let failed_count = failed_units(ops).map(|units| units.len());
    checks.push(HealthCheck {
        name: "systemd-failed-units",
        passed: failed_count == Some(0),
        detail: failed_count.map_or_else(
            || "systemctl unavailable or failed".to_string(),
            |n| format!("{n} failed unit(s)"),
        ),
        required: true,
    });

    let greetd_active = cmd_ok(
        ops,
        "systemctl",
        &["is-active", "--quiet", "greetd.service"],
    );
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

    let nft_active = cmd_ok(
        ops,
        "systemctl",
        &["is-active", "--quiet", "nftables.service"],
    );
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

    checks.push(socket_check(cmd_stdout(ops, "ss", &["-tulnH"]).as_deref()));

    HealthReport { checks }
}

/// Evaluate live host health checks for `beonux-health.service` and pre-upgrade verification.
pub fn run_live_health_checks() -> HealthReport {
    run_health_checks_with(&HostOps)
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

fn socket_check(ss_output: Option<&str>) -> HealthCheck {
    match ss_output {
        Some(text) => {
            let exposed = count_non_loopback_sockets(text);
            HealthCheck {
                name: "listening-sockets",
                passed: exposed == 0,
                detail: format!("{exposed} non-loopback listening socket(s)"),
                required: true,
            }
        },
        None => HealthCheck {
            name: "listening-sockets",
            passed: false,
            detail: "ss unavailable or failed".to_string(),
            required: true,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::socket_check;

    #[test]
    fn failed_socket_probe_cannot_approve_a_boot() {
        let check = socket_check(None);
        assert!(!check.passed);
        assert!(check.required);
        assert!(check.detail.contains("unavailable"));
    }
}
