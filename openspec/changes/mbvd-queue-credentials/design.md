# Design

## Context

See proposal.md for the motivation. The current state that shapes the approach:

- `DaemonStartupContext::new` (`crates/mbv-daemon`, `context.rs`) builds
  `EmbyOwnerContext`, `AudiobookshelfOwnerContext`, and `SubsonicOwnerContext`
  from stored setup and secret files for both roles. `start_daemon` starts the
  Emby WebSocket only when the Emby runtime exists at start, and installs the
  Audiobookshelf and Subsonic player contexts with
  `install_daemon_audiobookshelf_context` and `install_daemon_subsonic_context`.
  Both read the secret from disk again.
- Beyond startup, several runtime paths re-read a Service secret from disk at
  point of use: `install_daemon_audiobookshelf_context` and
  `spawn_audiobookshelf_progress_refresh` (`audiobookshelf.rs`),
  `install_daemon_subsonic_context` (`subsonic.rs`), the Cast contexts
  (`cast_resolve.rs`, `cast/progress.rs`), and `refresh_emby_secret_if_rotated`
  (`event_loop/player_events.rs`), which runs after every failed playback on
  both roles.
- `ApplyServiceSetup` swaps a runtime in place through `reconcile_packaged_emby`,
  `reconcile_packaged_audiobookshelf`, and `reconcile_packaged_subsonic`
  (`reconciliation.rs`). The Local Owner uses this path for Audiobookshelf and
  Subsonic. Packaged `mbvd` uses it for all three kinds.
- Admission is `daemon_admits` with `DaemonAdmission { audio_only, services:
  OwnerServices }` (`control_queue.rs`). `CtrlContext::admission` fills
  `OwnerServices` from the presence of each runtime. `prepare_replacement_slots`
  (`control/queue_setup.rs`) runs the transport rejections, then admission. It
  reports "Playback owner rejected the queue replacement" when nothing is
  admitted.
- Only `UnifiedQueueReplace` and `UnifiedQueueAppend` (which also inserts with
  `before`) add items that a Client sends. `UnifiedAdoptQueue` has no Client
  sender.
- Packaged `mbvd` has one queue. It does not advertise `named-queues`, and it
  starts with one empty `Default` queue.
- The ctrl peer role is not on the wire. A Client knows an Owner only through
  its advertised capabilities (`CtrlCompatibility`, set in
  `read_server_hello`).
- Subsonic auth in `mbv-subsonic` (`auth.rs`, `url.rs`) and
  `SubsonicPlayerContext` (`mbv-player`, `sources.rs`) takes the password and
  makes a new salt for each request.
- A ctrl parse failure logs and echoes the serde error
  (`core_ctrl_spawn.rs`, `daemon.ctrl_command_parse.failed`). serde error text
  can quote string values.
- `EmbyClient` sends `device_id()` and `device_name()` from `mbv-emby`
  (`types.rs`). The token-check logic in the Jellyfin fork of Emby accepts a
  token with any `DeviceId`, keeps the request's `DeviceId` for the session,
  and writes the request's `Device` and `Version` into the token's device
  record.

## Goals / Non-Goals

**Goals:**

- One credential source per role: packaged `mbvd` reads Queue credentials, and
  the Local Owner reads its storage. The two never mix.
- Runtime install and drop on packaged `mbvd` reuse the same code that runtime
  replacement already uses. Only the input changes.
- A missing or conflicting credential gives a rejection that names its kind.

**Non-Goals:**

- TLS on ctrl TCP. That is a later change: a self-generated certificate, pinned
  by the GUI on first use.
- Any change to the Local Owner's Service setup, storage, or
  `ApplyServiceSetup` handling.
- Named queues on packaged `mbvd`.
- Deleting old Service secret files on the `mbvd` host.
- A GUI screen or field for Queue credentials. The GUI uses the Service setups
  it already has.

## Decisions

### D1. Credentials ride on the two add commands

`UnifiedQueueReplace` and `UnifiedQueueAppend` get an optional field
`credentials: Vec<QueueCredential>` (`#[serde(default, skip_serializing_if =
"Vec::is_empty")]`). `QueueCredential` is a new enum in `mbv-ctrl`:

```text
QueueCredential::Emby           { server_url, user_id, token: ServiceSecret }
QueueCredential::Audiobookshelf { server_url, api_key: ServiceSecret }
QueueCredential::Subsonic       { server_url, username, token: ServiceSecret, salt: ServiceSecret }
```

`ServiceSecret` is a `#[serde(transparent)]` newtype over `String`, with a
hand-written `Debug` that prints `<redacted>` (the pattern of `SubsonicClient`
and `EmbyClient`). `QueueCredential::kind()` returns the `ServiceKind`.
`UnifiedAdoptQueue` gets no field. On packaged `mbvd`, it admits Service items
only for kinds the queue already holds a credential for.

The capability is `CTRL_CAP_QUEUE_CREDENTIALS = "queue-credentials"`. It is
additive, and `CTRL_PROTOCOL_VERSION` stays the same. `daemon_hello` adds it
only for `DaemonRole::Packaged`. The wire shape changes, so the `wire_id`
digest, the `protocol/ctrl/v10/` fixtures, and the schemas are regenerated. The
`docs/recipes.md` ctrl recipe gives the site order.

Alternatives:
- A separate `SetQueueCredentials` command. It creates a race and a two-step
  failure mode between the credential and the edit it belongs to. Rejected.
- Credentials in the hello. They would then belong to the connection, not the
  queue, and a second Client could not bring its own. Rejected.

### D2. Account identity for each kind

An add with a held kind compares identities. Server URLs are normalized with
the `EmbySetup::new` rule (trim whitespace and one trailing slash), moved into
one shared helper in `mbv-config`.

| Kind | Identity | Secret replaced on match |
|------|----------|--------------------------|
| Emby | server URL, `user_id` | token |
| Subsonic | server URL, `username` | token and salt |
| Audiobookshelf | server URL, API key | nothing (the key is the identity) |

`AudiobookshelfSetup` has no user field. The API key therefore is the
identity: a rotated key on the same server counts as a different account until
the queue is replaced. A rejection reason names the kind, the server URL, and
the user name or user id. It never names a secret.

### D3. A credential store on the packaged owner

`DaemonPlayerOwner` gets `queue_credentials: QueueCredentials`. This is a small
map from `ServiceKind` to the held credential, and it is always empty on
`DaemonRole::Local`. A queue edit goes through these steps:

1. Run the existing transport rejections.
2. On Local: reject any non-empty `credentials` with "this Player owner does not
   take Service credentials".
3. On Packaged: build the candidate credential set.
   - Replace: the carried credentials only.
   - Append: the held set, merged with the carried credentials. A differing
     identity rejects the whole edit (D2).
4. Run admission with `OwnerServices` from the candidate set (D4). A Service
   item whose kind has no candidate credential rejects the whole edit with a
   reason that names that kind. This follows the existing rule that the
   transport rejections refuse outright and never drop silently.
5. Only after the edit is accepted: install the candidate set, prune kinds that
   have no slot left, and apply runtime changes (D5).

The prune step ("drop a credential with the last slot of its kind") also runs
after every other queue mutation on the packaged owner through one shared
helper, `prune_credentials_to_queue`, called at each packaged mutation site:
the remove, remove-slots, and clear handlers in `control/queue_edit.rs`, and
the consume and natural-completion observation path that broadcasts through
the event loop (`handle_track_completed` / `handle_player_event`). There is no
single broadcast choke point: ctrl-path handlers broadcast directly, so each
site calls the helper after acceptance and broadcast. Each call drops every
credential whose kind has no slot left and drops its runtime with the task-4.1
drop functions.

### D4. Admission reads a role-specific source

`CtrlContext::admission` fills `OwnerServices` from runtime presence on Local,
as today. On Packaged it fills them from the candidate credential set of
step 3. `daemon_admits` does not change.

### D5. Runtimes are installed from values, not from storage

Each `reconcile_packaged_*` function is split into two parts:
- a storage reader, used only by Local `ApplyServiceSetup`;
- `install_*_runtime(values, generation)` / `drop_*_runtime`, used by both roles.

The install part takes plain setup values and a secret.

- **Emby:** build or retarget the `EmbyClient` (server URL, user id, token),
  update the Player's Emby pair, and start the WebSocket. Dropping stops the
  WebSocket, clears the Player's Emby pair, and sets the runtime to `None`.
- **Audiobookshelf:** build `AudiobookshelfPlayerContext` from server URL, API
  key, and `device_id()`.
- **Subsonic:** build `SubsonicPlayerContext` with the token form (D6).

The owner contexts carry their secret from that install input:
`AudiobookshelfOwnerContext` gains the API key and `SubsonicOwnerContext` gains
the `SubsonicAuth`. Every point-of-use reader named in Context
(`install_daemon_audiobookshelf_context`, `spawn_audiobookshelf_progress_refresh`,
`abs_cast_context`, `install_daemon_subsonic_context`, `subsonic_cast_context`,
`build_subsonic_reporting`) reads the runtime's carried secret on both roles.
`refresh_emby_secret_if_rotated` is Local-only: a packaged owner has no secret
file to heal from, so a failed run never swaps a stale on-disk token in.

Every install or replacement advances `SetupGeneration`, so completions from an
earlier credential are ignored. Same-account refresh (D2) also advances it.
`DaemonStartupContext::new` builds no runtime for `DaemonRole::Packaged`.
`EmbyOwnerContext.revision` is `0` on packaged runtimes.

### D5a. Playback-time credential rejection is a new hook per kind

No daemon-side credential-rejection path exists today: Audiobookshelf
progress-refresh failures are logged and ignored, and neither Emby nor Subsonic
playback or reporting failures distinguish rejection from transient errors, so
there is no existing path to reuse. The implementer builds the hook per kind,
keyed on the existing failure classifications:

- Emby: `EmbyFailureClass::AuthenticationRejected` (401/403) from lookup,
  source preparation, reporting, or WebSocket handling;
- Audiobookshelf: `AudiobookshelfFailureClass::AuthenticationRejected` from
  playback open or progress and reporting;
- Subsonic: `SubsonicError::CredentialRejected` from source preparation,
  reporting, or Cast URL building.

On an explicit rejection the packaged owner reports "the <kind> credential is
no longer valid" (identity fields only, never secrets), keeps every queue
slot, drops that kind's runtime (Emby: stop the WebSocket, clear the Player's
Emby pair, runtime to `None`; Audiobookshelf and Subsonic: clear the Player
context, runtime to `None`), and advances `SetupGeneration` so in-flight work
from the rejected credential cannot mutate the new state. Held slots of that
kind become unplayable until a queue edit brings a valid credential.
Transient failures keep the existing behavior: the credential is preserved
and the failure is reported visibly.

### D6. Subsonic token form

`mbv-subsonic` gets `SubsonicAuth`:

```text
SubsonicAuth::Password(String)                         // per-request salt, as today
SubsonicAuth::Token { token: String, salt: String }    // one fixed pair
```

It has a redacted `Debug`. `auth.rs` builds the `t`/`s` query parameters from
either form. `SubsonicClient` and `stream_url` take `&SubsonicAuth`.
`SubsonicPlayerContext::new` takes a `SubsonicAuth`. The Local Owner keeps
`Password`, and packaged `mbvd` uses `Token`. The Client derives the pair once
for each edit with the existing `auth::salt()` and `auth::token(password,
salt)`. The Subsonic API accepts a replayed pair, and the pair is never written
to disk.

### D7. The Client attaches credentials only to a capable Owner

`RemotePlayer` gets `supports_queue_credentials()`, from `CtrlCompatibility`.
`mbv-client-core` gets `App::queue_credentials_for(&[QueueItem]) ->
Vec<QueueCredential>`. For each Service kind among the items, it reads that
kind's setup and secret from `mbv-config`, with the functions the Client
already uses. A kind with no setup gets no credential, and the Owner's reason
names it.

The credentials go into the `QueueOp` that `queue_op_command`
(`mbv-remote-player`) turns into Replace or Append. They are attached only when
the peer supports the capability. Call sites:
- `replace_queue_on_owner`
- `replace_emby_queue_on_owner`
- `append_on_owner`
- the hand-off Replace in `state/queue_transfer/hand_off.rs`

Take targets the Local Owner, which does not advertise the capability, so it
carries none.

### D8. Emby device identity is mbvd's own

Packaged `mbvd` keeps `device_id()` and `device_name()`. Under the unit's
`User=root`, the id is stable in root's data directory. It sends them with the
GUI's token. Emby then shows `mbvd` as its own session.

The cost: the Devices page entry for the GUI's token shows `mbvd`'s device
name after `mbvd` calls, and the GUI's name after the GUI calls. Only the name
in that admin list changes. Playback and sessions are not affected.

Alternative: send the GUI's device name. Emby would then show two sessions
with the same name. Rejected.

### D9. Values never leave

- `ServiceSecret` and `SubsonicAuth` have redacted `Debug`.
- `QueueCredentials` is never part of `project_queue_state`, the persisted
  queue state, or a broadcast.
- The ctrl parse-failure path, for both roles, logs and echoes only the serde
  error category (`serde_json::Error::classify`), line, and column, and never
  its `Display` text.
- Rejection reasons are built from identity fields only.
- No remaining `mbv_config::load_service_secret` call site in `mbv-daemon` runs
  on `DaemonRole::Packaged` (task 4.4), so a leftover secret file is never read.

### D10. Packaged ApplyServiceSetup is refused

The `ApplyServiceSetup` handler returns `ServiceSetupRejected {
UnsupportedService }` for every kind when the role is Packaged. Local behaviour
does not change. The variant's doc comment, which says "Only packaged Unix ctrl
accepts this command", is corrected.

### D11. mbvd loses its admin actions

`crates/mbvd` removes:
- `Action::ConnectEmby`, `ConnectAbs`, `ConnectSubsonic`, `DisconnectAbs`, and
  `DisconnectSubsonic`;
- `connect_*`, `disconnect_*`, `validate_and_commit_subsonic`,
  `exchange_emby_credentials`, `commit_emby_setup`, and `clear_*_owned_state`;
- the `reconcile` module, the administration lock, and their tests.

The usage text loses the two options, and an old option is reported as an
unknown argument. The `mbv-config` persistence functions stay, because the GUI
Client uses them. Code that only `mbvd` used, and that becomes unused, is
deleted.

### D12. Docs

- A new ADR, "Packaged mbvd takes Service credentials from its queue". It
  amends ADR 0019 for packaged `mbvd`, records the trusted-LAN boundary until
  TLS, and records D8. ADR 0019 gets an amendment banner that links to it.
- `CONTEXT.md`:
  - new `### Queue credential` term under the Service terms;
  - *mbvd*: remove "`mbvd --connect` administers its Services" and say that it
    takes Service credentials from its queue;
  - *Owner admission / Service eligibility*: the packaged credential source;
  - *Service credential*: a Queue credential is held in memory, never in a file.
- New invariant `docs/invariants/39-queue-credentials-stay-in-packaged-memory.md`:
  a Queue credential is never serialized outward or persisted. It states how D9
  upholds that.

### Dependencies

No new or upgraded dependency. `md5` is already a dependency of `mbv-subsonic`.
`serde_json::Error::classify` is in the `serde_json` version that the
workspace already uses.

## Risks / Trade-offs

- [Tokens cross the LAN in clear text] → The trusted LAN is already the control
  boundary of packaged `mbvd`. The ADR records the risk. TLS follows as its own
  change.
- [Current Emby 4.x may treat a shared token unlike the Jellyfin fork code] →
  The user checks this once in a manual live test after implementation. If
  Emby rejects it, D8 is revisited before merge.
- [A GUI sign-out revokes the token that `mbvd` plays with] → The rejection is
  reported per kind (spec *A rejected Service credential is reported clearly*),
  and the next queue edit from a signed-in GUI brings a valid token.
- [A rotated Audiobookshelf key on the same server is a different account] →
  A queue replacement installs the new key. Appends are rejected with a clear
  reason until then.
- [An older GUI cannot play Service items on a new `mbvd`] → It sends no
  credentials, and the rejection names the kind. Upgrade the GUI.
- [A hand-off whose items include a kind the GUI has no setup for is rejected
  as a whole] → The reason names the kind. This matches the existing rule that
  the transport rejections refuse outright and never drop silently.

## Migration Plan

1. Release `mbvd` and the GUI together. A new GUI with an older `mbvd` sends no
   credentials (no capability), and the old `mbvd` uses its stored setup as
   before.
2. On the `mbvd` host, nothing has to be done. The old Service secret files are
   ignored and can be deleted by hand.
3. Rollback: reinstall the older `mbvd`. Its stored setup is still on disk if
   it was not deleted.
