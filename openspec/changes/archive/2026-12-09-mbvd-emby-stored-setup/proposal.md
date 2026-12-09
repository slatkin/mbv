# Proposal

## Why

Since 0.32.0 (`mbvd-queue-credentials`, ADR 0048), packaged `mbvd` gets its
Emby token only from a Client's queue edit and holds it in memory. After a
restart it has no Emby credential, so it is not an Emby device. Emby does not
show a headless `mbvd` (for example, `music.local`) as a play-to target until a
GUI attaches and plays Emby items to it. A standing Emby device is the main
reason to run `mbvd`. This change reverts the Emby side of that change.
Audiobookshelf and Subsonic keep Queue credentials.

## What Changes

- Packaged `mbvd` loads its own Emby setup and Emby secret from its state
  directory at startup again, as before 0.32.0. When the setup is present and
  usable, `mbvd` starts its Emby runtime (API client, WebSocket, remote
  commands, capability registration) with no Client attached. It is an Emby
  device after each restart.
- `mbvd --connect emby` returns: the interactive administrator command that
  validates the setup against Emby, commits it, and tells a running owner to
  reread it through `ApplyServiceSetup { kind: Emby }` on the local Unix ctrl
  socket. Its pre-0.32.0 behaviour, exit codes, and different-server
  replacement come back unchanged. `mbvd --connect abs`, `--connect subsonic`,
  `--disconnect abs`, and `--disconnect subsonic` stay removed.
- Packaged `mbvd` accepts `ApplyServiceSetup` for Emby again (local Unix ctrl
  socket only). It still refuses Audiobookshelf and Subsonic.
- **BREAKING (ctrl)** The `Emby` variant of `QueueCredential` is removed. The
  GUI never sends an Emby Queue credential. Owner admission on packaged `mbvd`
  admits Emby items from its stored Emby setup, as the Local Owner does. The
  queue-credential store, identity checks, pruning, and rejection reasons
  cover only Audiobookshelf and Subsonic.
- An Emby item added to packaged `mbvd` with no stored Emby setup is rejected
  with a reason that names Emby, as before. The queue stays unchanged.
- The Emby token rotation reread (`refresh_emby_secret_if_rotated`) runs on
  packaged `mbvd` again. The packaged "credential no longer valid" report and
  runtime drop no longer apply to Emby; an Emby authentication failure follows
  the pre-0.32.0 path.
- The emptying of the queue no longer drops the Emby runtime on packaged
  `mbvd`. The Emby runtime lives while the stored setup lives.

## Capabilities

### New Capabilities

- None.

### Modified Capabilities

- `packaged-queue-credentials`: scope narrows to Audiobookshelf and Subsonic;
  the Emby device-identity requirement and every Emby scenario move out.
- `packaged-daemon-service-runtime`: packaged `mbvd` reads its Emby setup and
  secret at startup; the Emby runtime follows stored setup, not a Queue
  credential.
- `mbvd-service-administration`: the Emby connect requirements return.
- `ctrl-protocol`: `QueueCredential` carries no Emby variant; packaged `mbvd`
  accepts `ApplyServiceSetup` for Emby on its local Unix socket.
- `unified-playback-queue`: packaged admission of Emby items reads stored
  Emby setup.

## Impact

- Order: this change applies on top of `mbvd-queue-credentials`, which shipped
  in 0.32.0 but is not archived. Archive `mbvd-queue-credentials` first, then
  this change. The deltas here are written against the specs as they stand
  after that archive.
- `crates/mbv-ctrl`: drop `QueueCredential::Emby`; refresh fixtures and the
  ctrl-cmd schema under `protocol/ctrl/v10/`.
- `crates/mbv-daemon`: packaged startup loads Emby; `ApplyServiceSetup` for
  Emby on packaged; Emby removed from the queue-credential store, pruning,
  runtime-follows-credential, and the credential-rejection hook; rotation
  reread on packaged again.
- `crates/mbvd`: restore `--connect emby`, its admin lock, the Emby parts of
  `reconcile`, and their tests from `5ef18ac38^`.
- `crates/mbv-client-core`: `queue_credentials_for` yields no Emby credential.
- Docs: new ADR that amends ADR 0048 for Emby; `CONTEXT.md` (*mbvd*, *Queue
  credential*); invariant 39; `docs/recipes.md` step 7.
- On a host that ran 0.32.0, the Emby setup and secret files that an earlier
  `mbvd --connect emby` wrote are still in place (0.32.0 ignored them and left
  them). They load again with no administrator step.
- No new dependency.
