# Threat Model (`beonux-upgrade`)

What could go wrong for a person: a system from a stranger, a system that does not start, or an old one with known faults.

```mermaid
%%{init: {"flowchart": {"nodeSpacing": 48, "rankSpacing": 76}}}%%
flowchart TB
    EXT["<b>Not trusted</b><br/>Server, names on the disk"]:::ingress
    READ["<b>Checks</b><br/>Signatures, strict reading"]:::security
    CORE["<b>beonux-upgrade</b><br/>Runs as root"]:::control
    OUT["<b>Other half of the disk</b><br/>Tried once"]:::storage
    EXT --> READ
    READ --> CORE
    CORE --> OUT
    classDef ingress fill:#E8F0FE,stroke:#1D4ED8,stroke-width:2px,color:#0F172A
    classDef control fill:#FEF3E2,stroke:#9A4A00,stroke-width:2px,color:#0F172A
    classDef security fill:#E7F6EC,stroke:#166534,stroke-width:2px,color:#0F172A
    classDef storage fill:#EEF2F6,stroke:#334155,stroke-width:2px,color:#0F172A
```

Figure 1. Where trust begins - what the server sends counts only with two right
signatures, and even then it has to pass a trial.

**Legend:** blue is what is not trusted, green is a check, amber is what does
the work, grey is what is written. A solid line is the way of the data.

**Terms & units:** Root: the account that may do everything.

| What could happen | What stands against it | Where that is tested |
| :--- | :--- | :--- |
| A stranger offers a system | Two signatures on the list of files, by two methods | `src/second_signature.rs`, and a virtual computer in beonux-core |
| A file is not the one in the list | systemd-sysupdate compares its checksum. A new start file that the list does not name is deleted | `src/arrival.rs` |
| A server offers another version than the signed one | The list with both signatures names the version before anything is written, and systemd is asked for exactly that one | `src/arrival.rs` |
| A new version does not start well | It is tried once, and the version before is still there | `tests/test_boot_trial.py`, `src/trial.rs` |
| Going back leads to a version that never worked | Only one that has passed its trial | `beonux-decisions`, `src/slots.rs` |
| Strange names, lists or words | They are read strictly | seven targets in `fuzz/`, on every pull request |
| The recovery system is half written | It is written beside the old one, checked, and takes its place in one step | `src/recovery.rs` |

## What this does not cover

- **An image without the second key**, such as a development build, checks the first signature only.
- **Whoever has root** can change the keys and the services.
- **An old version offered again:** the signatures do not say how new a list is. A server that is held back can hide an update. It cannot install an older one as if it were new, as systemd-sysupdate compares the versions.
- **Your files:** a newer app may write them in a way that the older one does not read. A backup is the answer to that.

Report a weakness [privately](../SECURITY.md).
