PREFIX ?= /usr/local
DESTDIR ?=

.PHONY: complexity check docs test coverage bench build install clean

# How hard each function is to read. Needs rust-code-analysis-cli 0.0.25.
complexity:
	@python3 -I scripts/complexity_check.py

check:
	@python3 scripts/check-diagrams.py
	@bash -n bin/beonux-update
	@python3 scripts/check-readme.py
	@python3 scripts/check-name.py
	@python3 scripts/check_names.py
	@python3 -I scripts/check_links.py
	@python3 -I scripts/check_versions.py
	@python3 scripts/check_unsafe.py
	@cargo clippy --all-targets -- -D warnings

docs:
	@RUSTDOCFLAGS="-D warnings" cargo doc --no-deps

test: check docs
	@cargo test
	@python3 -m unittest discover -s tests -v

coverage:
	@bash scripts/coverage.sh
	@python3 scripts/coverage.py

bench:
	@bash scripts/bench.sh

build:
	@cargo build --release

install: build
	@install -Dm0755 target/release/beonux-upgrade "$(DESTDIR)$(PREFIX)/bin/beonux-upgrade"
	@install -Dm0755 bin/beonux-update "$(DESTDIR)$(PREFIX)/bin/beonux-update"
	@install -Dm0644 systemd/system/beonux-health.service "$(DESTDIR)/usr/lib/systemd/system/beonux-health.service"
	@install -Dm0644 systemd/system/beonux-failed-version.service "$(DESTDIR)/usr/lib/systemd/system/beonux-failed-version.service"
	@install -Dm0644 systemd/system/beonux-upgrade-check.service "$(DESTDIR)/usr/lib/systemd/system/beonux-upgrade-check.service"
	@install -Dm0644 systemd/system/beonux-upgrade-check.timer "$(DESTDIR)/usr/lib/systemd/system/beonux-upgrade-check.timer"
	@install -Dm0644 -t "$(DESTDIR)/usr/lib/sysupdate.d" systemd/sysupdate.d/*.transfer
	@install -Dm0644 -t "$(DESTDIR)/usr/lib/repart.d" systemd/repart.d/*.conf

clean:
	@cargo clean

.PHONY: telemetry
telemetry:
	@python3 scripts/observability.py

.PHONY: sbom
sbom:
	@python3 scripts/sbom.py --verify
