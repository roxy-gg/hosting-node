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
Run `roxyhost help` on the server for the command list. The normal installer
installs `roxyhost` in `/usr/local/bin`; `--repair` does not install it.

```bash
roxyhost status                 # release, service states and timer
roxyhost version
sudo roxyhost enable            # start now and on boot
sudo roxyhost disable           # stop now and disable startup on boot
sudo roxyhost start             # start, stop and restart leave boot settings alone
sudo roxyhost stop
sudo roxyhost restart
sudo roxyhost logs -f           # omit -f for the last 100 entries
sudo roxyhost pair
sudo roxyhost devices
sudo roxyhost revoke DEVICE_ID
sudo roxyhost uninstall         # type yes to confirm; --yes skips the prompt
```

Stopping, restarting, disabling and uninstalling interrupt running work. The
update timer has its own setting and skips stopped nodes. Uninstall removes
the services, timer, installed builds and commands. It keeps projects, chats,
paired devices, certificates, credentials, service users and firewall rules.
Reinstalling on the same server reuses those credentials and device grants.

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

## Automatic updates

The first signed release and updated installer are both required. On legacy
nodes (including v0.4.0), finish work and run the normal installer once **after**
that rollout. The old runtime cannot reserve an idle window. `--repair` does
not install the updater. Already paired desktops keep their access.

The root-owned `roxy-host-update.timer` checks GitHub Releases approximately
every 30 minutes, with up to three minutes of jitter. It verifies the stable
tag's Sigstore signature and both file hashes, then waits for an idle check.
Active turns, subagents, queued prompts (including paused or delayed ones),
running background commands, transfers and pending sign-ins defer the switch.
Long-lived dev servers can defer it indefinitely. Stop them when ready.

Expect a brief disconnect. The gateway and runtime switch together. If startup,
certificate continuity or authentication checks fail, the updater switches
back, checks the previous version and records the failed tag to avoid a loop.
The next run also recovers interrupted switches. This is binary rollback, not
a data restore. Keep backups and ship backward-compatible data migrations.
Updates do not issue pairing codes, change firewall rules or install packages.

```bash
sudo roxyhost update               # check now; still respects busy work
sudo roxyhost auto-update disable  # opt out of scheduled checks
sudo roxyhost auto-update enable   # opt back in
```

## Setup and accounts

Use a Desktop build with three-step hosted setup and a node running 0.5.0 or
newer. To upgrade once the installer points to the new release, let active
turns finish and rerun the normal installer. `--repair` does not upgrade the
runtime. Keep the existing data directories and vault; paired devices do not
need to pair again. Older desktops can still use server-initiated sign-in.

**Setup** can append SKILL.md files, disabled standard HTTPS MCP
definitions, preferences, and provider profiles to an existing node. Different
URLs with the same MCP name get a suffix. Repeating the import keeps the
existing settings. Profiles are labels and preferred models, not credentials.
Importing settings never starts provider sign-in.

**Inference** starts a new login on Desktop for the selected server. Desktop
completes browser approval and token exchange, then sends the new grant over
the paired TLS connection. The runtime stores Copilot credentials in its vault
and CLIProxy subscriptions in the sidecar's private auth directory. Reconnect
the same account to preserve existing chat selections. The picker loads each
linked account's model catalog independently, refreshes stale catalogs on wake,
and offers manual refresh.
Accounts stay on the server and can be selected independently per hosted chat.

**Git** is separate from Copilot. Connect GitHub.com, GitLab.com or an Azure
DevOps organization before uploading private repositories. Use a public OAuth
device client configured on Desktop or provide a dedicated, scoped personal
access token. No OAuth client secret or desktop Git keychain is needed on the
node. The runtime encrypts Git grants with the installation vault and refreshes
them on demand when a refresh token is available. Personal access tokens need
manual replacement. Reconnect the same identity, or disconnect before switching.
Disconnect removes the node's copy, not the grant at the provider.

All projects and paired devices share this Git access. The runtime's HTTPS Git
helper uses `/run/roxy/git.sock` (mode 0600); it is not a gateway endpoint.
Do not expose either Unix socket over the network. Forgetting a device does
not disconnect server accounts.

## Projects

Review skills and project files for secrets before upload. Git roots retain
their branch and sanitized source metadata. The node attempts a shallow fetch
of the exact source commit for GitHub, GitLab, Azure DevOps and Bitbucket Cloud.
If unavailable, or if tracked files were excluded, the project stays an
independent snapshot.
Batched uploads support
512 MiB in total, 32 MiB per file and 50,000 files. A partial upload is not
listed as a project; abandoned transfers expire after ten idle minutes.

**Publish PR** uses Git and GitHub CLI on the initiating desktop, not a forwarded
credential. It applies the cumulative committed diff since import (up to 12 MiB)
to the local origin default-branch tracking ref in a temporary index. Review
the destination and changes before approving. Old snapshots need a local GitHub
checkout selected once. If CLI creation fails after push, a compare link is
provided. Server-side HTTPS pushes require Git access with write permissions.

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
stable Rust. Push a protected `vMAJOR.MINOR.PATCH` tag to package the gateway,
hosted runtime and SHA-256 sidecars. Only tag stable, rollback-compatible builds.
The release workflow applies `runtime.patch` to the pinned Roxy revision and
checks the packaged Linux runtime with `test-runtime.sh` on a disposable runner.
When updating the pin, drop hunks already merged upstream. The release job uses
GitHub OIDC and Cosign to sign `hosting.sha256` as this workflow at the exact
tag. Protect the workflow and tag creation as root-level deployment access.
Never reuse a release tag. No signing secret or installer digest edit is needed
for routine releases. The installer in roxy-gg/roxy.gg pins the verifier and
the legacy v0.4.0 bootstrap only. Run its two-device hosting smoke workflow on
the first signed release before deploying the installer or advertising it.
