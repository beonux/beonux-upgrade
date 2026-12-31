# Development (beonux-upgrade)

| Command | What it does | Needs |
| :--- | :--- | :--- |
| `make check` | Names, links, versions, diagrams, dependencies, Clippy | Rust, Python 3 |
| `make test` | The same, every test, the inputs that the fuzzer kept, and an installation under two prefixes | groff for the layout of the manual pages |
| `make coverage` | Fails when a line of Rust, Python or Bash never runs in a test | the Rust component `llvm-tools` |
| `make bench` | Fails when reading a name, a list or a version is far slower than it was | |
| `make complexity` | Fails when a function gets harder to read | rust-code-analysis-cli 0.0.25 |
| `shellcheck bin/beonux-update scripts/*.sh` | Mistakes in our shell programs | shellcheck |
| `cargo +1.85.1 test --locked` | The tests with the oldest Rust that we promise | Rust 1.85.1 |
| `ruff check .` | The lint of our Python programs | ruff 0.17.8 |
| `make licences` | Fails when a file does not name its licence | reuse 6.3.0 with chardet |
| `cargo deny --all-features check` | Known faults, licences and sources of what we use | cargo-deny 0.20.2 |
| `make install DESTDIR=…`, `make uninstall DESTDIR=…` | Puts the files where a package has them, and takes them away. `PREFIX` is `/usr/local` unless you name another | |

`.devcontainer/` has all of this. A job on GitHub builds it from nothing and runs `make test` in it. No test touches the disk, the firmware or the start menu of your computer: the programs of the system are stand-ins. Whether an update works on a whole computer is tested in beonux-core, with a virtual one.

`bin/beonux-update` is also in beonux-core, and both copies have to be the same.

## Releases

`.github/workflows/release.yml` writes the files of a release. A change of it on a `night/` branch or in a pull request, or a start by hand, is a trial: the files stay with the run for a week, the package is built and installed in a clean Arch Linux, and nothing is published. A signed tag whose checks have passed makes a draft, and only the owner publishes it. The same files can be made here:

```sh
for part in source sums; do scripts/release.sh beonux-upgrade "$part"; done
```

See `AGENTS.md` for repository rules and versioning (`0.0.1` increments).
