//! The checksum of any content.

/// Whatever the bytes are, there is an answer or a refusal.
pub fn check(data: &[u8]) {
    let hex = beonux_upgrade::manifest::sha256_bytes(data);
    assert_eq!(hex.len(), 64);
    assert!(hex.bytes().all(|b| b.is_ascii_hexdigit()));
}
