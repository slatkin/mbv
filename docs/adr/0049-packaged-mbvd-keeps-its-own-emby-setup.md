---
status: accepted
---

# Packaged mbvd Keeps Its Own Emby Setup

Packaged `mbvd` loads its Emby setup and its secret from its own storage, and
it runs its Emby runtime from startup. A queue edit carries no Emby
credential. This amends [ADR 0048](0048-packaged-mbvd-takes-service-credentials-from-its-queue.md)
for Emby only. Audiobookshelf and Subsonic keep Queue credentials, and the
rest of [ADR 0048](0048-packaged-mbvd-takes-service-credentials-from-its-queue.md)
stands.

## Context

[ADR 0048](0048-packaged-mbvd-takes-service-credentials-from-its-queue.md)
moved every Service credential on packaged `mbvd` into the queue. The Emby
credential lived only in the memory of the daemon, and a restart dropped it.
After a restart, a headless `mbvd` was not an Emby device. It became an Emby
device again only when a Client attached and sent a queue edit that carried an
Emby credential.

[mbvd](../../CONTEXT.md#mbvd) is a standing service on a headless server. A
headless `mbvd` must be an Emby device after a restart, with no Client
attached. A queue-scoped token cannot give that: the queue is empty after a
restart, so no credential exists, and no Client has attached to bring one. The
Owner admission rule
([Owner admission / Service eligibility](../../CONTEXT.md#owner-admission--service-eligibility))
then dropped every Emby item, and the playback-target chooser showed no Emby
device to reach.

The stored setup and the secret file that an administrator saved on the host
were still there. [ADR 0048](0048-packaged-mbvd-takes-service-credentials-from-its-queue.md)
left them in place and read them not at all.

## Decision

- **Packaged `mbvd` loads its Emby setup at startup.** At startup, packaged
  `mbvd` reads the Emby setup and the secret file from its own storage, the
  same storage path that the Local Owner uses
  ([ADR 0019](0019-player-owners-resolve-service-playback.md)). It starts its
  Emby runtime with no Client attached. Missing or unreadable files give no
  Emby runtime.
- **`mbvd --connect emby` writes that setup.** The Service administration
  command returns for Emby only. `--connect abs`, `--connect subsonic`, and
  both `--disconnect` actions stay removed. The command runs as the `mbvd`
  system user, the user that the daemon runs as. It refuses to run as root:
  root-written setup and secret files are not readable by the `mbvd` user, and
  a restart then silently gives no Emby runtime.
- **A queue edit carries no Emby credential.** `QueueCredential` has no Emby
  form. The queue-credentials capability and the credential field stay, for
  Audiobookshelf and Subsonic only
  ([Queue credential](../../CONTEXT.md#queue-credential)).
- **The Emby runtime follows the stored setup, not the queue.** The Emby
  runtime lives while the stored setup lives. No queue edit, no clear, and no
  restart removes it. When the service reports that the token rotated, the
  daemon reads the secret file again.
- **Audiobookshelf and Subsonic keep Queue credentials.** For these kinds,
  [ADR 0048](0048-packaged-mbvd-takes-service-credentials-from-its-queue.md)
  stands: the credential rides on the queue edit, lives in memory, and leaves
  with the last slot of its kind.

## Considered options

- **Persist the queue credential to a file (rejected).** That adds a second
  storage path next to the stored setup, and it gives no administrator step to
  repair a bad or revoked token.
- **Keep ADR 0048 unchanged (rejected).** It loses the standing device: after
  a restart, a headless `mbvd` is not an Emby device until a Client sends
  Emby items.

## Consequences

- The Emby device identity is `mbvd`'s own, as before this change. `mbvd`
  holds its own token, its own device id, and its own device name, so Emby
  shows `mbvd` as a session apart from the GUI's session.
- A host that lost its Emby runtime needs one administration step:
  `sudo -u mbvd mbvd --connect emby`. The daemon picks up a repaired token
  with no restart.
- The GUI and packaged `mbvd` ship together, as
  [ADR 0048](0048-packaged-mbvd-takes-service-credentials-from-its-queue.md)
  says. That pair rule now guards the removal of the Emby credential from the
  queue edits.
- [Invariant 39](../invariants/39-queue-credentials-stay-in-packaged-memory.md)
  keeps its rule for the Queue credentials that remain. Emby is out of its
  scope: the packaged Emby secret file is a stored file that `mbvd` reads
  again, not a queue value in transit.
- Related decisions: [ADR 0019](0019-player-owners-resolve-service-playback.md)
  keeps the Service playback lifecycle in the Player owner, and
  [ADR 0034](0034-each-player-owner-keeps-its-own-queue.md) keeps one queue
  for each Player owner. The
  [`packaged-daemon-service-runtime`](../../openspec/specs/packaged-daemon-service-runtime/spec.md)
  spec holds which runtimes the packaged owner runs. The terms are
  [mbvd](../../CONTEXT.md#mbvd),
  [Queue credential](../../CONTEXT.md#queue-credential), and
  [Owner admission / Service eligibility](../../CONTEXT.md#owner-admission--service-eligibility).
