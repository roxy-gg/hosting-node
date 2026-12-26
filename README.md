# Roxy Hosting Node

Single-owner Linux gateway for Roxy Desktop. One Rust TLS service runs as
`roxy-host` and forwards authorized calls to the hosted Roxy Electron process
over `/run/roxy/runtime.sock`. One Linux VM serves many projects, Git worktrees,
and paired desktops. Worktrees are not security boundaries. All paired clients
and agent code must be trusted with every project and the hosted runtime's
provider access. Use a dedicated machine and restrict inbound TCP 7443 to your
devices or VPN. Do not use for mutually untrusted tenants.

## Installation

Requires systemd on x86_64 Debian 12, Ubuntu 22.04 or Ubuntu 24.04.

```bash
curl -fsSL https://roxy.gg/hosting/install.sh | sudo --preserve-env=SSH_CONNECTION bash
```

Use Settings > Server Hosting in Roxy, enter a display name, reachable address
and the single-use key from the installer. The key includes a certificate pin;
transfer it privately. Another desktop needs a fresh code, not another install.
All commands below run on the server:

```bash
sudo -u roxy-host /usr/local/bin/roxy-host pair
sudo -u roxy-host /usr/local/bin/roxy-host devices
sudo -u roxy-host /usr/local/bin/roxy-host revoke DEVICE_ID
sudo journalctl -u roxy-host -u roxy-runtime
```

To repair an existing installation from your desktop's SSH session without
reinstalling packages or restarting healthy services:

```bash
curl -fsSL https://roxy.gg/hosting/install.sh | sudo --preserve-env=SSH_CONNECTION bash -s -- --repair
```

Both modes enable the services at boot, verify local TLS on TCP 7443 and
issue a fresh pairing code. If UFW is active, a persistent allow rule is
added for the SSH client's IPv4 only. Use `--allow-ip DESKTOP_IPV4` after
`--repair` when using a bastion, web console or another network. UFW is
never enabled automatically. Existing rules are not removed. Provider
firewalls and NAT must separately permit the same connection.

Issuing a key invalidates the previous unused code. Codes expire after 15 minutes.
Device IDs are SHA-256 digests of random per-device credentials. Forgetting a
server on Desktop does not revoke it. Revocation denies subsequent requests,
not accepted work. Preserve `/var/lib/roxy`, `/var/lib/roxy-host` and
`/etc/roxy-host/vault` together in protected backups. Reinstalling restarts both
services, which can interrupt running turns. A desktop disconnect does not.

The pairing form can append SKILL.md files, disabled standard HTTPS MCP
definitions, preferences, and provider profiles to an existing node. Different
URLs with the same MCP name get a suffix. Repeating the import keeps the
existing settings. Profiles are labels and preferred models, not credentials.
Only authorized accounts are available for inference. Importing settings never
starts provider sign-in. The picker loads each linked account's model catalog
independently, refreshes stale catalogs on wake, and offers manual refresh.
Accounts stay on the server and can be selected independently per hosted chat.
Review skills and project files for secrets before upload. Git roots retain
their branch and sanitized source metadata. The node attempts a shallow fetch
of the exact source commit for GitHub, GitLab and Bitbucket Cloud. If unavailable,
or if tracked files were excluded, the project stays an independent snapshot.
Batched uploads support
512 MiB in total, 32 MiB per file and 50,000 files. A partial upload is not
listed as a project; abandoned transfers expire after ten idle minutes.

**Publish PR** uses Git and GitHub CLI on the initiating desktop, not a forwarded
credential. It applies the cumulative committed diff since import (up to 12 MiB)
to the local origin default-branch tracking ref in a temporary index. Review
the destination and changes before approving. Old snapshots need a local GitHub
checkout selected once. If CLI creation fails after push, a compare link is
provided. Unattended server pushes require separately provisioned Git access.

Deleting one session or clearing a project's sessions removes their history,
including child transcripts, and stops background processes. It keeps project
files and Git worktrees. Stop active turns and cancel pending prompts first.

**Delete project** is separate. It permanently deletes the session history and
moves the checkout and verified Git worktrees into a private recovery directory
under `/var/lib/roxy/.roxy-trash/<id>/` on the node. `paths.json` records their
original locations. Nothing is automatically purged. To recover files, stop
the runtime and move `project` and, if present, `worktrees` back to their recorded
locations only if they are still vacant. Never overwrite a new checkout.

Hosted clients can inspect changes and edit text files in the selected checkout.
Saves require the revision that was read. Rich transcripts include bounded tool
output, diffs, screenshots and nested tool progress; only pair trusted clients.

## Development

Run `cargo test --locked` and `cargo build --release --locked` on Linux with
stable Rust. Tag `v*` to package the gateway, hosted runtime and SHA-256 sidecars.
The release workflow applies `runtime.patch` to a pinned Roxy revision until
hosted mode lands upstream. The installer and manual two-device smoke
workflow are in roxy-gg/roxy.gg. Checksums verify asset integrity, not independent
publisher signatures. Do not advertise the command until the smoke run passes.
