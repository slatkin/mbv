# Tasks

Each group leaves the workspace building and `make checks` green, unless the
group says otherwise. Follow `docs/recipes.md` *Add a ctrl protocol variant*
for every ctrl site. No new dependency (design *Dependencies*).

## 1. Subsonic token form (design D6)

- [ ] 1.1 In `crates/mbv-subsonic`, add `SubsonicAuth { Password(String), Token { token, salt } }` with a redacted `Debug`. Make `auth.rs` build the `t`/`s` query parameters from either form: `Password` keeps the per-request salt, and `Token` sends the fixed pair. Change `SubsonicClient` and `stream_url` to take `&SubsonicAuth`, and update their callers to `SubsonicAuth::Password`. Verify: one test in `crates/mbv-subsonic/tests/` that a `Token` auth puts exactly the given `t` and `s` in a stream URL; `make test PKG=mbv-subsonic`.
- [ ] 1.2 In `crates/mbv-player` (`sources.rs`), change `SubsonicPlayerContext::new` to take a `SubsonicAuth`, and pass it to `stream_url` in `prepare_subsonic_source`. Update the Local Owner callers (`install_daemon_subsonic_context`, the GUI's in-process uses) to `SubsonicAuth::Password`. Verify: `make checks` and `make test PKG=mbv-player`.

## 2. Ctrl vocabulary and capability (design D1)

- [ ] 2.1 In `crates/mbv-ctrl`, add `ServiceSecret` (a `#[serde(transparent)]` newtype over `String` with a `Debug` that prints `<redacted>`) and `QueueCredential { Emby { server_url, user_id, token }, Audiobookshelf { server_url, api_key }, Subsonic { server_url, username, token, salt } }`, with pinned serde tags and `kind() -> ServiceKind`. Re-export both from `lib.rs`. Verify: one test in `crates/mbv-ctrl/tests/ctrl/wire.rs` that the `Debug` output of each variant holds no secret value.
- [ ] 2.2 Add `credentials: Vec<QueueCredential>` with `#[serde(default, skip_serializing_if = "Vec::is_empty")]` to `CtrlCmd::UnifiedQueueReplace` and `CtrlCmd::UnifiedQueueAppend`. Fill `Vec::new()` at every existing construction site in the workspace. Verify: extend the queue round-trip case in `crates/mbv-ctrl/tests/ctrl/queue.rs` with a credential-bearing Replace; `make checks`.
- [ ] 2.3 Add `CTRL_CAP_QUEUE_CREDENTIALS = "queue-credentials"` in `protocol.rs`, with the doc comment "additive — no protocol-version bump; only packaged `mbvd` advertises it". Add `supports_queue_credentials` in `hello.rs`, the `CtrlCompatibility` field (default `false` in `for_peer`) set in `read_server_hello` (`crates/mbv-remote-player/src/connect/handshake.rs`), and `RemotePlayer::supports_queue_credentials()`. Verify: one case in `crates/mbv-ctrl/tests/ctrl/handshake.rs`.
- [ ] 2.4 Correct the `ApplyServiceSetup` doc comment in `commands.rs` (Local accepts it for Audiobookshelf and Subsonic; packaged `mbvd` refuses every kind), and the comment that says setup values and credentials never cross ctrl (Queue credentials do, on Replace and Append only). Add the credential-bearing Replace and Append fixtures under `protocol/ctrl/v10/`, then bless and regenerate the schemas. Verify: `MBV_PROTOCOL_BLESS=1 cargo nextest run -p mbv-ctrl conformance`, review the diff, then `make test PKG=mbv-ctrl`.

## 3. Value-free parse failures (design D9)

- [ ] 3.1 In `crates/mbv-daemon/src/core_ctrl_spawn.rs`, change the ctrl parse-failure path (`daemon.ctrl_command_parse.failed` and its `CommandRejected` echo) to report only `serde_json::Error::classify()`, line, and column, and never the error's `Display` text. Verify: one test in `crates/mbv-daemon` (contract: a malformed credential payload's value appears in neither the log fields nor the rejection reason; spec *Queue credentials never leave packaged mbvd*).

## 4. Runtimes installed from values (design D5)

- [ ] 4.1 In `crates/mbv-daemon/src/reconciliation.rs`, split `reconcile_packaged_emby`, `reconcile_packaged_audiobookshelf`, and `reconcile_packaged_subsonic` into a storage reader and `install_*_runtime(values, generation)` / `drop_*_runtime`. Emby install builds or retargets the `EmbyClient`, updates the Player's Emby pair, and starts the WebSocket. Emby drop stops the WebSocket, clears the pair, and sets the runtime to `None`. Each install advances `SetupGeneration`. Local `ApplyServiceSetup` keeps its behaviour through the reader plus install. Verify: existing reconciliation tests pass unchanged; `make test PKG=mbv-daemon`.
- [ ] 4.2 Make `DaemonStartupContext::new` (`context.rs`) build no Emby, Audiobookshelf, or Subsonic runtime for `DaemonRole::Packaged`, and make `start_daemon` start the packaged daemon with no Emby WebSocket and no Service player context. Verify: one test that a packaged startup with stored setup and secret files holds no runtime (spec *Packaged daemon starts without a Remote Service*, scenario *Earlier Service setup is on disk*).
- [ ] 4.3 Make the `ApplyServiceSetup` handler (`event_loop/control_events.rs`) return `ServiceSetupRejected { UnsupportedService }` for every kind when the role is Packaged, with no storage read. Replace the packaged reconciliation tests with one test for this rejection, and delete the tests that only covered packaged storage reconciliation. Verify: `make test PKG=mbv-daemon`.

## 5. The packaged credential store and admission (design D2, D3, D4)

- [ ] 5.1 Add a shared server-URL normalizer in `mbv-config` (the `EmbySetup::new` rule) and use it in `EmbySetup::new`. Add `QueueCredentials` in `crates/mbv-daemon` (a map from `ServiceKind` to `QueueCredential`) with `identity_matches` (design D2 table) and a reason builder that uses identity fields only. Add the field to `DaemonPlayerOwner`, empty at start. Verify: one `#[case]` table test of `identity_matches` across the three kinds (match, different server, different user or key).
- [ ] 5.2 In `control/queue_setup.rs` (`prepare_replacement_slots`, `handle_queue_replace`) and the append handler in `control/queue_edit.rs`, implement design D3 steps 2–5. Local rejects non-empty `credentials`. Packaged builds the candidate set, rejects an identity conflict, sets `OwnerServices` from the candidate set in `CtrlContext::admission`, rejects a Service item whose kind has no candidate credential with a reason that names the kind, and on acceptance installs the set and applies runtime install or drop (task 4.1). Verify: daemon tests for the spec scenarios *Replacement from a different account*, *Client sends a refreshed Emby token*, *Second Client uses another Emby server*, *Append without a credential to a queue that has one*, *Older Client sends Subsonic items without credentials*, and *Queue credential reaches a Local daemon*.
- [ ] 5.3 Add the prune step at the point where the packaged event loop broadcasts a changed queue: drop each credential whose kind has no slot left, and drop its runtime. Verify: one test for *Last Emby slot is removed* (credential and Emby runtime dropped).
- [ ] 5.4 Make `UnifiedAdoptQueue` on packaged `mbvd` admit Service items only for kinds the queue holds a credential for. Verify: extend the existing adoption test in `crates/mbv-daemon/src/tests/basic/adoption.rs` with one packaged case.
- [ ] 5.5 Report a Service's explicit credential rejection on packaged `mbvd` as "the <kind> credential is no longer valid", keep the queue, and drop that kind's runtime while keeping its slots. Reuse the existing Audiobookshelf credential-rejection path, and add the same for Emby and Subsonic. Verify: one test for *GUI signs out of Emby during playback*.
- [ ] 5.6 Advertise `CTRL_CAP_QUEUE_CREDENTIALS` in `daemon_hello` (`core_ctrl_spawn.rs`) only for `DaemonRole::Packaged`. Verify: one test that Packaged advertises it and Local does not.
- [ ] 5.7 Add `docs/invariants/39-queue-credentials-stay-in-packaged-memory.md`: why it matters, how design D9 upholds it (redacted `Debug`, never in `project_queue_state` or persisted state or broadcasts, value-free parse failures, identity-only reasons), and where it could still fail. Verify: `make docs-links`.

## 6. mbvd loses its admin actions (design D11)

- [ ] 6.1 In `crates/mbvd/src/main.rs`, remove `Action::ConnectEmby`, `ConnectAbs`, `ConnectSubsonic`, `DisconnectAbs`, and `DisconnectSubsonic`, their parse arms, and the functions `connect_*`, `disconnect_*`, `validate_and_commit_subsonic`, `exchange_emby_credentials`, `commit_emby_setup`, `clear_*_owned_state`, and `classified_subsonic_error`. Remove the `reconcile` module, the administration lock, and their tests. Update the usage text. Delete any code and `mbvd` dependency that becomes unused, and keep the `mbv-config` functions the GUI uses. Verify: one parse test that `--connect emby` is an unknown argument; `make checks` and `make test PKG=mbvd`.
- [ ] 6.2 Update `docs/recipes.md` step 7 (*Packaged `mbvd` parity*): no Service-setup reconcile decode in `crates/mbvd` any more. Verify: `make docs-links`.

## 7. The Client attaches credentials (design D7)

- [ ] 7.1 In `crates/mbv-client-core`, add `App::queue_credentials_for(&[QueueItem]) -> Vec<QueueCredential>`. For each Service kind among the items, it reads the setup and secret with the existing `mbv-config` loaders. Emby gives server URL, user id, and token. Audiobookshelf gives server URL and API key. Subsonic gives server URL, username, and one pair from `auth::salt()` and `auth::token(password, salt)`. A kind with no setup gives nothing. Verify: one test with mocked setups that a mixed item list yields one credential per kind and no Subsonic password.
- [ ] 7.2 Carry the credentials in `QueueOp` through `RemotePlayer::send_queue_op` to `queue_op_command` (`crates/mbv-remote-player/src/queue_op.rs`), and set them on Replace and Append only when `supports_queue_credentials()` is true. Fill them at `replace_queue_on_owner`, `replace_emby_queue_on_owner`, `append_on_owner`, and the hand-off Replace in `state/queue_transfer/hand_off.rs`. Verify: two tests in `crates/mbv-remote-player` (capable peer gets the credentials; incapable peer gets none), and `make checks`.

## 8. Docs and decision record (design D12)

- [ ] 8.1 Write the new ADR in `docs/adr/` (next free number), "Packaged mbvd takes Service credentials from its queue". It covers: Queue credentials in memory for the queue only, one per kind, same-account refresh and different-account rejection, the trusted-LAN boundary until TLS, `mbvd`'s own Emby `DeviceId` with the Devices-page name trade-off, and that the Local Owner keeps its storage. Add an amendment banner to ADR 0019 that links to it. Follow `docs/adr/README.md`. Verify: `make docs-links`.
- [ ] 8.2 Update `CONTEXT.md`: add `### Queue credential` under the Service terms (with an *Avoid* line), rewrite *mbvd* (no `mbvd --connect`; it takes Service credentials from its queue), and update *Owner admission / Service eligibility* and *Service credential* for the packaged source. Verify: `make docs-links`.

## 9. Integration check

- [ ] 9.1 Run `make format`, `make checks`, `make test`, `make docs-links`, and `openspec validate mbvd-queue-credentials`. Fix every failure.

## Workflow follow-up

- Manual live test by the user: play Subsonic, Emby, and Audiobookshelf items from the GUI to `mbvd` on music.local; confirm that current Emby accepts the GUI's token with `mbvd`'s `DeviceId` (design Risks).
- At merge approval: sync the deltas and archive. `mbvd-service-administration` ends with no requirements, so delete that spec and the links to it, update `## Related` in each changed spec, and add `packaged-queue-credentials`.
