PREFIX ?= /usr/local
DESTDIR ?=

.PHONY: check test build install clean

check:
	@bash -n bin/beonux-update
	@python3 scripts/check-readme.py
	@cargo clippy --all-targets -- -D warnings

test: check
	@cargo test --all-targets

build:
	@cargo build --release

install: build
	@install -Dm0755 target/release/beonux-upgrade "$(DESTDIR)$(PREFIX)/bin/beonux-upgrade"
	@install -Dm0755 bin/beonux-update "$(DESTDIR)$(PREFIX)/bin/beonux-update"
	@install -Dm0644 systemd/system/beonux-health.service "$(DESTDIR)/usr/lib/systemd/system/beonux-health.service"
	@install -Dm0644 systemd/system/beonux-upgrade-check.service "$(DESTDIR)/usr/lib/systemd/system/beonux-upgrade-check.service"
	@install -Dm0644 systemd/system/beonux-upgrade-check.timer "$(DESTDIR)/usr/lib/systemd/system/beonux-upgrade-check.timer"
	@install -Dm0644 -t "$(DESTDIR)/usr/lib/sysupdate.d" systemd/sysupdate.d/*.transfer
	@install -Dm0644 -t "$(DESTDIR)/usr/lib/repart.d" systemd/repart.d/*.conf

clean:
	@cargo clean
