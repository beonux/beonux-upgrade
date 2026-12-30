//! The name of a start file.

/// Whatever the bytes are, there is an answer or a refusal.
pub fn check(data: &[u8]) {
    if let Ok(s) = std::str::from_utf8(data) {
        let _ = beonux_upgrade::slots::parse_uki_slot(s);
    }
}
