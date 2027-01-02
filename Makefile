PREFIX ?= /usr/local
DESTDIR ?=
BASE = $(DESTDIR)$(PREFIX)
# systemd looks for its files only here, whatever the prefix is.
UNITS = $(DESTDIR)/usr/lib/systemd/system
OWN_UNITS = beonux-health.service beonux-failed-version.service beonux-upgrade-check.service beonux-upgrade-check.timer

.PHONY: complexity check docs test coverage bench build install clean

# How hard each function is to read. Needs rust-code-analysis-cli 0.0.25.
complexity:
	@python3 -I scripts/complexity_check.py

check:
	@python3 scripts/check-diagrams.py
	@bash -n bin/beonux-update scripts/release.sh scripts/try_package.sh
	@bash -n pkg/arch/PKGBUILD
	@# GitHub always has shellcheck, and fails without it. Here it runs where it is installed.
	@if command -v shellcheck >/dev/null; then shellcheck bin/beonux-update scripts/*.sh; fi
	@python3 -I scripts/check_inventory.py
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
	@$(MAKE) --no-print-directory verify-install

coverage:
	@bash scripts/coverage.sh
	@python3 scripts/coverage.py

bench:
	@cargo bench --locked

build:
	@cargo build --release --locked

# What a recipe for a package can test: nothing but Cargo, and no network.
test-package:
	@cargo test --release --locked

install: build
	@install -Dm755 target/release/beonux-upgrade "$(BASE)/bin/beonux-upgrade"
	@install -Dm755 bin/beonux-update "$(BASE)/bin/beonux-update"
	@install -Dm644 -t "$(BASE)/share/man/man8" man/beonux-upgrade.8 man/beonux-update.8
	@install -Dm644 -t "$(BASE)/share/licenses/beonux-upgrade" LICENSE LICENSES/GPL-3.0-or-later.txt LICENSES/MIT.txt LICENSES/Apache-2.0.txt
	@install -Dm644 completions/beonux-upgrade.bash "$(BASE)/share/bash-completion/completions/beonux-upgrade"
	@install -Dm644 completions/beonux-upgrade.fish "$(BASE)/share/fish/vendor_completions.d/beonux-upgrade.fish"
	@install -Dm644 completions/_beonux-upgrade "$(BASE)/share/zsh/site-functions/_beonux-upgrade"
	@install -Dm644 completions/beonux-update.bash "$(BASE)/share/bash-completion/completions/beonux-update"
	@install -Dm644 completions/beonux-update.fish "$(BASE)/share/fish/vendor_completions.d/beonux-update.fish"
	@install -Dm644 completions/_beonux-update "$(BASE)/share/zsh/site-functions/_beonux-update"
	@install -Dm644 -t "$(UNITS)" $(addprefix systemd/system/,$(OWN_UNITS))
	@sed -i 's|/usr/bin/beonux-upgrade|$(PREFIX)/bin/beonux-upgrade|g' $(foreach unit,$(OWN_UNITS),"$(UNITS)/$(unit)")
	@install -Dm644 -t "$(DESTDIR)/usr/lib/sysupdate.d" systemd/sysupdate.d/*.transfer
	@install -Dm644 -t "$(DESTDIR)/usr/lib/repart.d" systemd/repart.d/*.conf

# Takes away what `make install` has put there, and no file of anybody else.
uninstall:
	@rm -f "$(BASE)/share/bash-completion/completions/beonux-upgrade" \
		"$(BASE)/share/fish/vendor_completions.d/beonux-upgrade.fish" \
		"$(BASE)/share/zsh/site-functions/_beonux-upgrade" \
		"$(BASE)/share/bash-completion/completions/beonux-update" \
		"$(BASE)/share/fish/vendor_completions.d/beonux-update.fish" \
		"$(BASE)/share/zsh/site-functions/_beonux-update" \
		"$(BASE)/bin/beonux-upgrade" "$(BASE)/bin/beonux-update" \
		"$(BASE)/share/man/man8/beonux-upgrade.8" "$(BASE)/share/man/man8/beonux-update.8" \
		"$(BASE)/share/licenses/beonux-upgrade/LICENSE" "$(BASE)/share/licenses/beonux-upgrade/GPL-3.0-or-later.txt" "$(BASE)/share/licenses/beonux-upgrade/MIT.txt" "$(BASE)/share/licenses/beonux-upgrade/Apache-2.0.txt" \
		$(foreach unit,$(OWN_UNITS),"$(UNITS)/$(unit)") \
		$(foreach file,$(notdir $(wildcard systemd/sysupdate.d/*.transfer)),"$(DESTDIR)/usr/lib/sysupdate.d/$(file)") \
		$(foreach file,$(notdir $(wildcard systemd/repart.d/*.conf)),"$(DESTDIR)/usr/lib/repart.d/$(file)")
	@[ ! -d "$(BASE)/share/licenses/beonux-upgrade" ] || rmdir --ignore-fail-on-non-empty "$(BASE)/share/licenses/beonux-upgrade"

verify-install:
	@$(MAKE) --no-print-directory verify-prefix PREFIX=/usr/local
	@$(MAKE) --no-print-directory verify-prefix PREFIX=/usr

verify-prefix:
	@stage="$$(mktemp -d)" && trap 'rm -rf "$$stage"' EXIT && \
		$(MAKE) --no-print-directory install DESTDIR="$$stage" && \
		python3 -I scripts/check_install.py "$$stage" "$(PREFIX)" && \
		cmp LICENSES/GPL-3.0-or-later.txt "$$stage$(PREFIX)/share/licenses/beonux-upgrade/GPL-3.0-or-later.txt" && \
		python3 -I scripts/check_manual.py man/beonux-upgrade.8 "$$stage$(PREFIX)/bin/beonux-upgrade" && \
		python3 -I scripts/check_manual.py man/beonux-update.8 "$$stage$(PREFIX)/bin/beonux-update" && \
		python3 -I scripts/check_completions.py "$$stage$(PREFIX)/bin/beonux-upgrade" && \
		python3 -I scripts/check_completions.py "$$stage$(PREFIX)/bin/beonux-update" && \
		python3 -I scripts/check_snippets.py "beonux-upgrade=$$stage$(PREFIX)/bin/beonux-upgrade --help" "beonux-update=$$stage$(PREFIX)/bin/beonux-update --help" && \
		$(MAKE) --no-print-directory uninstall DESTDIR="$$stage" && \
		{ test -z "$$(find "$$stage" -type f)" || { echo "uninstall leaves files behind" >&2; exit 1; }; }

.PHONY: test-package uninstall verify-install verify-prefix

clean:
	@cargo clean

# Whatever comes, given to what reads names, lists and words. Needs cargo-fuzz and nightly Rust.
.PHONY: fuzz
fuzz:
	@for target in $(patsubst fuzz/fuzz_targets/%.rs,%,$(wildcard fuzz/fuzz_targets/*.rs)); do \
		cargo +nightly fuzz run $$target -- -max_total_time=20 -max_len=4000 || exit 1; \
	done

.PHONY: sbom
sbom:
	@python3 -I scripts/sbom.py

# Every file names its licence.
.PHONY: licences
licences:
	@reuse lint --quiet
