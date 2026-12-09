# Invariant 39 — A Queue credential stays in packaged memory

The current-truth specs are
[`ctrl-protocol`](../../openspec/specs/ctrl-protocol/spec.md) and
[`unified-playback-queue`](../../openspec/specs/unified-playback-queue/spec.md);
[ADR 0019](../adr/0019-player-owners-resolve-service-playback.md) holds why each
Player owner resolves its own Service playback.

Emby is out of scope: on packaged `mbvd`, the Emby secret is a stored file that
the daemon reads again, not a Queue credential
([ADR 0049](../adr/0049-packaged-mbvd-keeps-its-own-emby-setup.md)).

**Scope:** every value of a Queue credential on its way through packaged `mbvd`:
the ctrl decode of `CtrlCmd::UnifiedQueueReplace` and
`CtrlCmd::UnifiedQueueAppend` (`crates/mbv-daemon/src/core_ctrl_spawn.rs`), the
credential store and its reasons
(`crates/mbv-daemon/src/queue_credentials.rs`), the install and drop paths
(`crates/mbv-daemon/src/event_loop/service_runtimes.rs`,
`crates/mbv-daemon/src/reconciliation.rs`), the rejection hook
(`crates/mbv-daemon/src/event_loop/credential_rejection.rs`), and every Service
reader of those kinds that used to load a secret from a file
(`audiobookshelf.rs`, `subsonic.rs`, `cast_resolve.rs`, `cast/progress.rs`).

## The invariant

1. A Queue credential lives in the memory of packaged `mbvd` only, for its
   single queue, at most one credential for each Service kind that uses a
   Queue credential (Audiobookshelf and Subsonic). It is never
   written to a file, and it never appears in queue state, a queue broadcast,
   the hello, a persisted state value, a log line, a rejection reason, or error
   text.
2. Every value of a credential is held by a type whose `Debug` form is redacted:
   `mbv_ctrl::ServiceSecret` prints `<redacted>`, and `QueueCredential` and
   `mbv_subsonic::SubsonicAuth` inherit that. A log line or a panic message that
   formats a credential therefore prints no value.
3. A rejection reason is built from identity fields only: the Service kind, the
   server URL, and the user id or user name. An Audiobookshelf reason names the
   server and the kind, because its API key is both the identity and the secret.
4. A ctrl command that fails to parse is logged and rejected with the serde
   error class, line, and column only. The serde `Display` text can quote the
   value it rejected, so no path echoes it.
5. The packaged owner reads no Audiobookshelf or Subsonic setup and no secret
   of those kinds from its storage. Every reader of those kinds takes the
   credential that its runtime install carried. The packaged Emby secret file
   is a stored file: the daemon reads it again at startup and on a
   rotated-token reread
   ([ADR 0049](../adr/0049-packaged-mbvd-keeps-its-own-emby-setup.md)).

## Why it matters

The credential is the Client's, not the daemon's. It crosses a plain-text ctrl
link from the GUI to the `mbvd` host, and it authorizes a real remote account.
Three cheap mistakes leak it:

- `serde_json` names the value it could not parse. One `error = %error` on the
  parse-failure path copies a token into the daemon log, where it stays.
- A `#[derive(Debug)]` on a credential, or a reason built with `format!("{credential:?}")`,
  prints the token into the log of every rejection.
- A persisted or broadcast structure that carries the credential travels to
  every Client that attaches, and to the state file.

The credential also has a second life: packaged `mbvd` used to read Service
secrets from its own files at the point of use. Each of those readers was a
second, silent source of a credential, and one of them healed a live token from
a stale file. The Emby secret is again such a stored file
([ADR 0049](../adr/0049-packaged-mbvd-keeps-its-own-emby-setup.md)). It is not
a Queue credential, so it is out of this invariant's scope.

## How the code upholds it today

- `QueueCredentials` (`crates/mbv-daemon/src/queue_credentials.rs`) holds the
  credentials and no `Debug`, `Serialize`, or `Clone`-to-outside path. It is
  never part of `project_queue_state`, `unified_queue_state_for_peer`,
  `stay_alive_owner_queue_snapshot`, or a persisted value, and no broadcast
  takes it.
- The reasons are `missing_reason` and `identity_conflict_reason` in the same
  module. They print the kind, the normalized server URL, and the user id or
  user name. `ServiceSecret::Debug` prints `<redacted>`, so a reason that
  formats a whole credential still prints no value.
- `CtrlParseFailure` (`core_ctrl_spawn.rs`) reports
  `serde_json::Error::classify`, the line, and the column, and never the
  `Display` text. Guard test:
  `a_malformed_credential_value_reaches_neither_the_log_nor_the_rejection_reason`
  (`core_ctrl_spawn/tests.rs`).
- The runtime installs take plain values, and the runtime carries its secret:
  `AudiobookshelfOwnerContext` holds the API key it was installed with, and
  `SubsonicOwnerContext` holds the `SubsonicAuth`. The readers that used to load
  a Service secret at the point of use take it from the runtime instead:
  `install_daemon_audiobookshelf_context` and
  `spawn_audiobookshelf_progress_refresh` (`audiobookshelf.rs`),
  `install_daemon_subsonic_context` (`subsonic.rs`), the Cast contexts
  `abs_cast_context` and `subsonic_cast_context` (`cast_resolve.rs`), and
  the reporting builders in `cast/progress.rs`.
- `refresh_emby_secret_if_rotated` (`event_loop/player_events.rs`) reads the
  stored Emby secret file again on both roles, at startup and on a
  rotated-token reread. That file read is the stored-setup path of
  [ADR 0049](../adr/0049-packaged-mbvd-keeps-its-own-emby-setup.md), not a
  Queue credential path.
- A packaged startup builds no Audiobookshelf or Subsonic runtime
  (`DaemonStartupContext::new`, `context.rs`), so a leftover secret file of
  those kinds on the host changes no runtime. It builds the Emby runtime from
  the stored Emby setup. The packaged owner refuses `ApplyServiceSetup` for
  Audiobookshelf and Subsonic (`event_loop/control_events.rs`).
- A rejection reports the kind alone: `rejected_credential_report` prints
  "the <kind> credential is no longer valid" and nothing else.
- A rejected Subsonic credential reaches the owner on both routes that report
  one: the Cast builder (`cast/progress.rs`) and the reporter the local run
  builds (`ActiveItemLifecycle::for_item`, `mbv-player/src/reporting.rs`). The
  context `install_daemon_subsonic_context` (`subsonic.rs`) installs carries the
  hook, so a rejection during local playback reaches
  `DaemonEvent::ServiceCredentialRejected` and the packaged owner drops that
  runtime (design D5a). The Local role ignores the event and keeps its storage.

## Where it currently fails / how it could regress

- The plain-text ctrl link is the transport boundary. A Queue credential is in
  clear text on the trusted LAN until ctrl TCP has TLS; the decision record for
  this change records that boundary. Anything that widens ctrl reachability
  widens the leak.
- `Player` and `mbv_player` receive the credentials the daemon installs, and a
  future `Debug` derive on `AudiobookshelfPlayerContext`, `SubsonicPlayerContext`,
  or `SubsonicAuth` would print them. `SubsonicAuth` keeps its hand-written
  redacted `Debug`; a derive there is a leak.
- A new ctrl command that carries a credential, or a new field on an existing
  one, repeats the parse-failure risk. The value-free parse failure belongs to
  the decode path that every command shares, so a new decode site that logs its
  own `serde_json::Error` display text leaks.
- A new Service reader that calls `mbv_config::load_service_secret` on a path
  the packaged role reaches re-opens the file source. The rule is that a
  packaged Audiobookshelf or Subsonic reader takes its credential from its
  runtime; the Emby reader reads the stored secret file
  ([ADR 0049](../adr/0049-packaged-mbvd-keeps-its-own-emby-setup.md)).
- A `SubsonicPlayerContext` built with no rejection hook plays a rejected track
  unreported: only the Cast builder and `install_daemon_subsonic_context` pass
  one. A new construction site that passes `None` re-opens the silent route.
- Queue credentials are compared with `PartialEq` inside the daemon to detect a
  refreshed secret. That comparison is in memory and prints nothing on its own,
  but a test that asserts on a credential value with `assert_eq!` prints the
  redacted form only as long as every secret stays a `ServiceSecret`.
