//! `manifest.rs` module for `beonux-upgrade`.

#![forbid(unsafe_code)]

use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

/// Pure-Rust FIPS 180-4 SHA-256 implementation (zero external crates).
pub struct Sha256 {
    state: [u32; 8],
    buf: [u8; 64],
    buf_len: usize,
    total_bits: u64,
}

const K: [u32; 64] = [
    0x428A2F98, 0x71374491, 0xB5C0FBCF, 0xE9B5DBA5, 0x3956C25B, 0x59F111F1, 0x923F82A4, 0xAB1C5ED5,
    0xD807AA98, 0x12835B01, 0x243185BE, 0x550C7DC3, 0x72BE5D74, 0x80DEB1FE, 0x9BDC06A7, 0xC19BF174,
    0xE49B69C1, 0xEFBE4786, 0x0FC19DC6, 0x240CA1CC, 0x2DE92C6F, 0x4A7484AA, 0x5CB0A9DC, 0x76F988DA,
    0x983E5152, 0xA831C66D, 0xB00327C8, 0xBF597FC7, 0xC6E00BF3, 0xD5A79147, 0x06CA6351, 0x14292967,
    0x27B70A85, 0x2E1B2138, 0x4D2C6DFC, 0x53380D13, 0x650A7354, 0x766A0ABB, 0x81C2C92E, 0x92722C85,
    0xA2BFE8A1, 0xA81A664B, 0xC24B8B70, 0xC76C51A3, 0xD192E819, 0xD6990624, 0xF40E3585, 0x106AA070,
    0x19A4C116, 0x1E376C08, 0x2748774C, 0x34B0BCB5, 0x391C0CB3, 0x4ED8AA4A, 0x5B9CCA4F, 0x682E6FF3,
    0x748F82EE, 0x78A5636F, 0x84C87814, 0x8CC70208, 0x90BEFFFA, 0xA4506CEB, 0xBEF9A3F7, 0xC67178F2,
];

impl Default for Sha256 {
    fn default() -> Self {
        Self::new()
    }
}

impl Sha256 {
    /// Public API item in `beonux-upgrade`.
    pub fn new() -> Self {
        Self {
            state: [
                0x6A09E667, 0xBB67AE85, 0x3C6EF372, 0xA54FF53A, 0x510E527F, 0x9B05688C, 0x1F83D9AB,
                0x5BE0CD19,
            ],
            buf: [0u8; 64],
            buf_len: 0,
            total_bits: 0,
        }
    }

    /// Read more bytes. Any split of the same bytes gives the same digest.
    pub fn update(&mut self, data: &[u8]) {
        self.total_bits = self.total_bits.wrapping_add((data.len() as u64) * 8);
        let mut blocks = self.fill(data).chunks_exact(64);
        for block in &mut blocks {
            self.compress(block);
        }
        self.keep(blocks.remainder());
    }

    /// Complete the block that an earlier call began, and return the bytes behind it.
    fn fill<'a>(&mut self, data: &'a [u8]) -> &'a [u8] {
        if self.buf_len == 0 {
            return data;
        }
        let (head, rest) = data.split_at(data.len().min(64 - self.buf_len));
        self.keep(head);
        if self.buf_len == 64 {
            let block = self.buf;
            self.compress(&block);
            self.buf_len = 0;
        }
        rest
    }

    /// Put bytes that make no whole block aside. There is always room for them.
    fn keep(&mut self, bytes: &[u8]) {
        let end = self.buf_len + bytes.len();
        self.buf[self.buf_len..end].copy_from_slice(bytes);
        self.buf_len = end;
    }

    /// Public API item in `beonux-upgrade`.
    pub fn finalize_hex(mut self) -> String {
        let bits = self.total_bits;
        self.buf[self.buf_len] = 0x80;
        self.buf_len += 1;
        if self.buf_len > 56 {
            for b in &mut self.buf[self.buf_len..64] {
                *b = 0;
            }
            let block = self.buf;
            self.compress(&block);
            self.buf_len = 0;
        }
        for b in &mut self.buf[self.buf_len..56] {
            *b = 0;
        }
        self.buf[56..64].copy_from_slice(&bits.to_be_bytes());
        let block = self.buf;
        self.compress(&block);

        let mut hex = String::with_capacity(64);
        for word in self.state {
            hex.push_str(&format!("{word:08x}"));
        }
        hex
    }

    fn compress(&mut self, block: &[u8]) {
        let mixed = K
            .iter()
            .zip(schedule(block))
            .fold(self.state, |state, (k, word)| {
                round(state, k.wrapping_add(word))
            });
        for (word, more) in self.state.iter_mut().zip(mixed) {
            *word = word.wrapping_add(more);
        }
    }
}

/// The 64 words that a block of 64 bytes becomes (FIPS 180-4, section 6.2.2, step 1).
fn schedule(block: &[u8]) -> [u32; 64] {
    let mut w = [0u32; 64];
    for (word, bytes) in w.iter_mut().zip(block.chunks_exact(4)) {
        *word = bytes
            .iter()
            .fold(0, |all, byte| all << 8 | u32::from(*byte));
    }
    for i in 16..64 {
        w[i] = w[i - 16]
            .wrapping_add(small_sigma(w[i - 15], [7, 18, 3]))
            .wrapping_add(w[i - 7])
            .wrapping_add(small_sigma(w[i - 2], [17, 19, 10]));
    }
    w
}

/// Two turns and a shift of a word, mixed (section 4.1.2).
fn small_sigma(word: u32, [first, second, shift]: [u32; 3]) -> u32 {
    word.rotate_right(first) ^ word.rotate_right(second) ^ (word >> shift)
}

/// Three turns of a word, mixed (section 4.1.2).
fn big_sigma(word: u32, turns: [u32; 3]) -> u32 {
    turns
        .iter()
        .fold(0, |mixed, turn| mixed ^ word.rotate_right(*turn))
}

/// One of the 64 rounds, with its constant and its word added up (section 6.2.2, step 3).
fn round([a, b, c, d, e, f, g, h]: [u32; 8], word: u32) -> [u32; 8] {
    let choice = (e & f) ^ (!e & g);
    let majority = (a & b) ^ (a & c) ^ (b & c);
    let first = h
        .wrapping_add(big_sigma(e, [6, 11, 25]))
        .wrapping_add(choice)
        .wrapping_add(word);
    let second = big_sigma(a, [2, 13, 22]).wrapping_add(majority);
    let next = first.wrapping_add(second);
    [next, a, b, c, d.wrapping_add(first), e, f, g]
}

/// Compute lowercase hex SHA-256 of a byte slice.
pub fn sha256_bytes(data: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(data);
    h.finalize_hex()
}

/// Compute lowercase hex SHA-256 of a file on disk using streaming reads.
pub fn sha256_file(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut h = Sha256::new();
    let mut chunk = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut chunk)?;
        if n == 0 {
            break;
        }
        h.update(&chunk[..n]);
    }
    Ok(h.finalize_hex())
}

/// A validated entry from a `systemd-sysupdate` `SHA256SUMS` manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChecksumEntry {
    /// Public API item in `beonux-upgrade`.
    pub sha256: String,
    /// Public API item in `beonux-upgrade`.
    pub filename: String,
}

/// Parse and strictly validate a `SHA256SUMS` OTA manifest.
/// Rejects invalid hex digests, path traversal (`..`), slashes, or control characters.
pub fn parse_sha256sums(input: &str) -> Result<Vec<ChecksumEntry>, String> {
    let lines = input.lines().map(str::trim).zip(1..);
    lines
        .filter(|(line, _)| !line.is_empty() && !line.starts_with('#'))
        .map(|(line, number)| checksum_line(line).map_err(|why| format!("line {number}: {why}")))
        .collect()
}

/// One line: a checksum and a name.
fn checksum_line(line: &str) -> Result<ChecksumEntry, &'static str> {
    let mut parts = line.split_whitespace();
    let digest = parts.next().unwrap_or_default();
    let name = parts.next().ok_or("missing filename")?;
    if parts.next().is_some() {
        return Err("unexpected extra tokens");
    }
    if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("invalid sha256 digest");
    }
    let filename = name.strip_prefix('*').unwrap_or(name);
    if !is_safe(filename) {
        return Err("unsafe filename");
    }
    Ok(ChecksumEntry {
        sha256: digest.to_ascii_lowercase(),
        filename: filename.to_string(),
    })
}

/// Whether a name stays in its folder and in its line.
fn is_safe(name: &str) -> bool {
    let leaves = name.contains(['/', '\\']) || name.contains("..");
    !name.is_empty() && !leaves && !name.bytes().any(|b| b.is_ascii_control())
}

/// Complete set of verified artefacts required for an atomic Beonux A/B upgrade.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseBundle {
    /// Public API item in `beonux-upgrade`.
    pub image_id: String,
    /// Public API item in `beonux-upgrade`.
    pub version: String,
    /// Public API item in `beonux-upgrade`.
    pub uki: ChecksumEntry,
    /// Public API item in `beonux-upgrade`.
    pub root: ChecksumEntry,
    /// Public API item in `beonux-upgrade`.
    pub verity: ChecksumEntry,
    /// Public API item in `beonux-upgrade`.
    pub verity_sig: Option<ChecksumEntry>,
}

/// Find the highest complete A/B release bundle for `image_id` in a `SHA256SUMS` manifest.
pub fn resolve_latest_bundle(
    entries: &[ChecksumEntry],
    image_id: &str,
) -> Result<ReleaseBundle, String> {
    use crate::version::compare_versions;
    use std::cmp::Ordering;

    let prefix = format!("{image_id}_");
    let version = |entry: &ChecksumEntry| {
        let version = entry.filename.strip_prefix(&prefix)?.strip_suffix(".efi")?;
        Some(version.to_string())
    };
    let mut versions: Vec<String> = Vec::new();
    // A version that is listed twice keeps its first place, also beside another way to write it.
    for version in entries.iter().filter_map(version) {
        if !versions.contains(&version) {
            versions.push(version);
        }
    }
    versions.sort_by(|a, b| compare_versions(a, b).unwrap_or(Ordering::Equal));
    let mut newest_first = versions.iter().rev();
    newest_first
        .find_map(|version| whole_bundle(entries, image_id, version))
        .ok_or_else(|| format!("no complete A/B release bundle found for image_id '{image_id}'"))
}

/// The files of one version, if none is missing. The system is called `usr`, or `root` in old lists.
fn whole_bundle(entries: &[ChecksumEntry], image_id: &str, version: &str) -> Option<ReleaseBundle> {
    let file = |ends: [&str; 2]| {
        let names = ends.map(|end| format!("{image_id}_{version}.{end}"));
        let found = entries.iter().find(|entry| names.contains(&entry.filename));
        found.cloned()
    };
    let needed = file(["efi", "efi"])
        .zip(file(["usr.raw.zst", "root.raw.zst"]))
        .zip(file(["usr-verity.raw.zst", "root-verity.raw.zst"]));
    needed.map(|((uki, root), verity)| ReleaseBundle {
        image_id: image_id.to_string(),
        version: version.to_string(),
        uki,
        root,
        verity,
        verity_sig: file(["usr-verity-sig.raw.zst", "root-verity-sig.raw.zst"]),
    })
}

/// Verify a local file matches the expected SHA-256 checksum entry.
pub fn verify_file_checksum(path: &Path, expected_sha256: &str) -> Result<(), String> {
    let actual =
        sha256_file(path).map_err(|e| format!("failed to read '{}': {e}", path.display()))?;
    if actual != expected_sha256.to_ascii_lowercase() {
        return Err(format!(
            "checksum mismatch for '{}': expected {}, got {actual}",
            path.display(),
            expected_sha256.to_ascii_lowercase()
        ));
    }
    Ok(())
}
