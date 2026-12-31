//! `version.rs` module for `beonux-upgrade`.

#![forbid(unsafe_code)]

use beonux_decisions::version_rank;
use std::cmp::Ordering;
use std::collections::BTreeMap;

/// Compare two dotted numeric version strings (e.g. `0.0.999` vs `0.1.0`)
/// using numeric segment ordering matching `systemd-sysupdate` / `strverscmp`.
pub fn compare_versions(a: &str, b: &str) -> Result<Ordering, String> {
    Ok(ranks(a)?.cmp(&ranks(b)?))
}

/// The numbers of a version, and its place among the builds of it. Core qualifies one
/// 0.0.1-dev.N after the other before 0.0.1 itself, so every such build comes before it.
fn ranks(version: &str) -> Result<(Vec<u64>, bool, u64), String> {
    let (numbers, build) = match version.split_once("-dev.") {
        Some((numbers, build)) => (numbers, Some(build)),
        None => (version, None),
    };
    let wrong = |_| format!("invalid development build: {}", build.unwrap_or_default());
    let place = build.map_or(Ok(0), str::parse::<u64>).map_err(wrong)?;
    let numbers = numbers.trim();
    let numbers = numbers.strip_prefix('v').unwrap_or(numbers);
    if numbers.is_empty() {
        return Err("empty version string".to_string());
    }
    let number = |part: &str| {
        part.parse::<u64>()
            .map_err(|_| format!("invalid numeric version segment: {part}"))
    };
    let mut numbers: Vec<u64> = numbers.split('.').map(number).collect::<Result<_, _>>()?;
    // 1.2 and 1.2.0 are the same version.
    while numbers.last() == Some(&0) {
        numbers.pop();
    }
    Ok((numbers, build.is_none(), place))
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

/// Whether this is exactly how a release writes its version: `0.0.2` or `0.0.2-dev.7`.
///
/// `systemd-sysupdate` takes many other texts for a version, and may put them before every real one.
pub fn is_plain_version(version: &str) -> bool {
    let is_plain = |part: &str| part.parse::<u32>().is_ok_and(|n| n.to_string() == part);
    let numbers = version.replacen("-dev.", ".", 1);
    version_rank_of(version).is_some() && numbers.split('.').all(is_plain)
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
