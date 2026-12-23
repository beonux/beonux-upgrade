#![no_main]
use libfuzzer_sys::fuzz_target;
fuzz_target!(|data: &[u8]| {
    if let Ok(s) = std::str::from_utf8(data) {
        let (a, b) = s.split_once('\n').unwrap_or((s, s));
        if let Ok(ord) = beonux_upgrade::version::compare_versions(a, b) {
            assert_eq!(ord, beonux_upgrade::version::compare_versions(b, a).unwrap().reverse());
        }
    }
});
