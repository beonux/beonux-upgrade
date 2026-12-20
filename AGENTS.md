# Beonux Upgrade Agent Instructions

- **Versioning:** Starts at `0.0.1` and increments by `0.0.1`.
- **Branching:** Work on `feat/v<next-version>`; `main` stays empty until PR merge.
- **Verification:** Always run `make test` after changes.
- **Principles:** Fail-safe A/B atomic updates (`systemd-sysupdate` + `beonux-health.service`), zero listening ports, no unapproved dependencies.
