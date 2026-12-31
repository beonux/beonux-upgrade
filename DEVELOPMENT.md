# Development (beonux-upgrade)

Run `make test` locally to reproduce the CI gate.

See `AGENTS.md` for repository rules and versioning (`0.0.1` increments).

`make complexity` fails when a function is harder to read than the limits allow. It needs `cargo install --locked rust-code-analysis-cli --version =0.0.25`.
