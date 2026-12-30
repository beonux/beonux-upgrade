//! The words on the command line, and the name of a language.

/// Whatever the bytes are, there is an answer or a refusal.
pub fn check(data: &[u8]) {
    if let Ok(s) = std::str::from_utf8(data) {
        let mut args = vec!["beonux-upgrade"];
        args.extend(s.split_whitespace().take(12));
        let _ = beonux_upgrade::cli::Command::parse(args);
        let _ = beonux_upgrade::i18n::Locale::parse(s);
    }
}
