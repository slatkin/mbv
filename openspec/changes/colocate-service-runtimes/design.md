# Design

## Context

See `proposal.md` for the motivation. Paths below are under `crates/mbv-client-core/src/app/` unless
a path starts with `crates/`. This is the state of the code now:

| Service | `*Runtime` | Direct `App` fields | `ServiceSetup` | Closures on `App` |
| --- | --- | --- | --- | --- |
| Emby | alias of `SetupGate` | 36 | 7 | `emby_setup_test` |
| Audiobookshelf | alias of `SetupGate` | 7 | 9 | `audiobookshelf_setup_test` |
| Subsonic | `gate`, `folders` | `subsonic_music` | 6 | 4 |
| OPDS | `gate`, `kosync`, `worker` | `opds_catalog`, `opds_library` | 6 | 2 |
| Snapcast | `gate`, worker and server state | none | 4 | 3 |

Constraints:

- ADR 0018: each Service is a concrete singleton runtime, and no provider trait hides the
  differences.
- ADR 0042 and ADR 0043: the core names no Client, and `App` fields stay `pub(in crate::app)`. The
  new modules and their fields use the same visibility.
- Invariant 43: each path to Ready runs the one post-Ready step of that Service.
- `handoff_app` builds a parked `App` in shipped builds and uses the same defaults as the test stub.
  Thus the adapters that open no connection must compile in every build, not only under `test`.

## Goals / Non-Goals

**Goals:**

- All state of one Service has one owner, and a new Service adds one `App` field.
- A test replaces a connection, never a production function.
- `mbv-config` has one secret API.

**Non-Goals:**

- No Service trait, no generic `ServiceModule<T>`, and no registry or map of Services.
- No move of the `impl App` files under `dispatch/`. They keep their paths; only the state moves.
- No behaviour fix. D8 names one gap that this change keeps.

## Decisions

### D1. Module layout

`state/services.rs` declares the modules and holds what more than one Service uses:
`StartupRequest`. Its module doc states the rule: all state that one Service owns goes in that
Service's module, and `App` holds one field for it.

```text
state/services.rs
state/services/setup_gate.rs       SetupGate<T>, initial_service_state, startup_disconnect_state
state/services/emby.rs             EmbyService, plus emby/ for its cache types (D3)
state/services/audiobookshelf.rs   AudiobookshelfService
state/services/subsonic.rs         SubsonicService
state/services/subsonic/music_cache.rs   from state/app_struct/subsonic_music.rs
state/services/opds.rs             OpdsService, OpdsConnection
state/services/opds/catalog.rs     from state/opds_catalog.rs
state/services/opds/library.rs     from state/opds_library.rs
state/services/snapcast.rs         SnapcastService
```

The `App` fields are `emby`, `audiobookshelf`, `subsonic`, `opds`, and `snapcast`. Each Service type
has these parts, when the Service needs them:

- `gate: SetupGate<T>`
- `setup: <Service>SetupSlots`, the fields from `ServiceSetup`
- `adapters: <Service>Adapters` (D4)
- its caches, its worker handles, and its socket

Rename rule: a moved field loses its Service prefix and keeps the rest of its name.
`audiobookshelf_browse` becomes `audiobookshelf.browse`, `opds_library` becomes `opds.library`, and
`setup.subsonic_setup_rx` becomes `subsonic.setup.setup_rx`. D3 lists the Emby names.

Two Audiobookshelf slots are not setup slots. `audiobookshelf_catalog_rx` and
`audiobookshelf_mark_rx` become `audiobookshelf.catalog_rx` and `audiobookshelf.mark_rx`.

Alternative considered: a generic `SetupSlots<Form, Completion, ..>`. The slot shape belongs to
`collapse-service-setup-lifecycle`, so this change moves the slots as it finds them.

### D2. One gate, no forwarding methods

`SubsonicRuntime`, `OpdsRuntime`, and `SnapcastRuntime` repeat the gate's methods. All of the repeats
are deleted, and callers write `self.subsonic.gate.accepts(generation)`. The aliases `EmbyRuntime`
and `AudiobookshelfRuntime` are deleted too, so all five Services read the same.

Three methods did more than forward. They are handled as follows:

- **OPDS.** `OpdsRuntime` keeps `kosync` beside the gate, and three methods exist to keep the two in
  step. The gate now commits the whole `OpdsConnection { client, kosync }`, so the KOSync answer
  leaves with the client and no wrapper is necessary. `OpdsService::client()` and
  `OpdsService::kosync_available()` are the reads. This gives the same results as now:
  `cancel_setup` also resets `kosync` today, but its one production caller, `replace_opds_setup`,
  drops the client in the next step.
- **Subsonic.** `SubsonicService::remove_setup` stays. It clears `folders` and then calls the gate.
- **Snapcast.** `SnapcastService::remove_setup` stays. It stops the worker and then calls the gate.

The doc comment on the Subsonic and Snapcast `gate` fields says that a removal goes through the
Service's own `remove_setup`.

### D3. What moves to `EmbyService`

A field moves when only Emby fills it, and it holds what Emby returned, a connection to Emby, or a
request to Emby. These 36 fields move:

| Now on `App` | In `EmbyService` |
| --- | --- |
| `ws_rx`, `ws_send_tx`, `last_keepalive`, `last_capabilities` | same names |
| `libs`, `album_indexes`, `music_levels`, `hidden_libraries`, `library_route_cache` | same names |
| `artist_name_item_ids`, `artist_name_lookups` | same names |
| `pending_emby_auto_reconnect` | `pending_auto_reconnect` |
| `album_tracks_cache`, `album_tracks_loading`, `album_tracks_failed`, `pending_album_track_fetches`, `album_track_fetches_in_flight` | `album_tracks: EmbyAlbumTracks { cache, loading, failed, pending, in_flight }` |
| `series_detail_cache`, `series_detail_loading`, `series_detail_fetches_in_flight`, `series_detail_quiet`, `series_detail_stale`, `series_season_loading`, `series_season_stale`, `pending_series_season_expansions` | `series: EmbySeriesDetails { cache, loading, fetches_in_flight, quiet, stale, season_loading, season_stale, pending_season_expansions }` |
| `tv_upcoming_snapshots`, `tv_upcoming_fetches` | `upcoming: EmbyUpcoming { snapshots, fetches }` |
| `sessions`, `sessions_loading` | `sessions: EmbySessions { list, loading }` |
| `playlists`, `playlists_loading`, `playlists_open`, `playlists_open_items`, `playlists_open_loading`, `playlist_mutations`, `next_playlist_mutation` | `playlists: EmbyPlaylists { list, loading, open, open_items, open_loading, mutations, next_mutation }` |

The five cache groups are types for two reasons. Each group is one unit of work, and a flat
`EmbyService` would hold four `bool` fields, which `clippy::struct_excessive_bools` rejects.

These fields stay on `App`:

- **Shared by Services:** `album_artist_cache`, `album_artist_levels`,
  `pending_level_artist_warmups`, and `level_artist_warmups_in_flight` are keyed by `MusicKey` and hold
  Subsonic rows too. `album_only_music_libraries`, `library_routes`, `home_content`,
  `home_recently_added`, and `images` are also shared.
- **Queue and playback state:** `next_up_item`, `active_route`, and the `direct_remote_*` fields.
- **Navigation and presentation:** the `pending_navigate_*`, `pending_series_*` landing, and
  `pending_track_selection` fields, `tv_workspace_wide`, `library_position_state`, and
  `pending_playback_target_refresh`, which also starts Cast discovery.

### D4. Adapters

An adapter is a boxed closure that a Service calls to leave the process. Each Service has a concrete
`<Service>Adapters` struct with two constructors:

- `live()`: the production closures that `construct.rs` builds now.
- `detached()`: closures that open no connection. It has no `cfg` gate, because `handoff_app` uses it
  in shipped builds. It replaces the per-closure resets in `apply_app_stub_defaults`.

| Service | Adapters |
| --- | --- |
| Emby | `test_setup`; new `open_connection` |
| Audiobookshelf | `test_setup`; new `signal_owner`, `open_socket`, `load_catalog` |
| Subsonic | `signal_owner`, `validate_setup`, `test_setup`, `load_folders` |
| OPDS | `validate_setup`, `test_setup`, `worker` |
| Snapcast | `signal_owner`, `validate_setup`, `test_setup`; new `start_worker` |

The new adapters replace the backdoors:

- **Emby `open_connection`:** `Fn(&EmbyClient) -> Option<EmbyConnection>`. The live closure starts
  the capability request and the websocket, and returns the websocket's two ends. The detached one
  returns `None`. `start_emby_after_ready` loads the subtitle preferences only when it gets a
  connection. The `start_network` parameter and both `*_without_network` functions are deleted.
- **Snapcast `start_worker`:** `Fn(Endpoint, u64, Sender<(u64, SnapcastEvent)>) ->
  Option<SnapcastSender>`, with `mbv_snapcast::start` behind the live closure. The detached one
  returns `None`. The `start_network` parameter and its backdoor are deleted.
- **Audiobookshelf:** `open_socket` has the signature of `mbv_audiobookshelf::socket::start`,
  `load_catalog` has the signature of `start_audiobookshelf_catalog`, and `signal_owner` is
  `Fn(u64) -> Result<(), String>`, as for Subsonic.

What a detached closure answers matters, because a closed channel reads as a stopped worker:

- `validate_setup` and `test_setup` return a receiver whose sender is dropped, as the stub does now.
- `load_folders` and `load_catalog` answer at once with an empty list, under the generation they
  got. A dropped sender here would move a Ready Service to Unavailable at the next drain.
- `signal_owner` returns `Ok(())`. `open_socket` returns a sender and starts no thread.
- The OPDS `worker` stays `spawn_opds_job`, as the stub has now.
  `answer_opds_requests_inline_for_test` replaces it where a test needs the answer.

The Emby and Audiobookshelf submit paths still call `start_setup`, `start_saved_credential_setup`,
and `start_audiobookshelf_setup` directly. Those calls are part of the setup attempt, which
`collapse-service-setup-lifecycle` owns. If that change adds an adapter for them, it belongs in the
Service's `adapters`.

Alternative considered: a trait for each Service with a live and a fake type. The boxed closure is the
pattern in the code now, a test replaces one call without a full fake, and a trait would add a type
parameter or a `dyn` object for no gain.

### D5. Construction

Each Service type has `from_config(&Config) -> Self`. It reads the saved setup and whether the
credential is stored, builds the gate, sets `adapters` to `live()`, and arms its own
`setup.startup_request` under the gate's first generation. `EmbyService::from_config` also takes
`Option<Arc<Mutex<EmbyClient>>>` and copies `music_levels` and `hidden_libraries`.

The conditions stay the same:

- Emby arms a request when a setup is saved and there is no client. It does not look at the
  credential, so its worker reports the missing one.
- Audiobookshelf, Subsonic, and OPDS arm a request when the setup and the credential are both there.
- Snapcast arms nothing. `start_configured_snapcast_worker` reads the saved setup.

`App::build` calls the five constructors after it installs the test state directory guard. Thus a
test construction never looks for a credential in the real state directory.

`AppInit` loses the five runtimes, `ws_rx`, `ws_send_tx`, the three Audiobookshelf socket fields,
`hidden_libraries`, and `music_levels`. It gains `emby_client`. In `construct/remote.rs`,
`StartupPlan`, `RemoteServices`, `remote_services`, and `initialize_service_startup` are deleted. The
call to `open_services_settings` stays where it is, after the auto-reconnect.

The request now arms before the auto-reconnect and not after it. This has no effect: the reconnect
reads neither the request nor the gate generation, and it does not change the configuration. Its
`emby_starting_async` argument stays.

### D6. Secrets keyed by `mbv_config::Service`

`credentials.rs` has one API, and each function takes a `Service`: `service_secret_path`,
`save_service_secret`, `load_service_secret`, `service_secret_saved`, `clear_service_secret`, and
`clear_service_secret_result`. The file is `<state dir>/secrets/<Service::key()>.json`, which gives the
four names in use now.

**The file format stays.** OPDS writes `{"password": ..}` and the others write `{"token": ..}`. One
private function, `secret_field(Service) -> &'static str`, holds that difference. An existing
`opds.json` keeps working, and an older mbv can still read a file that this version writes.
Alternative considered: one field name and a migration. It adds a fallback read forever, to change a
file that nobody reads.

`OpdsSecret`, `opds_secret_path`, `save_opds_secret`, `load_opds_secret`, and
`clear_opds_secret_result` are deleted. The path-injected bodies become
`save_service_secret_at(service, secret, path)` and `clear_service_secret_at(path)`. The error for a
leftover temporary file now names its path; today it says "Emby" for every Service.

`service_lifecycle.rs` gets `service_transaction(service, operation)`, which fixes the configuration
path and the Service's secret path. It replaces `audiobookshelf_transaction` and
`subsonic_transaction`. `save_opds_setup_at` and `remove_opds_setup_at` have no caller that injects a
path, so they fold into `save_opds_setup` and `remove_opds_setup`, which use the same transaction.
Each Service keeps its own section name, keys, required checks, and revision read. The Emby
transaction in `emby_admin.rs` changes only its key.

`impl From<ServiceKind> for Service` is in `mbv-config`, for the one production caller that holds a
`ServiceKind` value: `with_secret` in `queue_credentials.rs`. Every other caller names the `Service`.
Feeds and Snapcast have no credential, so nothing saves one and a load gives `None`. No check guards
this.

`ServiceKind::secret_name` becomes `ServiceKind::key`. The GUI saves these values in `[library_icons]`
keys, so the values do not change.

### D7. Order with the sibling changes

Recommended order: `collapse-service-setup-lifecycle`, then this change, then the others.

- **`collapse-service-setup-lifecycle` first.** It deletes slots and closures that this change would
  otherwise move. If this change lands first instead, nothing here is wrong: that change then edits
  the slots in the Service modules.
- **The setup lifecycle keyed by Service still works.** That change reaches one slot for each Service
  through its key. When the slots move into the Service modules, that lookup becomes one exhaustive
  `match` over the five `App` fields, with no wildcard arm. It is a lookup of a slot type that the
  Services share, not a Service trait.
- **A task names what it moves by owner, not by a fixed list.** "The Subsonic slots" means each
  Subsonic slot that `ServiceSetup` has when the task starts. A slot that the first change already
  deleted needs no work.
- **The other siblings have no code dependency on this change.** They do edit the same lines, so the
  change that lands second rebases. `opds_library.rs` moves as a whole file here, so git follows the
  edits of `consolidate-opds-reader-lifecycle` across the rename.
- **`add-filesystem-service` after this change.** It then adds `state/services/filesystem.rs`,
  `App.filesystem`, and one `from_config` call. It adds one arm to `secret_field` and one to
  `From<ServiceKind>`, and the compiler finds both. Its text says `filesystem_runtime`; that name
  becomes `App.filesystem` at apply time.

### D8. Caches that a replacement does not clear

`clear_emby_memory` does not clear `tv_upcoming_snapshots`, `tv_upcoming_fetches`, `album_indexes`,
`series_detail_quiet`, or the playlist mutations. `clear_audiobookshelf_catalog` does not clear
`audiobookshelf_shelf_cache`. The `service-management` spec says that a replacement or removal clears
the Service's caches. The old rows are keyed by library id, so they show only when the new server
uses the same id.

This change keeps the exact clear lists. A fix changes behaviour, so it needs its own commit and its
own test. After this change the fix is short, because each cache sits beside the others of its
Service.

### D9. Tests

No test is added for a move: the existing tests own the behaviour (invariant 14). Two tests change
what they prove:

- `an_opds_save_keeps_the_password_in_a_0600_secret_file` (`mbv-config`) also asserts the file body,
  `{"password":"opds-pw"}`. It owns the contract that a saved OPDS credential stays readable.
- `a_first_setup_commit_starts_the_socket_under_the_committed_generation` (`mbv-client-core`) keeps
  its assertions and now runs over detached adapters.

The unit tests in `service_runtime.rs` move with the type they test.

## Risks / Trade-offs

- **Large rename.** `libs` alone has about 570 uses in 71 files. → Each task moves one group and
  leaves the core building, so the compiler finds every missed site. Apply this change when no other
  branch has wide edits in `mbv-client-core`.
- **A caller uses `gate.remove_setup()` on Subsonic or Snapcast and skips the extra cleanup.** → The
  doc comment names the right call, and a task checks for the direct call with `rg`.
- **A test depended on a live default.** The stub has live adapters for OPDS validation, Subsonic
  folder loads, the Subsonic Owner signal, and all of Audiobookshelf. → Such a test was racing a real
  thread. It installs its own closure.
- **Longer paths make a file go over 800 lines after `make format`.** `switch.rs` (777),
  `player_event.rs` (774), and `app_stub.rs` (753) are near the limit. → The last group runs the line
  check and splits along a seam.
