<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Beonux Upgrade: user manual

An update puts a new version of Beonux beside the one you use. You try it, and then you keep it or go back. Your files stay as they are.

## Update

Open **System Settings**, then **General**, and there **Software update**. Or type `beonux-update` in Terminal.

1. Choose **Look for an update and try it once**. Getting it can take some minutes.
2. Restart when you like. The new version starts.
3. Go to the same place again and choose **Keep the version I am trying**.

If you do not keep it, the version from before starts again at the next restart. If the new one does not start well, that happens by itself.

## Go back

Choose **Go back to the version before**, and restart. This works as long as that version is still on the disk, which is until the next update.

An app of the newer version may have changed its files. The older app may not read them. Keep a backup of what matters.

## A version that did not work here

Beonux remembers it and does not offer it again; the version after it comes as usual. To try the same one once more, name it:

```sh
sudo beonux-upgrade apply --version 0.0.2
```

## In scripts

| What | Command |
| :--- | :--- |
| What runs, and what is on the disk | `sudo beonux-upgrade status --json` |
| Is there something newer? | `sudo beonux-upgrade check --json` |
| What would an update do? | `beonux-upgrade apply --dry-run` |
| What is the newest version made of? | `beonux-upgrade parts` |
| Did this computer start well? | `sudo beonux-upgrade verify --json` |

`beonux-upgrade --help` lists every command. On other systems `man beonux-upgrade` also says what each number at the end means; Beonux itself has no `man`.

## When something goes wrong

| What you see | What helps |
| :--- | :--- |
| "The search for an update did not work" | Look whether the computer is online, and try again later |
| "The version you use now is not kept yet" | Keep it first. Otherwise there would be no way back |
| "The signature of this update is not right" | Do not install it by other means. Please [tell us](https://github.com/beonux/beonux-upgrade/security/advisories/new) |
| "There is no older version on this computer" | There is nothing to go back to |
| "There is no room for the update" | Type `sudo beonux-upgrade clean`, which takes old parts away, and try again |
| "Another update is at work" | Wait until it has ended. Only one runs at a time |
| The computer does not start at all | Use [beonux-recovery](https://github.com/beonux/beonux-recovery) from a USB key |
