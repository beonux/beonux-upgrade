//! `version.rs` module for `beonux-upgrade`.

#![forbid(unsafe_code)]

use beonux_decisions::version_rank;
use std::cmp::Ordering;
use std::collections::BTreeMap;

/// Release channel for A/B upgrades.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseChannel {
    /// Variant of `beonux-upgrade` enum.
    Stable,
    /// Variant of `beonux-upgrade` enum.
    Testing,
}

impl ReleaseChannel {
    /// Public API item in `beonux-upgrade`.
    pub fn parse(input: &str) -> Option<Self> {
        match input.trim().to_ascii_lowercase().as_str() {
            "stable" | "release" => Some(Self::Stable),
            "testing" | "next" | "dev" => Some(Self::Testing),
            _ => None,
        }
    }

    /// Public API item in `beonux-upgrade`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stable => "stable",
            Self::Testing => "testing",
        }
    }
}

/// Compare two dotted numeric version strings (e.g. `0.0.999` vs `0.1.0`)
/// using numeric segment ordering matching `systemd-sysupdate` / `strverscmp`.
pub fn compare_versions(a: &str, b: &str) -> Result<Ordering, String> {
    let parse = |s: &str| -> Result<Vec<u64>, String> {
        let trimmed = s.trim().strip_prefix('v').unwrap_or(s.trim());
        if trimmed.is_empty() {
            return Err("empty version string".to_string());
        }
        trimmed
            .split('.')
            .map(|part| {
                part.parse::<u64>()
                    .map_err(|_| format!("invalid numeric version segment: {part}"))
            })
            .collect()
    };

    // Core CI qualifies successive 0.0.1-dev.N builds before promoting 0.0.1.
    fn build_version(s: &str) -> Result<(&str, Option<u64>), String> {
        match s.split_once("-dev.") {
            Some((base, build)) => Ok((
                base,
                Some(
                    build
                        .parse::<u64>()
                        .map_err(|_| format!("invalid development build: {build}"))?,
                ),
            )),
            None => Ok((s, None)),
        }
    }
    let (a, a_build) = build_version(a)?;
    let (b, b_build) = build_version(b)?;
    let va = parse(a)?;
    let vb = parse(b)?;
    let max_len = va.len().max(vb.len());
    for i in 0..max_len {
        let pa = va.get(i).copied().unwrap_or(0);
        let pb = vb.get(i).copied().unwrap_or(0);
        match pa.cmp(&pb) {
            Ordering::Equal => continue,
            non_eq => return Ok(non_eq),
        }
    }
    Ok(match (a_build, b_build) {
        (Some(lhs), Some(rhs)) => lhs.cmp(&rhs),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    })
}

/// The rank `beonux-decisions` gives a version such as `0.0.2` or `0.0.2-dev.7`.
///
/// `None` if the text is not three numbers with an optional build, or if a
/// number does not fit. The build number `u32::MAX` stands for a finished
/// release, so a development build may not use it.
pub fn version_rank_of(version: &str) -> Option<u128> {
    let (base, build) = match version.split_once("-dev.") {
        Some((base, build)) => (base, build.parse().ok().filter(|n| *n != u32::MAX)?),
        None => (version, u32::MAX),
    };
    let parts: Option<Vec<u32>> = base.split('.').map(|part| part.parse().ok()).collect();
    match parts?[..] {
        [major, minor, patch] => Some(version_rank(major, minor, patch, build)),
        _ => None,
    }
}

/// Parse `/usr/lib/os-release` key-value content safely.
pub fn parse_os_release(input: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for raw_line in input.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, val)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        if key.is_empty() || !key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
            continue;
        }
        map.insert(
            key.to_string(),
            strip_matching_quotes(val.trim()).to_string(),
        );
    }
    map
}

fn strip_matching_quotes(s: &str) -> &str {
    let bytes = s.as_bytes();
    if bytes.len() >= 2
        && ((bytes[0] == b'"' && bytes[bytes.len() - 1] == b'"')
            || (bytes[0] == b'\'' && bytes[bytes.len() - 1] == b'\''))
    {
        &s[1..s.len() - 1]
    } else {
        s
    }
}

/// Escape a string for safe inclusion inside a JSON string literal.
pub fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranks_agree_with_the_order_of_versions() {
        let ordered = [
            "0.0.1-dev.1",
            "0.0.1-dev.51",
            "0.0.1",
            "0.0.2-dev.1",
            "0.0.999",
            "0.1.0",
            "1.0.0",
        ];
        for a in ordered {
            for b in ordered {
                let ranks = version_rank_of(a).cmp(&version_rank_of(b));
                assert_eq!(compare_versions(a, b), Ok(ranks), "{a} and {b}");
            }
        }
    }

    #[test]
    fn unusable_versions_have_no_rank() {
        for bad in [
            "",
            "1",
            "0.1",
            "0.0.0.1",
            "a.b.c",
            "0.0.4294967296",
            "0.0.1-dev.x",
            "0.0.1-dev.4294967295",
        ] {
            assert_eq!(version_rank_of(bad), None, "{bad}");
        }
    }
}
