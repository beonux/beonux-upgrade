# Changelog

All notable changes to this project will be documented in this file.

## [0.0.1] - Unreleased

### Highlights

* **Two signatures**: nothing is installed before an OpenPGP signature and one that a quantum computer cannot forge are both right.
* **A trial for each version**: if a new version does not start, the computer starts the one before. We have tested this in virtual computers.
* **One window or one command**: `beonux-update` asks in English and French, and `beonux-upgrade` answers scripts in JSON.

### Changes

- Upgrade and its update command are licensed under GPL-3.0-or-later. The package also includes the licence texts for the beonux-decisions library.

- `status` says "unknown" for what the system does not tell. It made up an image and a version where it was not Beonux.
- An update with a wrong signature is named as such, whichever of the two it is and whenever it is found. The window said that the search did not work, as without a network. `beonux-upgrade check` ends with status 3 then.
- The update window works the same way from every folder that it is started in.
- Only one change of the versions runs at a time. A second update, started while the first one worked, could delete the half-written start file of the first. It ends with status 7 now.
- The update window says in plain words what happened and what to do next, whatever goes wrong: no network, no room, a second update, a start menu that does not listen. It showed the words of other programs, or closed without a word when nobody could say which version runs. Those words are in the journal.
- `beonux-upgrade apply` ends with status 6 when there is no room, and `rollback` with 5 when there is no older version.
- A key typed before the window asks is no answer to it. Return during an update closed the window before anybody could read how it went.
- The code of conduct names an address for a private report.
- The list with both signatures names the exact version before anything is written, and `systemd-sysupdate` is asked for that one only. Every new start file has to be in that list, and one that did not arrive is a failure.
- A release names its parts in a second language too: CycloneDX 1.6 beside SPDX, made from the same list.
- The comparison with other systems is written anew. It had old names of partitions and compared nothing.
- The text of a release has the layout of the organisation: highlights, changes, checksums.
- Every command on the pages is held against the help of the programs, so none of them can get old unseen.
- Before the first release, the update window says that there are no updates yet, where it showed ten technical lines. `beonux-upgrade check` ends with status 5 then; `check --json` is as before.
- `beonux-upgrade parts` prints the list of everything that the newest version is made of, once both signatures and the checksum are right. System Settings asks for it when a person looks for a newer list.
- bash, fish and zsh offer the commands and options of both programs on Tab.
- [VERIFYING.md](docs/VERIFYING.md) shows how to check a signature, with the keys in `KEYS.asc`. A job builds the development container from nothing and runs every test in it.
- A manual page for `beonux-upgrade` and for `beonux-update`, compared with what `--help` says. `beonux-update --version` works.
- `check --channel` is gone. It changed one word of the answer and nothing else: there is one place for updates.
- `make install` writes its prefix into the services, which only knew `/usr`. `make uninstall`, a recipe for Arch Linux that is tried in a clean container, and a trial of a release.
- Remove a table of texts in six languages that no program read, and a report about the repository.
- The update window stays open until Return is pressed, so that its answer can be read. It says that it is working, and to restart after going back.
- `check` says that the system is up to date when there is nothing new. It took that for a failure, as `systemd-sysupdate` ends both the same way.
- A check for functions that are hard to read (`make complexity`), of every Rust and Python file. What is over a limit today may not get worse.
- Keep an older version that was started by hand. `beonux-update --keep` stopped there, as it had passed its trial long ago, and
  the broken version started again.
- Each benchmark has a limit, and one that is too slow fails the checks.
- The inputs that the fuzzer kept run with every `cargo test`, for each of the seven targets. The fuzzer also finds a number that is too large now.
- Remove the copied Lean proofs. No code here was held to them; the originals are in beonux-core, and the rules for updates are proven in beonux-decisions.
- Rust 1.85, the one of Debian Stable, builds the program. A check holds it.
- Check a second signature on updates, with ML-DSA (FIPS 204), before anything is installed. A start file that the signed list does not have is deleted. `apply` ends with status 3 when this signature is the reason. It ends with status 4 when the signature did not arrive.
- Fix rollback: it no longer moves to a newer version when run a second time.
- Take the choice of rollback copy from `beonux-decisions`, where Anneal checks it against its proof.
- Add `beonux-upgrade health`: a new system is kept only after its login screen has run for ten seconds without a restart and no service has failed. `beonux-health.service` runs it.
- Remember the version that did not pass its trial, and why, in `/var/lib/beonux/failed-version`. `check` does not offer it again, `status` and the update window name it, and the version after it is offered. `beonux-decisions` decides, with a proof that Anneal checks. A version that stopped before it could write anything is found by the next start.
- `status` says that only an administrator can see the boot slots and the recovery image, where it said that there were none.
- A daily look for updates without a network is no failed service any more. One with a wrong signature is.
- `status` finds the recovery system. It looked in a folder that no Beonux has, and `recovery upgrade` put the new one there.
- Follow standards v0.0.27. Diagrams say what they show, in light and dark, and a check keeps them so.
- Measure every Python script, also the ones that a test starts, and cover each of their lines with a test. The old check counted three scripts.
- Measure the shell programs too: the lines that bash runs, against the lines on which a command begins. The update window was not in the old number. Every refusal of the window has a test now, in both languages.
