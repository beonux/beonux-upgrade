#![forbid(unsafe_code)]
#![deny(clippy::all)]

use std::cmp::Ordering;
use std::collections::BTreeMap;

/// Supported AMD P-State EPP / system power profiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerMode {
    Saver,
    Balanced,
    Performance,
}

impl PowerMode {
    /// Parse a power mode name (case-insensitive).
    pub fn parse(input: &str) -> Option<Self> {
        match input.trim().to_ascii_lowercase().as_str() {
            "saver" | "power-saver" | "powersave" => Some(Self::Saver),
            "balanced" | "balance_performance" => Some(Self::Balanced),
            "performance" | "perf" => Some(Self::Performance),
            _ => None,
        }
    }

    /// Cycle to the next mode: Saver -> Balanced -> Performance -> Saver.
    pub fn next(self) -> Self {
        match self {
            Self::Saver => Self::Balanced,
            Self::Balanced => Self::Performance,
            Self::Performance => Self::Saver,
        }
    }

    /// Return the corresponding AMD P-State EPP kernel hint.
    pub fn epp_hint(self) -> &'static str {
        match self {
            Self::Saver => "power",
            Self::Balanced => "balance_performance",
            Self::Performance => "performance",
        }
    }

    /// Human-readable display label for the shell UI.
    pub fn label(self) -> &'static str {
        match self {
            Self::Saver => "Saver",
            Self::Balanced => "Balanced",
            Self::Performance => "Performance",
        }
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
        let cleaned = strip_matching_quotes(val.trim());
        map.insert(key.to_string(), cleaned.to_string());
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

/// A validated entry from a `systemd-sysupdate` `SHA256SUMS` manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChecksumEntry {
    pub sha256: String,
    pub filename: String,
}

/// Parse and strictly validate a `SHA256SUMS` OTA manifest.
/// Rejects invalid hex digests, path traversal (`..`), slashes, or control characters.
pub fn parse_sha256sums(input: &str) -> Result<Vec<ChecksumEntry>, String> {
    let mut entries = Vec::new();
    for (idx, raw_line) in input.lines().enumerate() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(digest) = parts.next() else {
            continue;
        };
        let Some(raw_name) = parts.next() else {
            return Err(format!("line {}: missing filename", idx + 1));
        };
        if parts.next().is_some() {
            return Err(format!("line {}: unexpected extra tokens", idx + 1));
        }
        if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(format!("line {}: invalid sha256 digest", idx + 1));
        }
        let filename = raw_name.strip_prefix('*').unwrap_or(raw_name);
        if filename.is_empty()
            || filename.contains('/')
            || filename.contains('\\')
            || filename.contains("..")
            || filename.bytes().any(|b| b.is_ascii_control())
        {
            return Err(format!("line {}: unsafe filename", idx + 1));
        }
        entries.push(ChecksumEntry {
            sha256: digest.to_ascii_lowercase(),
            filename: filename.to_string(),
        });
    }
    Ok(entries)
}

/// Parsed CLI command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Status,
    Doctor,
    CheckUpdate,
    Update,
    Dotfiles,
    PowerMode(Option<PowerMode>),
    Version,
    Help,
}

impl Command {
    pub fn parse<I, S>(args: I) -> Result<Self, String>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut iter = args.into_iter();
        let _bin = iter.next();
        let Some(cmd) = iter.next() else {
            return Ok(Self::Help);
        };
        match cmd.as_ref() {
            "status" => Ok(Self::Status),
            "doctor" => Ok(Self::Doctor),
            "check-update" => Ok(Self::CheckUpdate),
            "update" => Ok(Self::Update),
            "dotfiles" => Ok(Self::Dotfiles),
            "power-mode" => match iter.next() {
                None => Ok(Self::PowerMode(None)),
                Some(m) => PowerMode::parse(m.as_ref())
                    .map(|pm| Self::PowerMode(Some(pm)))
                    .ok_or_else(|| format!("unknown power mode: {}", m.as_ref())),
            },
            "-V" | "--version" | "version" => Ok(Self::Version),
            "-h" | "--help" | "help" => Ok(Self::Help),
            other => Err(format!("unknown command: {other}")),
        }
    }
}

/// Compares two dotted numeric version strings (e.g. `0.0.999` vs `0.1.0`)
/// using numeric segment ordering matching `systemd-sysupdate` / `strverscmp`.
pub fn compare_versions(a: &str, b: &str) -> Result<Ordering, String> {
    let parse = |s: &str| -> Result<Vec<u64>, String> {
        let trimmed = s.strip_prefix('v').unwrap_or(s);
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
    Ok(Ordering::Equal)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn power_mode_cycle_and_parse() {
        assert_eq!(PowerMode::parse("saver"), Some(PowerMode::Saver));
        assert_eq!(PowerMode::parse("Balanced"), Some(PowerMode::Balanced));
        assert_eq!(PowerMode::parse("PERF"), Some(PowerMode::Performance));
        assert_eq!(PowerMode::parse("invalid"), None);

        assert_eq!(PowerMode::Saver.next(), PowerMode::Balanced);
        assert_eq!(PowerMode::Balanced.next(), PowerMode::Performance);
        assert_eq!(PowerMode::Performance.next(), PowerMode::Saver);

        assert_eq!(PowerMode::Saver.epp_hint(), "power");
        assert_eq!(PowerMode::Balanced.epp_hint(), "balance_performance");
        assert_eq!(PowerMode::Performance.epp_hint(), "performance");

        assert_eq!(PowerMode::Saver.label(), "Saver");
        assert_eq!(PowerMode::Balanced.label(), "Balanced");
        assert_eq!(PowerMode::Performance.label(), "Performance");
    }

    #[test]
    fn os_release_parsing_handles_quotes_comments_and_invalid_keys() {
        let sample = r#"
# Beonux metadata
NAME="Beonux"
PRETTY_NAME='Beonux Linux'
IMAGE_ID=beonux-znver4
INVALID-KEY=ignored
=missing_key
MALFORMED_LINE
"#;
        let parsed = parse_os_release(sample);
        assert_eq!(parsed.get("NAME").map(String::as_str), Some("Beonux"));
        assert_eq!(
            parsed.get("PRETTY_NAME").map(String::as_str),
            Some("Beonux Linux")
        );
        assert_eq!(
            parsed.get("IMAGE_ID").map(String::as_str),
            Some("beonux-znver4")
        );
        assert!(!parsed.contains_key("INVALID-KEY"));
        assert_eq!(parsed.len(), 3);
    }

    #[test]
    fn sha256sums_accepts_valid_and_rejects_traversal() {
        let valid_hash = "a".repeat(64);
        let manifest = format!("# comment\n{valid_hash}  beonux-znver4_0.1.0.efi\n{valid_hash} *beonux-znver4_0.1.0.root.raw.zst\n");
        let parsed = parse_sha256sums(&manifest).expect("valid manifest");
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].filename, "beonux-znver4_0.1.0.efi");
        assert_eq!(parsed[1].filename, "beonux-znver4_0.1.0.root.raw.zst");

        assert!(parse_sha256sums("deadbeef  short.efi").is_err());
        assert!(parse_sha256sums(&format!("{valid_hash}  ../escape.efi")).is_err());
        assert!(parse_sha256sums(&format!("{valid_hash}  /etc/passwd")).is_err());
        assert!(parse_sha256sums(&valid_hash).is_err());
        assert!(parse_sha256sums(&format!("{valid_hash}  a.efi extra")).is_err());
    }

    #[test]
    fn cli_command_parsing() {
        assert_eq!(Command::parse(["beonux-ctl"]).unwrap(), Command::Help);
        assert_eq!(
            Command::parse(["beonux-ctl", "status"]).unwrap(),
            Command::Status
        );
        assert_eq!(
            Command::parse(["beonux-ctl", "doctor"]).unwrap(),
            Command::Doctor
        );
        assert_eq!(
            Command::parse(["beonux-ctl", "check-update"]).unwrap(),
            Command::CheckUpdate
        );
        assert_eq!(
            Command::parse(["beonux-ctl", "update"]).unwrap(),
            Command::Update
        );
        assert_eq!(
            Command::parse(["beonux-ctl", "dotfiles"]).unwrap(),
            Command::Dotfiles
        );
        assert_eq!(
            Command::parse(["beonux-ctl", "--version"]).unwrap(),
            Command::Version
        );
        assert_eq!(
            Command::parse(["beonux-ctl", "power-mode"]).unwrap(),
            Command::PowerMode(None)
        );
        assert_eq!(
            Command::parse(["beonux-ctl", "power-mode", "performance"]).unwrap(),
            Command::PowerMode(Some(PowerMode::Performance))
        );
        assert!(Command::parse(["beonux-ctl", "power-mode", "turbo"]).is_err());
        assert!(Command::parse(["beonux-ctl", "bogus"]).is_err());
    }

    #[test]
    fn version_rollover_ordering() {
        assert_eq!(compare_versions("0.0.1", "0.0.2").unwrap(), Ordering::Less);
        assert_eq!(
            compare_versions("0.0.999", "0.1.0").unwrap(),
            Ordering::Less
        );
        assert_eq!(
            compare_versions("0.1.0", "0.0.999").unwrap(),
            Ordering::Greater
        );
        assert_eq!(
            compare_versions("0.999.999", "1.0.0").unwrap(),
            Ordering::Less
        );
        assert_eq!(
            compare_versions("v0.0.1", "0.0.1").unwrap(),
            Ordering::Equal
        );
        assert!(compare_versions("invalid", "0.0.1").is_err());
    }
}
