//! Two versions, a line each. Their order must hold both ways, and agree with the proven one of beonux-decisions.

/// Whatever the bytes are, there is an answer or a refusal.
pub fn check(data: &[u8]) {
    if let Ok(s) = std::str::from_utf8(data) {
        let (a, b) = s.split_once('\n').unwrap_or((s, s));
        if let Ok(ord) = beonux_upgrade::version::compare_versions(a, b) {
            assert_eq!(
                ord,
                beonux_upgrade::version::compare_versions(b, a)
                    .unwrap()
                    .reverse()
            );
            let rank = beonux_upgrade::version::version_rank_of;
            if let (Some(ra), Some(rb)) = (rank(a), rank(b)) {
                assert_eq!(ord, ra.cmp(&rb));
            }
        }
    }
}
