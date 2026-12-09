# Design

## Context

See proposal.md (*Why*). `mbvd-queue-credentials` (commit `5ef18ac38`, shipped
in 0.32.0, not archived) made every Service on packaged `mbvd` come from Queue
credentials. The Emby parts of that work are:

- `mbv-ctrl`: `QueueCredential::Emby { server_url, user_id, token }`
  (`queue_credential.rs`), its fixture rows, and the ctrl-cmd schema.
- `mbv-daemon`:
  - `DaemonStartupContext::new` (`context.rs`) gives the Packaged role no
    runtime at all.
  - `handle_apply_service_setup` (`event_loop/control_events.rs`) refuses
    every kind on Packaged.
  - `service_runtimes.rs` installs and drops the Emby runtime from the held
    credential (`apply_emby_runtime`).
  - `queue_credentials.rs` holds the Emby identity rule and the Emby
    auth-rejection hook.
  - `refresh_emby_secret_if_rotated` (`event_loop/player_events.rs`) returns
    early unless the role is Local.
- `mbvd`: `--connect emby`, the administration lock, `reconcile.rs`, and their
  tests were deleted with the Audiobookshelf and Subsonic admin actions.
- `mbv-client-core`: `queue_credentials_for` (`app/queue_credentials.rs`)
  builds an Emby credential from the GUI's Emby setup.

The split of `reconciliation.rs` into storage readers plus
`install_emby_runtime` / `drop_emby_runtime` stays. The Local role uses it,
and the packaged Emby path reuses it.

## Goals / Non-Goals

**Goals:**

- Packaged `mbvd` behaves for Emby as it did in 0.31.2.
- Audiobookshelf and Subsonic on packaged `mbvd` keep 0.32.0 behaviour.

**Non-Goals:**

- No change to the Local Owner.
- `mbvd --connect abs`, `--connect subsonic`, and both `--disconnect` actions
  do not come back.
- No TLS on ctrl.

## Decisions

### D1. Remove the Emby form of `QueueCredential`

Delete the `Emby` variant, its fixture data in
`UnifiedQueueReplace.WithCredentials.json`, and its schema branch. Bless the
corpus again.

*Alternative:* keep the variant, and have packaged `mbvd` ignore it. That
leaves a dead wire path and a token on the LAN that nothing uses. ADR 0048
already says the GUI and packaged `mbvd` ship together. A 0.32.0 GUI that
sends an Emby credential to the new `mbvd` gets a parse rejection for that
edit. That is acceptable for a version pair that is not supported.

### D2. Packaged startup loads Emby only

`DaemonStartupContext::new` for `DaemonRole::Packaged` builds the Emby owner
context through the same storage reader that `stored_runtimes` uses for
Local. It leaves Audiobookshelf and Subsonic `None`. `start_daemon` then
starts the Emby WebSocket as it does for Local. Missing or unreadable Emby
setup gives no Emby runtime, as in 0.31.2.

### D3. `ApplyServiceSetup` for Emby on packaged

In `handle_apply_service_setup`, the packaged refusal applies only to
Audiobookshelf and Subsonic. Emby goes through the existing
`owner_admin_transport_allowed` check (local Unix socket only for Packaged)
and `reconcile_packaged_emby`, with its revision check and its different-server
purge. This is the same path the Local role uses.

### D4. Emby admission reads the runtime, not the credential set

On packaged `mbvd`, `admission_for` (`control.rs`) sets the Emby capability in
`OwnerServices` from the presence of the Emby runtime. The candidate
credential set feeds only Audiobookshelf and Subsonic. An Emby item with no
Emby runtime is rejected with the existing reason that names Emby.
`UnifiedAdoptQueue` follows the same rule.

### D5. The credential store forgets Emby

- `QueueCredentials`: drop the Emby arms of `identity_matches` and the reason
  builder.
- `prune_credentials_to_queue` and the runtime-follows-credential code in
  `service_runtimes.rs`: drop `apply_emby_runtime` and the Emby arms, so an
  edit, a clear, or a consumption never installs or drops the Emby runtime on
  Packaged.
- The credential-rejection hook: drop the Emby mapping, so an Emby
  authentication failure follows the 0.31.2 path (reported failure, runtime
  kept).

Because Rust match arms must be exhaustive, the D1 deletion makes the
compiler list most of these sites.

### D6. Rotation reread on packaged again

Remove the `DaemonRole::Local` guard in `refresh_emby_secret_if_rotated`, and
restore its doc comment to cover both roles. With `mbvd --connect emby` back,
a failed run picks up a repaired token with no restart.

### D7. Restore `mbvd --connect emby` from `5ef18ac38^`

Bring back from `git show 5ef18ac38^:crates/mbvd/...`, Emby parts only:

- `Action::ConnectEmby` and its parse arm: `--connect` accepts only `emby`,
  and `--disconnect` stays unknown.
- `interactive_terminal`, `prompt`, `prompt_secret`, `administration_lock`,
  `classified_auth_error`, `exchange_emby_credentials`, `commit_emby_setup`,
  `connect_emby`, and the Emby `clear_emby_owned_state` use.
- `reconcile.rs`.
- The matching `DaemonError` variants in `error.rs`.
- The Emby tests in `tests.rs`.
- The usage text line.

Restore only the `Cargo.toml` entries that the restored code uses. From the
removed list, these are the candidates: `mbv-emby`, `mbv-queue`, `mbv-ctrl`,
`nix` (`term`), `serde_json`, and the `mbv-config`/`mbv-net` `test`
dev-dependencies. All are workspace path or workspace-pinned entries, so no
version changes and there is no new dependency.

*Alternative:* `git revert` of `5ef18ac38`. Rejected: it also reverts
Audiobookshelf, Subsonic, and the shared runtime split.

### D7a. connect runs as the daemon's user

`mbvd --connect emby` refuses to run as root. It exits `2` with a usage
message that names `sudo -u mbvd mbvd --connect emby`. It changes no
persisted or active state.

Reason: as root, the command writes root-owned `0600` setup and secret
files. The `mbvd` daemon runs as user `mbvd` (`contrib/mbvd.service`,
state in `/var/lib/mbv`) and cannot read them. After a restart, it
silently has no Emby runtime. Run as the `mbvd` user, the command writes
files the daemon reads, and it reaches the daemon's local socket.

*Alternative:* chown the files after writing. Rejected: it needs root
rights, and it hides the wrong-user run.

### D8. The GUI stops building an Emby credential

`queue_credentials_for` drops the Emby kind. The helper that collects
Service kinds from items skips Emby, and the Emby setup field leaves
`SetupAndSecret`. Its test changes from three credentials to two.

### D9. Decision record

Write a new ADR, *Packaged mbvd keeps its own Emby setup*, that amends ADR
0048 for Emby. Context: a headless `mbvd` must be an Emby device after a
restart with no Client attached. A queue-scoped token cannot give that. Add an
amendment banner to ADR 0048. Update the following:

- `CONTEXT.md`: *mbvd*, *Queue credential*, and *Owner admission / Service
  eligibility*.
- Invariant 39: Emby is no longer a Queue credential, and the Emby secret file
  is read on packaged again.
- `docs/recipes.md` step 7: packaged parity has the Emby reconcile decode in
  `crates/mbvd` again.

## Risks / Trade-offs

- [A 0.32.0 GUI against the new `mbvd` sends an Emby credential that no longer
  parses] → Release the GUI and `mbvd` together (ADR 0048 consequence). The
  rejection is visible and the queue stays unchanged.
- [A host that ran only 0.32.0 has no Emby setup] → The administrator runs
  `mbvd --connect emby` once. A host that ran 0.31.x or earlier still has its
  files, because 0.32.0 left them in place.
- [GUI and `mbvd` on different Emby servers] → Same as 0.31.2: `mbvd` admits
  Emby items against its own server only. No new handling.
- [A host that ran 0.32.0 or an earlier root-run `mbvd` may hold root-owned
  setup files in `/var/lib/mbv`] → systemd `StateDirectory` ownership
  handling is unverified here. The live test checks that the restarted
  daemon holds an Emby runtime. If not, the fix is
  `chown -R mbvd:mbvd /var/lib/mbv` or
  `sudo -u mbvd mbvd --connect emby`.
- [The headless-restart scenario is proven in unit tests only up to the
  startup context and code review of `start_daemon`] → The live test on
  `music.local` (restart, no GUI) is the end-to-end proof.

## Migration Plan

Ship in one release with the GUI. On `music.local`, the existing Emby setup
and secret files load at the first start of the new `mbvd`. To roll back,
install 0.32.0 again.
