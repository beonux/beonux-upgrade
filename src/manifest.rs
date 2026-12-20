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
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

impl Default for Sha256 {
    fn default() -> Self {
        Self::new()
    }
}

impl Sha256 {
    pub fn new() -> Self {
        Self {
            state: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
                0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
            ],
            buf: [0u8; 64],
            buf_len: 0,
            total_bits: 0,
        }
    }

    pub fn update(&mut self, mut data: &[u8]) {
        self.total_bits = self.total_bits.wrapping_add((data.len() as u64) * 8);
        if self.buf_len > 0 {
            let take = (64 - self.buf_len).min(data.len());
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            data = &data[take..];
            if self.buf_len == 64 {
                let block = self.buf;
                self.compress(&block);
                self.buf_len = 0;
            }
        }
        while data.len() >= 64 {
            let mut block = [0u8; 64];
            block.copy_from_slice(&data[..64]);
            self.compress(&block);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.buf_len = data.len();
        }
    }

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

    fn compress(&mut self, block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for (i, word) in w.iter_mut().take(16).enumerate() {
            let j = i * 4;
            *word = u32::from_be_bytes([block[j], block[j + 1], block[j + 2], block[j + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = self.state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        self.state[0] = self.state[0].wrapping_add(a);
        self.state[1] = self.state[1].wrapping_add(b);
        self.state[2] = self.state[2].wrapping_add(c);
        self.state[3] = self.state[3].wrapping_add(d);
        self.state[4] = self.state[4].wrapping_add(e);
        self.state[5] = self.state[5].wrapping_add(f);
        self.state[6] = self.state[6].wrapping_add(g);
        self.state[7] = self.state[7].wrapping_add(h);
    }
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

/// Complete set of verified artefacts required for an atomic Beonux A/B upgrade.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseBundle {
    pub image_id: String,
    pub version: String,
    pub uki: ChecksumEntry,
    pub root: ChecksumEntry,
    pub verity: ChecksumEntry,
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
    let mut candidates: Vec<String> = Vec::new();
    for e in entries {
        if let Some(rest) = e.filename.strip_prefix(&prefix) {
            if let Some(ver) = rest.strip_suffix(".efi") {
                if !candidates.contains(&ver.to_string()) {
                    candidates.push(ver.to_string());
                }
            }
        }
    }
    candidates.sort_by(|a, b| compare_versions(a, b).unwrap_or(Ordering::Equal));

    for ver in candidates.into_iter().rev() {
        let uki_name = format!("{image_id}_{ver}.efi");
        let root_name_a = format!("{image_id}_{ver}.usr.raw.zst");
        let root_name_b = format!("{image_id}_{ver}.root.raw.zst");
        let verity_name_a = format!("{image_id}_{ver}.usr-verity.raw.zst");
        let verity_name_b = format!("{image_id}_{ver}.root-verity.raw.zst");
        let sig_name_a = format!("{image_id}_{ver}.usr-verity-sig.raw.zst");
        let sig_name_b = format!("{image_id}_{ver}.root-verity-sig.raw.zst");

        let uki = entries.iter().find(|e| e.filename == uki_name).cloned();
        let root = entries
            .iter()
            .find(|e| e.filename == root_name_a || e.filename == root_name_b)
            .cloned();
        let verity = entries
            .iter()
            .find(|e| e.filename == verity_name_a || e.filename == verity_name_b)
            .cloned();
        let verity_sig = entries
            .iter()
            .find(|e| e.filename == sig_name_a || e.filename == sig_name_b)
            .cloned();

        if let (Some(uki), Some(root), Some(verity)) = (uki, root, verity) {
            return Ok(ReleaseBundle {
                image_id: image_id.to_string(),
                version: ver,
                uki,
                root,
                verity,
                verity_sig,
            });
        }
    }

    Err(format!(
        "no complete A/B release bundle found for image_id '{image_id}'"
    ))
}

/// Verify a local file matches the expected SHA-256 checksum entry.
pub fn verify_file_checksum(path: &Path, expected_sha256: &str) -> Result<(), String> {
    let actual = sha256_file(path)
        .map_err(|e| format!("failed to read '{}': {e}", path.display()))?;
    if actual != expected_sha256.to_ascii_lowercase() {
        return Err(format!(
            "checksum mismatch for '{}': expected {}, got {actual}",
            path.display(),
            expected_sha256.to_ascii_lowercase()
        ));
    }
    Ok(())
}
