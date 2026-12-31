//! The signed list of files. A name in it must stay in its folder.

/// Whatever the bytes are, there is an answer or a refusal.
pub fn check(data: &[u8]) {
    if let Ok(s) = std::str::from_utf8(data) {
        if let Ok(entries) = beonux_upgrade::manifest::parse_sha256sums(s) {
            for e in entries {
                assert_eq!(e.sha256.len(), 64);
                assert!(!e.filename.contains(".."));
                assert!(!e.filename.contains(['/', '\\']));
                assert!(!e.filename.bytes().any(|b| b.is_ascii_control()));
            }
        }
    }
}
