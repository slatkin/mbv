# Proposal

## Why

The state of one Service is spread over five places in the Client core: `App` itself, a `*Runtime`
type, `ServiceSetup`, `AppInit`, and the two construction files. To add or change a Service, an agent
must edit all of them, and `App` now has 190 fields across six Services.

`mbv-config` has the same split. Secret files are keyed by `mbv_queue::ServiceKind`, which has no
OPDS value, so OPDS has a second copy of the secret path, save, load, and clear code.

## What Changes

- **One module for each Service.** `App` holds one field for each of Emby, Audiobookshelf, Subsonic,
  Filesystem, OPDS, and Snapcast. That field holds the Service's setup gate, setup slots, caches,
  worker handles, and adapters. Each module is a concrete type. There is no Service trait (ADR 0018).
- **`ServiceSetup` goes away.** Its 17 fields move to the Service that each one belongs to. The
  shared setup-lifecycle types (`Worker`, `SetupSlot`, `SetupService`, `SetupAttempt`, `SetupStatus`)
  move into `state/services/`.
- **The adapters move to their Service.** The 13 closure fields at the end of `App` and the OPDS
  worker closure become the `adapters` of their Service.
- **The network backdoors go away.** Emby and Snapcast have `*_without_network` copies of their
  setup completion, for tests only. Audiobookshelf has no seam at all: its commit test starts a real
  socket thread and a real catalog request. Adapters replace all three, so a test runs the production
  path and opens no connection.
- **The forwarding methods on the setup gate go away.** Callers use the one gate directly.
- **`App` construction gets smaller.** Each Service module builds itself from the configuration and
  arms its own startup request. `AppInit` loses 13 Service fields and gains one, the Emby client.
- **Secrets are keyed by `mbv_config::Service`.** One set of functions serves all four Remote
  Services that hold a credential. The OPDS copies are deleted. File names, file content, and file
  modes do not change, so a saved credential keeps working.

`App` goes from 190 fields to 129. No behaviour that a user can see changes.

### Not in this change

- No change to the setup attempt semantics or setup drains (already consolidated in
  `collapse-service-setup-lifecycle`).
- No change inside the OPDS reading state (`consolidate-opds-reader-lifecycle`), the Music row model
  (`close-music-model-seam`), the tick order (`unify-tick-drains-gate-sections`), or the GUI bridge
  (`remove-gui-bridge-mirrors`). This change moves those types whole.
- No Feeds module. Feeds has no setup gate, no credential, and no adapter.
- No change to `mbv-daemon` Service contexts, the ctrl protocol, or queue authority.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None. This is a refactor with no change to a requirement, so `.openspec.yaml` sets `skip_specs: true`.
These specs hold the behaviour that must stay the same: `service-management`, `service-enablement`,
`service-independent-startup`, `opds-service`, `subsonic-service`, `audiobookshelf-service-setup`, and
`snapcast-service`.

## Impact

- `crates/mbv-client-core/`: new `app/state/services.rs` with one child module for each Service.
  `state/service_runtime.rs` and `state/service_setup.rs` are deleted. `App`, `AppInit`, and the two
  construction files get smaller. Most other edits are field path renames.
- `crates/mbv-config/`: `credentials.rs` and the lifecycle modules.
- `crates/mbv-queue/`: `ServiceKind::secret_name` is renamed to `key`, because it no longer names a
  secret. Its values do not change; the GUI uses them in saved library icon keys.
- `mbv-client-core`, `mbv-daemon`, `mbvd`, `mbv-emby`, `mbv-audiobookshelf`, `mbv-core`, and
  `mbv-gui` update their secret function callers.
- No new dependency. `mbv-emby` and `mbv-core` lose the `mbv-queue` dev-dependency that only the old
  secret key needed.
- Any future Service gets one place to land: one module, one `App` field, and one line in the
  constructor.
