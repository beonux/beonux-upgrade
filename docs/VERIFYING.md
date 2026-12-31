<!-- SPDX-License-Identifier: MIT OR Apache-2.0 -->

# Check who signed it

The owner signs each release with one of the SSH keys in [KEYS.asc](../KEYS.asc). No version has been released yet; the first lines below work today, the others from 0.0.1 on.

## The keys

Compare the file with the signing keys that GitHub gives for the owner:

```sh
curl -s https://api.github.com/users/sebastienrousseau/ssh_signing_keys
```

## A commit or a version

Git checks both against the file:

```sh
git -c gpg.ssh.allowedSignersFile=KEYS.asc verify-commit HEAD
git -c gpg.ssh.allowedSignersFile=KEYS.asc verify-tag v0.0.1
```

Good looks like `Good "git" signature for sebastienrousseau@users.noreply.github.com`. A signed merge covers the commits below it, which may have no signature of their own. Work in progress, such as a branch `night/…`, is not signed.

## A file of a release

```sh
sha256sum -c SHA256SUMS
gh attestation verify beonux-upgrade-0.0.1.tar.gz --repo beonux/beonux-upgrade
```

The first line finds a damaged file. The second asks GitHub whether our release workflow built it, and from which commit.
