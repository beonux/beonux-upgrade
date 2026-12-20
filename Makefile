.PHONY: check test build

check:
	@python3 scripts/check-readme.py
	@bash -n bin/beonux-update
	@cargo clippy --all-targets -- -D warnings

test: check
	@cargo test --all-targets

build:
	@cargo build --release
