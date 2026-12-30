//! The file in which a system says what it is.

/// Whatever the bytes are, there is an answer or a refusal.
pub fn check(data: &[u8]) {
    if let Ok(s) = std::str::from_utf8(data) {
        let _ = beonux_upgrade::version::parse_os_release(s);
    }
}
