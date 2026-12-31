# Architecture (`beonux-upgrade`)

A new version of Beonux is written beside the one that runs and tried once. It stays only if it starts well and the person keeps it. Two programs do this, and systemd does the writing.

| File | What it is |
| :--- | :--- |
| `bin/beonux-update` | What a person uses: a menu and four options, in English and French |
| `src/` | `beonux-upgrade`, which looks for a version, checks its signatures, chooses the way back and watches the first start |
| `systemd/sysupdate.d/` | Where the files of an update come from, and which partition each goes to |
| `systemd/system/` | The watch over a new version, the note about a failed one, and a daily look for updates |
| `systemd/repart.d/` | Gives the partition with your files the rest of the disk |

## From a new version to one that is kept

```mermaid
%%{init: {"flowchart": {"nodeSpacing": 48, "rankSpacing": 76}}}%%
flowchart TB
    LIST["<b>List of an update</b><br/>From the server"]:::ingress
    SIGN["<b>Two signatures</b><br/>OpenPGP and ML-DSA"]:::security
    WRITE["<b>systemd-sysupdate</b><br/>Writes the other half"]:::storage
    TRY["<b>First start</b><br/>A trial"]:::control
    HEALTH["<b>health</b><br/>Up to one minute"]:::security
    KEEP["<b>Kept</b><br/>Starts from now on"]:::storage
    BACK["<b>The version before</b><br/>Failure is noted"]:::storage
    LIST --> SIGN
    SIGN --> WRITE
    WRITE --> TRY
    TRY --> HEALTH
    HEALTH -->|well| KEEP
    HEALTH -.->|not well| BACK
    classDef ingress fill:#E8F0FE,stroke:#1D4ED8,stroke-width:2px,color:#0F172A
    classDef control fill:#FEF3E2,stroke:#9A4A00,stroke-width:2px,color:#0F172A
    classDef security fill:#E7F6EC,stroke:#166534,stroke-width:2px,color:#0F172A
    classDef storage fill:#EEF2F6,stroke:#334155,stroke-width:2px,color:#0F172A
```

Figure 1. The way of an update - nothing is written before both signatures are
right, and the version before stays until the new one has started well.

**Legend:** blue is what comes from outside, green is a check, amber is a trial,
grey is what is written. A solid line is the good way, a dotted line the one
back.

**Terms & units:** ML-DSA: a signature that a quantum computer cannot forge.
OpenPGP: the older signature, which systemd checks.

## Rules that hold

1. Nothing is installed without both signatures. A system without the second key installs nothing.
2. The way back starts an older version that has passed its trial, never a newer one. `beonux-decisions` decides that, and whether a version has passed. Its rules are proved there; the code here that reads the disk is tested.
3. A version that failed here is not offered again.
4. No program here listens on the network. Only `check` and `apply` ask a server.
5. Every call to the system goes through one trait, `SystemOps`, so that a test can stand in for each of them.

[Decisions](adr) says why.
