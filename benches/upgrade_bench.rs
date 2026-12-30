//! Zero-dependency performance benchmark harness covering 100% of `beonux-upgrade` features.

#![forbid(unsafe_code)]
#![deny(clippy::all)]
#![warn(missing_docs)]

use beonux_upgrade::cli::Command;
use beonux_upgrade::health::count_non_loopback_sockets;
use beonux_upgrade::i18n::{format_message, translate, Locale, MessageKey};
use beonux_upgrade::manifest::{parse_sha256sums, resolve_latest_bundle, sha256_bytes};
use beonux_upgrade::recovery::render_recovery_loader_entry;
use beonux_upgrade::slots::{parse_uki_slot, select_rollback_slot};
use beonux_upgrade::version::{compare_versions, json_escape, parse_os_release};
use std::hint::black_box;
use std::process::ExitCode;
use std::time::Instant;

/// Time one feature. False when even the fastest of five rounds takes longer than `limit`
/// nanoseconds: ten times what a laptop of 2020 needs, so only a real fault is that slow.
fn bench<F: FnMut()>(name: &str, limit: f64, iterations: u32, mut f: F) -> bool {
    let round = iterations.div_ceil(5);
    let fastest = (0..5)
        .map(|_| {
            let start = Instant::now();
            for _ in 0..round {
                f();
            }
            start.elapsed().as_secs_f64() * 1e9 / f64::from(round)
        })
        .fold(f64::INFINITY, f64::min);
    let good = fastest <= limit;
    let word = if good { "" } else { "  TOO SLOW" };
    println!("  {name:<36} {fastest:>10.1} of {limit:>8.0} ns{word}");
    good
}

fn main() -> ExitCode {
    let mut good = true;
    println!("=== beonux-upgrade Native Rust Benchmarks (100% Feature Coverage) ===");
    let payload_4k = vec![0xA5u8; 4096];
    let digest = "a".repeat(64);
    let manifest = format!(
        "{digest}  beonux-znver4_0.0.2.efi\n\
         {digest}  beonux-znver4_0.0.2.usr.raw.zst\n\
         {digest}  beonux-znver4_0.0.2.usr-verity.raw.zst\n\
         {digest}  beonux-znver4_0.0.2.usr-verity-sig.raw.zst\n"
    );
    let os_rel = "NAME=\"beonux\"\nIMAGE_ID=beonux-znver4\nIMAGE_VERSION=0.0.1\n";
    let ss_out = "tcp LISTEN 0 128 127.0.0.1:53 0.0.0.0:*\ntcp LISTEN 0 128 [::1]:631 [::]:*\n";
    let slots: Vec<_> = ["beonux-znver4_0.0.1.efi", "beonux-znver4_0.0.2+3-0.efi"]
        .iter()
        .filter_map(|f| parse_uki_slot(f))
        .collect();

    good &= bench("sha256_bytes (64 B)", 10_000.0, 50_000, || {
        black_box(sha256_bytes(black_box(
            b"beonux immutable workstation release",
        )));
    });
    good &= bench("sha256_bytes (4 KiB)", 200_000.0, 5_000, || {
        black_box(sha256_bytes(black_box(&payload_4k)));
    });
    good &= bench("parse_sha256sums", 12_000.0, 25_000, || {
        let _ = black_box(parse_sha256sums(black_box(&manifest)));
    });
    good &= bench("resolve_latest_bundle", 20_000.0, 10_000, || {
        let entries = parse_sha256sums(&manifest).unwrap();
        let _ = black_box(resolve_latest_bundle(&entries, "beonux-znver4"));
    });
    good &= bench("compare_versions (rollover)", 1300.0, 100_000, || {
        let _ = black_box(compare_versions(black_box("0.0.999"), black_box("0.1.0")));
    });
    good &= bench("parse_os_release", 2600.0, 50_000, || {
        black_box(parse_os_release(black_box(os_rel)));
    });
    good &= bench("parse_uki_slot", 1800.0, 50_000, || {
        black_box(parse_uki_slot(black_box("beonux-znver4_0.0.2+3-0.efi")));
    });
    good &= bench("select_rollback_slot", 1900.0, 50_000, || {
        black_box(select_rollback_slot(
            black_box(&slots),
            "beonux-znver4",
            "0.0.2",
        ));
    });
    good &= bench("count_non_loopback_sockets", 1800.0, 50_000, || {
        black_box(count_non_loopback_sockets(black_box(ss_out)));
    });
    good &= bench("render_recovery_loader_entry", 500.0, 50_000, || {
        black_box(render_recovery_loader_entry(black_box("0.0.1")));
    });
    good &= bench("cli Command::parse", 700.0, 50_000, || {
        let _ = black_box(Command::parse(black_box([
            "beonux-upgrade",
            "status",
            "--json",
        ])));
    });
    good &= bench("json_escape", 800.0, 100_000, || {
        black_box(json_escape(black_box("beonux \"A/B\"\nverity")));
    });
    good &= bench("i18n all 6 locales x 10 keys", 500.0, 20_000, || {
        for loc in Locale::ALL {
            for key in MessageKey::ALL {
                black_box(translate(loc, key));
            }
        }
    });
    good &= bench("i18n format_message", 2600.0, 50_000, || {
        black_box(format_message(
            Locale::JaJp,
            MessageKey::UpdateAvailable,
            &["0.0.1", "0.0.2"],
        ));
    });
    if good {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
