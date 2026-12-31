# beonux-upgrade beside other ways to update a system

All of them replace a whole system, and none leaves half of one behind. They differ in what they are made for. `beonux-upgrade` is for one computer and the person at it, and only for Beonux. If you build a system of your own, take one of the others.

| | What it replaces | What is checked first | When the new system does not start | Many devices |
| :--- | :--- | :--- | :--- | :--- |
| beonux-upgrade | The `usr` partition with its checksums, and the start file | Two signatures on the list of files, OpenPGP and ML-DSA | The boot loader goes back after three tries, or `beonux-upgrade health` finds the login screen missing. The version is remembered and not offered again | No |
| [systemd-sysupdate](https://www.freedesktop.org/software/systemd/man/latest/systemd-sysupdate.html) alone | Partitions, files or folders, as its own files say | Downloads, unless it is told not to | Not its part: [systemd-boot counts the tries](https://systemd.io/AUTOMATIC_BOOT_ASSESSMENT/) | No |
| [RAUC](https://rauc.readthedocs.io/en/latest/basic.html) | Images on partitions or devices | A signed bundle, always | The boot loader chooses the other slot, and RAUC tells it which one is good | Not its part |
| [Mender](https://docs.mender.io/overview/introduction) | A file system image, or an application | An artifact, [which can be signed](https://docs.mender.io/overview/artifact) | The boot loader goes back when the client has not confirmed the update | Yes, with its server |
| [OSTree](https://ostreedev.github.io/ostree/introduction/) | A whole tree of files | The checksum of every object | The version before stays in the boot menu. [Greenboot](https://ostreedev.github.io/ostree/atomic-rollbacks/) can go back by itself | Not its part |

The table says what the linked pages said on 31 December 2026. None of the others was installed or measured for it.

## What this project adds to systemd

`beonux-upgrade` does not write partitions itself. [Its transfer files](../systemd/sysupdate.d/) tell `systemd-sysupdate` what to fetch: `usr`, its verity data, the signature of that, and the start file last, with three tries. Around it this project puts:

- a second signature, [checked before anything is installed](../src/second_signature.rs);
- [a trial](../src/trial.rs) that ends well only when the login screen has run for ten seconds and no service has failed;
- a memory of [the version that failed](../src/failed.rs), so that it is not offered again;
- one window for people, and answers in JSON for scripts.

## Start with something else when

- you do not run Beonux: the transfer files name its partitions and its releases;
- you look after many devices from one place;
- your computer starts without UEFI and systemd-boot;
- you want to change single packages: here the whole system is replaced.
