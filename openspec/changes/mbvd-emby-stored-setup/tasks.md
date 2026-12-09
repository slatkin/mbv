# Tasks

The units in this change do not need to build one at a time. Group 1 breaks
the build on purpose: removing the Emby variant makes the compiler list each
Emby credential site, and groups 2 and 3 fix them. Every group from 4 on
leaves the workspace building and `make checks` green. Follow `docs/recipes.md`
*Add a ctrl protocol variant* for the ctrl sites. No new dependency (design D7).

## 1. Ctrl vocabulary (design D1)

- [x] 1.1 In `crates/mbv-ctrl/src/queue_credential.rs`, remove `QueueCredential::Emby` and its arm in `kind()`. Update the doc comments that list the three forms. In `crates/mbv-ctrl/tests/ctrl/`, remove the Emby case from the redacted-`Debug` test and from the credential round-trip case in `queue.rs`. Expect: `mbv-ctrl` builds, and dependent crates may not build until groups 2–3.
- [x] 1.2 Remove the Emby credential from `protocol/ctrl/v10/` fixture `UnifiedQueueReplace.WithCredentials.json`. Bless again and regenerate the schema. Verify: `MBV_PROTOCOL_BLESS=1 cargo nextest run -p mbv-ctrl conformance`, review the diff (only the Emby branch leaves), then `make test PKG=mbv-ctrl`.

## 2. Client stops sending Emby (design D8)

- [x] 2.1 In `crates/mbv-client-core/src/app/queue_credentials.rs`, drop Emby from the kind collection and from `SetupAndSecret` loading, and drop the `QueueCredential::Emby` build arm. Update the module doc. In `queue_credentials/tests.rs`, change the mixed-items case to expect one credential for each of Audiobookshelf and Subsonic, and none for Emby (spec *The Client never sends a password*, scenario *Client plays Emby on packaged mbvd*). Fix any Emby credential in `crates/mbv-remote-player/src/connect/tests/queue.rs`. Verify: `make test PKG=mbv-client-core`, `make test PKG=mbv-remote-player`.

## 3. Daemon credential store forgets Emby (design D5)

- [x] 3.1 In `crates/mbv-daemon/src/queue_credentials.rs`, remove the Emby arms of the identity rule and the reason builder, and remove the Emby auth-rejection helper and its callers. In `event_loop/credential_rejection.rs`, drop the Emby mapping so an Emby authentication failure takes the pre-0.32.0 path. Verify: the crate compiles.
- [x] 3.2 In `crates/mbv-daemon/src/event_loop/service_runtimes.rs`, remove `apply_emby_runtime` and every Emby arm, so credential install, replace, and prune never install or drop the Emby runtime. Verify: the crate compiles.
- [x] 3.3 Move the Emby scenarios in `crates/mbv-daemon/src/tests/queue_credentials/` (`edits.rs`, `prune.rs`, `rejection.rs`, `start_after_install.rs`, and `queue_credentials.rs`) to Subsonic or Audiobookshelf where the spec now names them: *Replacement from a different account*, *Client sends a refreshed Subsonic token*, *Second Client uses another Subsonic server*, and *Last Subsonic slot is removed*. Delete each Emby case whose contract no longer exists: the Emby device-identity test, the Emby sign-out rejection, and the start of the Emby runtime from a credential. Do not add a Subsonic duplicate where a Subsonic case already holds the claim. Verify: `make test PKG=mbv-daemon` (the group 4 tests can still be red).

## 4. Packaged Emby from storage (design D2, D3, D4, D6)

- [x] 4.1 In `crates/mbv-daemon/src/context.rs`, make `DaemonStartupContext::new` for `DaemonRole::Packaged` load the Emby owner context with the storage reader that `reconciliation::stored_runtimes` uses, and leave Audiobookshelf and Subsonic `None`. Update the doc comment. Change the packaged startup test in `tests/service_independent.rs` (*Earlier Service setup is on disk*): with stored Emby, Audiobookshelf, and Subsonic setup, the packaged context holds an Emby runtime only (spec scenarios *Stored Emby setup is present at startup* and *Earlier Audiobookshelf or Subsonic setup is on disk*). Verify: `make test PKG=mbv-daemon`.
- [x] 4.2 In `crates/mbv-daemon/src/event_loop/control_events.rs` (`handle_apply_service_setup`), limit the packaged `UnsupportedService` refusal to Audiobookshelf and Subsonic. Packaged Emby goes through `owner_admin_transport_allowed` and `reconcile_packaged_emby`. Replace the packaged every-kind rejection test with two cases in one `#[case]` table: Emby on the local Unix socket is applied, and Subsonic is rejected with `UnsupportedService`. Keep the TCP rejection test. Verify: `make test PKG=mbv-daemon`.
- [x] 4.3 In `crates/mbv-daemon/src/control.rs` (`admission_for`), set the packaged Emby capability from the presence of the Emby runtime, not from the credential set. Apply the same rule to `UnifiedAdoptQueue`. Verify: one daemon test that a packaged owner with an Emby runtime admits an Emby item from an edit with no credential (spec scenario *Packaged mbvd receives an Emby item with stored Emby setup*). Change the existing packaged adoption case in `tests/basic/adoption.rs` if it used an Emby credential; `make test PKG=mbv-daemon`.
- [x] 4.4 In `crates/mbv-daemon/src/event_loop/player_events.rs`, remove the `DaemonRole::Local` guard in `refresh_emby_secret_if_rotated`, and rewrite its doc comment for both roles. Change the test from task 4.4 of `mbvd-queue-credentials` (packaged does not read the Emby secret after a failed run) so that it asserts the packaged reread (spec *Packaged daemon rereads a rotated Emby token*). Keep its Audiobookshelf half unchanged. Verify: `make test PKG=mbv-daemon`.

## 5. Restore `mbvd --connect emby` (design D7)

- [x] 5.1 In `crates/mbvd/src/main.rs`, restore from `git show 5ef18ac38^:crates/mbvd/src/main.rs` the Emby administration only. This is `Action::ConnectEmby`, `parse_connect_action` accepting only `emby`, `select_action`'s connect handling, `interactive_terminal`, `prompt`, `prompt_secret`, `administration_lock`, `classified_auth_error`, `exchange_emby_credentials`, `commit_emby_setup`, and `connect_emby`, plus its dispatch in `run()` and its usage line. Do not restore `--disconnect` or any Audiobookshelf or Subsonic function. Restore `crates/mbvd/src/reconcile.rs` and the `DaemonError` variants in `error.rs` that the restored code uses. Add back to `crates/mbvd/Cargo.toml` only the entries that the restored code needs, from design D7's list. Verify: `make checks PKG=mbvd`.
- [x] 5.2 Restore from `5ef18ac38^:crates/mbvd/src/tests.rs` the Emby connect, parse, and reconcile tests. Change the parse test from `mbvd-queue-credentials` task 6.1 (`--connect emby` is unknown) to assert that `--connect abs` and `--connect subsonic` are unsupported, as one `#[case]` table. Verify: `make test PKG=mbvd`.
- [x] 5.3 In `crates/mbvd/src/main.rs`, make `connect_emby` return a usage error (exit 2) when the effective uid is 0, before any prompt or write; the message names `sudo -u mbvd mbvd --connect emby`. Use the `nix` crate already listed in design D7 (enable only the feature it needs; no new dependency). Verify: one test of the refusal through an injected uid (no real uid dependency in the test); `make checks PKG=mbvd`, `make test PKG=mbvd`.

## 6. Docs (design D9)

- [ ] 6.1 Write a new ADR in `docs/adr/` (next free number), *Packaged mbvd keeps its own Emby setup*, that amends ADR 0048 for Emby only. Follow `docs/adr/README.md`. Add an amendment banner to ADR 0048 that links to it. Verify: `make docs-links`.
- [ ] 6.2 Update `CONTEXT.md` (*mbvd*: `mbvd --connect emby` and stored Emby setup; *Queue credential*: Audiobookshelf and Subsonic only; *Owner admission / Service eligibility*: packaged Emby from stored setup), `docs/invariants/39-queue-credentials-stay-in-packaged-memory.md` (Emby is out of scope; the packaged Emby secret file is read again), and `docs/recipes.md` step 7 (the Emby reconcile decode in `crates/mbvd` is back). Verify: `make docs-links`.

## 7. Integration check

- [ ] 7.1 Run `make format`, `make checks`, `make test`, `make docs-links`, and `openspec validate mbvd-emby-stored-setup`. Fix every failure.

## Workflow follow-up

- Manual live test by the user on `music.local`: (1) run `sudo -u mbvd mbvd --connect emby` once if no Emby setup exists, (2) restart `mbvd` with NO GUI attached and confirm Emby lists it as a device, (3) play Emby, Subsonic, and Audiobookshelf items from the GUI to it.
- At merge approval: archive `mbvd-queue-credentials` first, then this change. This change's deltas are written against the specs after that archive (`packaged-queue-credentials` exists then, and the Emby requirements of `mbvd-service-administration` and *Durable setup revisions and runtime generations have separate roles* are removed then). `mbvd-service-administration` keeps the Emby requirements, so do not delete that spec. Update `## Related` in each changed spec.
