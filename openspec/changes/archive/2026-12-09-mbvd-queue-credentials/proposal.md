# Proposal

## Why

Packaged `mbvd` plays a Service item only when it holds its own Service setup,
which an administrator installs as root with `mbvd --connect <service>` on the
server host. A GUI that is connected to Subsonic, Emby, or Audiobookshelf still
cannot play that Service on an `mbvd` that has no setup: admission drops every
item and the Client shows only "Playback owner rejected the queue replacement".
`mbvd` must be a light passthrough Player owner: it plays what the attached GUI
gives it, with the GUI's Service credentials, for as long as that queue exists.

## What Changes

- **BREAKING** Packaged `mbvd` has no Service setup of its own. `mbvd --connect`
  and `mbvd --disconnect` are removed. Packaged `mbvd` reads no Service setup or
  Service secret file, and it rejects `ApplyServiceSetup` for every Service kind.
  Old secret files under its state directory are ignored and left in place.
- A new additive ctrl capability, which only packaged `mbvd` advertises, lets a
  queue edit that adds items carry Queue credentials: one credential for each
  Service kind that the added items need. The GUI attaches them only to an Owner
  that advertised the capability.
- Packaged `mbvd` holds Queue credentials in memory only, bound to its one queue.
  It holds at most one credential for each Service kind. A queue replacement
  installs the credentials it carries and drops all others. An add with the same
  account replaces the secret; an add with a different account for a kind the
  queue already holds is rejected. A credential is dropped when the last slot of
  its kind leaves the queue. A restart clears the queue and every credential.
- Admission on packaged `mbvd` uses the Queue credentials in place of stored
  setup. Each packaged Service runtime (Emby API and WebSocket, Audiobookshelf
  and Subsonic player contexts) exists only while the queue holds that kind's
  credential. Packaged `mbvd` is an Emby device only while its queue holds an
  Emby credential.
- The GUI never sends a password. Emby sends its access token, Audiobookshelf
  its API key, and Subsonic one fixed token and salt pair derived from the
  password. `mbv-subsonic` gains this token form of the credential.
- Packaged `mbvd` sends its own Emby `DeviceId` with the GUI's token, so Emby
  shows it as its own session.
- A Queue credential never appears in queue state, broadcasts, hello, persisted
  state, logs, or error text. A ctrl command that fails to parse is logged and
  echoed without the payload's values.
- A rejection names the Service kind and the reason (no credential for the
  kind, or a different account than the queue holds) in place of the general
  queue-replacement message.
- The ctrl link stays plain text. The trusted LAN is the boundary for Queue
  credentials in this change. TLS on ctrl TCP is a separate later change.
- The Local Owner (`mbv-owner`) does not change: it reads its own Service setup
  and secret files as before.

## Capabilities

### New Capabilities

- `packaged-queue-credentials`: how packaged `mbvd` receives, holds, scopes,
  replaces, drops, and uses the Service credentials that arrive with its queue.

### Modified Capabilities

- `packaged-daemon-service-runtime`: packaged Service runtimes come from Queue
  credentials, not from stored setup; durable setup revisions and setup
  reconciliation are removed from packaged `mbvd`.
- `mbvd-service-administration`: every requirement is removed (`mbvd --connect`
  and `mbvd --disconnect` no longer exist).
- `ctrl-protocol`: adds the Queue credential capability and its fields;
  packaged `mbvd` rejects `ApplyServiceSetup` for every kind.
- `audiobookshelf-podcast-playback`: packaged eligibility and credential
  transport use Queue credentials; the `mbvd --connect abs`/`--disconnect abs`
  purge requirement is removed.
- `audiobookshelf-service-setup`: only the Local daemon loads Audiobookshelf
  owner context from its own storage.
- `unified-playback-queue`: owner admission on packaged `mbvd` reads Queue
  credentials.

## Impact

- `crates/mbv-ctrl`: capability constant, optional credential field on
  `UnifiedQueueReplace` and `UnifiedQueueAppend`, redacted `Debug`, fixtures and
  schemas under `protocol/ctrl/v10/`.
- `crates/mbv-daemon`: packaged startup builds no runtime from storage; new
  queue-credential store on the packaged owner; admission, runtime install and
  drop, Emby WebSocket start and stop, `ApplyServiceSetup` rejection, rejection
  reasons, value-free parse-failure log and echo.
- `crates/mbvd`: `--connect`, `--disconnect`, their admin and reconcile modules,
  and the usage text are removed.
- `crates/mbv-subsonic`, `crates/mbv-player`: token-and-salt credential form.
- `crates/mbv-remote-player`, `crates/mbv-client-core`: capability negotiation
  and attaching credentials to replace, append, and hand-off.
- Docs: new ADR amending ADR 0019 for packaged `mbvd`; `CONTEXT.md` (new term
  *Queue credential*; *mbvd* and *Owner admission* updated); `docs/recipes.md`
  if a capability site moves.
- No new dependency.
