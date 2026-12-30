//! Zero-dependency performance benchmark harness covering 100% of `beonux-upgrade` features.

#![forbid(unsafe_code)]
#![deny(clippy::all)]

use beonux_upgrade::cli::Command;
use beonux_upgrade::health::count_non_loopback_sockets;
use beonux_upgrade::i18n::{format_message, translate, Locale, MessageKey};
use beonux_upgrade::manifest::{parse_sha256sums, resolve_latest_bundle, sha256_bytes};
use beonux_upgrade::recovery::render_recovery_loader_entry;
use beonux_upgrade::slots::{parse_uki_slot, select_rollback_slot};
use beonux_upgrade::version::{compare_versions, json_escape, parse_os_release};
use std::hint::black_box;
use std::time::Instant;

fn bench<F: FnMut()>(name: &str, iterations: u64, mut f: F) {
    for _ in 0..(iterations / 10).max(1) {
        f();
    }
    let start = Instant::now();
    for _ in 0..iterations {
        f();
    }
    let elapsed = start.elapsed();
    let ns = elapsed.as_nanos() as f64 / iterations as f64;
    let ops = if elapsed.as_secs_f64() > 0.0 {
        iterations as f64 / elapsed.as_secs_f64()
    } else {
        0.0
    };
    println!("  {name:<36} {ns:>10.1} ns/op  ({ops:>12.0} ops/s)");
}

fn main() {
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
    let slots: Vec<_> = [
        "beonux-znver4_0.0.1.efi",
        "beonux-znver4_0.0.2+3-0.efi",
    ]
    .iter()
    .filter_map(|f| parse_uki_slot(f))
    .collect();

    bench("sha256_bytes (64 B)", 50_000, || {
        black_box(sha256_bytes(black_box(
            b"beonux immutable workstation release",
        )));
    });
    bench("sha256_bytes (4 KiB)", 5_000, || {
        black_box(sha256_bytes(black_box(&payload_4k)));
    });
    bench("parse_sha256sums", 25_000, || {
        let _ = black_box(parse_sha256sums(black_box(&manifest)));
    });
    bench("resolve_latest_bundle", 10_000, || {
        let entries = parse_sha256sums(&manifest).unwrap();
        let _ = black_box(resolve_latest_bundle(&entries, "beonux-znver4"));
    });
    bench("compare_versions (rollover)", 100_000, || {
        let _ = black_box(compare_versions(black_box("0.0.999"), black_box("0.1.0")));
    });
    bench("parse_os_release", 50_000, || {
        black_box(parse_os_release(black_box(os_rel)));
    });
    bench("parse_uki_slot", 50_000, || {
        black_box(parse_uki_slot(black_box("beonux-znver4_0.0.2+3-0.efi")));
    });
    bench("select_rollback_slot", 50_000, || {
        black_box(select_rollback_slot(black_box(&slots), "beonux-znver4", "0.0.2"));
    });
    bench("count_non_loopback_sockets", 50_000, || {
        black_box(count_non_loopback_sockets(black_box(ss_out)));
    });
    bench("render_recovery_loader_entry", 50_000, || {
        black_box(render_recovery_loader_entry(black_box("0.0.1")));
    });
    bench("cli Command::parse", 50_000, || {
        let _ = black_box(Command::parse(black_box([
            "beonux-upgrade",
            "status",
            "--json",
        ])));
    });
    bench("json_escape", 100_000, || {
        black_box(json_escape(black_box("beonux \"A/B\"\nverity")));
    });
    bench("i18n all 6 locales x 10 keys", 20_000, || {
        for loc in Locale::ALL {
            for key in MessageKey::ALL {
                black_box(translate(loc, key));
            }
        }
    });
    bench("i18n format_message", 50_000, || {
        black_box(format_message(
            Locale::JaJp,
            MessageKey::UpdateAvailable,
            &["0.0.1", "0.0.2"],
        ));
    });
}
