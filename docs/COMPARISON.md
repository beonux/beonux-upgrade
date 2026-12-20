# beonux-upgrade · choosing where to start

| Project | Start here for | What you get | What you need |
| :--- | :---: | :---: | :---: |
| Rust preview | Checking status | Local diagnostics | Cargo |
| Image wrapper | Reviewing update execution | systemd-sysupdate calls | A provisioned test image |

Read [the boot counter](../systemd/sysupdate.d/90-uki.transfer), [root transfer](../systemd/sysupdate.d/30-root.transfer) and [health service](../systemd/system/beonux-health.service) together. The source image declares a separate `usr` partition while these transfer definitions target `root`. Verify the mapping and release payloads before enabling updates.

- [CLI implementation](../src/main.rs) and [argument handling](../src/lib.rs)
- [Transfer definitions](../systemd/sysupdate.d/)
- [systemd boot assessment](https://systemd.io/AUTOMATIC_BOOT_ASSESSMENT/)
