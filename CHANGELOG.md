# Changelog

All notable changes to this project will be documented in this file.

## [0.0.1] - 2026-12-20

- Initial `v0.0.1` release.
- Fix rollback: it no longer moves to a newer version when run a second time.
- Take the choice of rollback copy from `beonux-decisions`, where Anneal checks it against its proof.
- Add `beonux-upgrade health`: a new system is kept only after its login screen has run for ten seconds without a restart and no service has failed. `beonux-health.service` runs it.
- Follow standards v0.0.27. Diagrams say what they show, in light and dark, and a check keeps them so.
- Measure every Python script, also the ones that a test starts, and cover each of their lines with a test. The old check counted three scripts.
