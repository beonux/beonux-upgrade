#!/bin/bash -eu
cd "$SRC/beonux-upgrade"
cargo fuzz build --fuzz-dir fuzz --release -a
for fuzzer in $(cargo fuzz list --fuzz-dir fuzz); do
    cp "fuzz/target/x86_64-unknown-linux-gnu/release/$fuzzer" "$OUT/"
    if [ -d "fuzz/corpus/$fuzzer" ]; then
        zip -j "$OUT/${fuzzer}_seed_corpus.zip" "fuzz/corpus/$fuzzer/"* >/dev/null
    fi
done
