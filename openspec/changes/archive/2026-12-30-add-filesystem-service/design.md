# Design

## Context

See proposal.md for the motivation. The specs of this change hold the behaviour. This design names
the code seams and the technical choices.

The parts that exist now:

- The Subsonic Service (`add-subsonic-service`, ADR 0047) gave the Music flow a Service-neutral row
  model (`crates/mbv-music-model`, `MusicLibraryRef { service: ServiceKind, library_id }`), a
  folder-view browse, a `levels` setting, the artist fill from the first five tracks, and per-Service
  aggregation. A Filesystem library uses all of these. Only the data source is new.
- `mbv_queue::ServiceKind` is `Emby | Audiobookshelf | Subsonic`. `mbv_config::Service` is the
  `[services]` flag enum with six kinds (`Emby`, `Audiobookshelf`, `Subsonic`, `Opds`, `Feeds`,
  `Snapcast`).
- A Client sends queue edits straight to the Player owner it targets. `App::queue_op`
  (`crates/mbv-client-core/src/app/dispatch/queue/queue_op.rs`) attaches Queue credentials when the
  owner advertised `queue-credentials`. The cold start of a queue play
  (`dispatch/action.rs`, the `queue_credentials_for` call) and the Queue handoff path
  (`dispatch/session/peer_hand_off.rs`) attach their own. These three sites are where a Client
  changes an edit for a remote owner, so the share step goes there too.
- The per-user Owner process listens on its Unix socket. It binds a TCP control listener only when
  `[daemon.server] tcp_listen` is set (`crates/mbv-daemon/src/run.rs`, `bind_tcp_control`). Nothing
  in mbv serves media today, and `cast-media-dispatch` forbids it.
- Admission is `daemon_admits` and `missing_service_reason`
  (`crates/mbv-daemon/src/control_queue.rs`). Source preparation is `prepare_source` and
  `prepare_cast_source` in `mbv-player` and the daemon's Cast path.
- `mbv-gui` depends on `mbv-desktop`, and `mbv-desktop` owns zbus 6 and tokio for MPRIS and the
  tray (`ksni` 0.4).

## Goals / Non-Goals

**Goals:**

- One new data source behind the existing Music flow. No change to Emby or Subsonic behaviour.
- The share listener can serve nothing but the bytes of tracks that the Owner shared. The code
  structure, not a check at each call, makes any other answer impossible.
- No new async runtime and no second zbus major.

**Non-Goals:**

- No general file server, no WebDAV, no HTTP listing, and no TLS on the share listener. The
  listener is on the LAN address that reaches the target only, and a token is the only key.
- No index, cache database, or file watch.
- No change to the Emby Session output code. Its current rule refuses a non-Emby item.

## Decisions

### D1. The `mbv-filesystem` crate

A new library crate, `crates/mbv-filesystem/`, holds all disk reads. It has no Client, ctrl, or
daemon dependency.

- `list_folder(path) -> Result<Vec<Entry>, FilesystemError>`: one directory read. It skips names
  that start with a dot. It follows symlinks. Folder view reads at most two levels below the library
  root plus one disc level, so it does not recurse and a symlink loop cannot hang it.
- `is_audio(path)`: `lofty::file::FileType::from_path(path).is_some()`. This uses the extension
  only, so a listing reads no file content.
- `read_track(path) -> TrackFacts`: `lofty::read_from_path`, the primary tag (or the first tag)
  for title, artist, album, disc, and track number, and `properties().duration()`. A read failure
  gives the facts of the path (file stem as title, no numbers) and logs one line. It never fails the
  listing.
- `album_cover(album_dir, first_track) -> Option<Cover>`: a file whose stem is `cover`, `folder`,
  or `front` (ASCII case-insensitive) with the extension `jpg`, `jpeg`, or `png`, in that stem order;
  else the embedded picture of the first track, the `CoverFront` picture type first and then the first
  picture. The result is `Cover::File(path)` or `Cover::Embedded(track_path)`. The bytes are read
  only when the image loader asks.
- `music` module: the mapping to neutral Music rows. For **Grouped** view it copies the Subsonic
  shape rules (`crates/mbv-subsonic/src/music.rs`): `levels`, groups that hold no sub-folder are not
  groups, disc sub-folders join their album, order by disc then track, unnumbered tracks after
  numbered ones in file name order. For **Folders** (plain folder) view it also provides
  `folder_entries(root, dir)` (immediate non-hidden sub-folders in name order + immediate audio
  tracks in disc/track/name order, one directory read with no recursion) and
  `folder_tracks(root, dir)` (cycle-safe recursive collection of audio tracks in tree order using a
  canonical-path visited set, for Play/Enqueue/Shuffle on a folder branch).
- `audio_content_type(extension) -> &'static str`: the same table that the Subsonic Cast arm uses
  (`mp3` to `audio/mpeg`, `flac` to `audio/flac`, `ogg` and `opus` to `audio/ogg`, `m4a` and `mp4` to
  `audio/mp4`, `aac` to `audio/aac`, `wav` to `audio/wav`, any other to `audio/mpeg`). The share
  listener and the Cast arm both use it.
- `this_machine() -> MachineId`: the hex MD5 of the text of `/etc/machine-id` followed by the
  constant `mbv-filesystem`. With no `/etc/machine-id`, it uses `/proc/sys/kernel/hostname`. It is an
  app-specific id, so the raw machine id never leaves the machine. MD5 is not a security choice here:
  the value is only a stable label. `md-5` 0.11.0 is already a workspace dependency.
- `FilesystemError` is a custom domain error type: `NotFound`, `PermissionDenied`, `NotADirectory`,
  `Io(io::ErrorKind)`.

Dependency: **`lofty` 0.26.0**, default features (`id3v2_compression_support`). It is the latest
stable release (checked 2026-12-21), and its `rust-version` is 1.89, below the workspace's 1.96.
Alternative considered: `symphonia` probes, which are made for decode and read tags more slowly. A
hand-written ID3 or Vorbis reader would be bespoke code for a solved problem.

Identity: the library id is the folder's absolute path as text, as saved. Group, album, and track
ids are paths relative to the library root, with `/` as the separator. `MusicLibraryRef { service:
ServiceKind::Filesystem, library_id }` names a library, so the Service-qualified keys of D3 of
`add-subsonic-service` keep Filesystem and Subsonic ids apart.

### D2. The Service in configuration

- `mbv_config::Service` gets `Filesystem`, placed after `Subsonic` and before `Opds` in
  `Service::ALL`, so `[services]` writes `filesystem` after `subsonic` and before `opds`.
- `[filesystem]` holds `folders` (array of text) and `revision` (integer, 0 when absent).
  `[filesystem.music]` holds `levels`, `aggregate_libraries`, and `aggregate_name`, read with the
  same helpers as `[subsonic.music]`. `FilesystemSettings { folders, revision, music }` joins the
  config struct. A relative path or a non-text entry is logged by name and skipped.
- Add and Remove each write `folders` and raise `revision` in one save. The save keeps unknown keys,
  as the Subsonic tables do.
- No secret file. Filesystem has no Service credential.

### D3. The Service in the Client core

- `ServiceKind::Filesystem` joins `mbv_queue::ServiceKind`, because Filesystem makes queue items.
  Every exhaustive match names it. No wildcard arm is added (AGENTS.md, *Shared core* 5).
- `App` gets `filesystem_runtime { state, generation, folders: Vec<FolderStatus> }`.
  `FolderStatus { path, readable }`. Startup runs after the first frame on a worker thread: one
  `metadata` call for each folder. The Service state follows the `filesystem-service` spec. A
  `SetupGeneration` guards each completion, as for the other Services.
- Enablement follows `service-enablement`: `App::set_service_enabled(Service::Filesystem, ..)`
  starts or stops the runtime, and then sends `ApplyServiceSetup { kind: Filesystem, revision }` to
  the local Owner, so the Owner closes or keeps its share listeners.
- `should_open_services` counts an enabled Filesystem with one or more folders, as it counts Feeds
  subscriptions.
- Folder add: the Client core asks the GUI shell for a pick (D9). The pick returns a path. The core
  drops a duplicate (exact text after one trailing `/` is trimmed), saves, raises the generation,
  rereads the folder status, and sends `ApplyServiceSetup { kind: Filesystem, revision }`. Remove
  does the same, and the selected tab of a removed folder normalizes to Home.

### D4. Destinations, browse, and artwork

- `TabSelection` already uses `TabSelection::Library { service: ServiceKind, index }` ahead of
  `TabTail { books, feeds }`, so Filesystem joins the tab strip's section list after
  `ServiceKind::Subsonic` (and before OPDS Books and Feeds) with no new `TabSelection` variant. The
  panel key is `LibraryKey::Service { service: Filesystem, kind: Music }`.
  `TabIdentity::ServiceLibrary { kind: Filesystem, library_id }` restores launch state with no new
  shape.
- Aggregation: the per-Service Music destination mapping of `add-subsonic-service` D13 gets a
  Filesystem mapping that reads `[filesystem.music]`. No mapping mixes Services.
- Browse reads run on worker threads in the Client core, like the Subsonic folder calls. Each
  Filesystem destination's list header carries a radio choice (`GuiChoiceFrame`, id `view`) toggling
  between **Folders** (default) and **Grouped** without mutating `[filesystem.music] levels`.
  In **Folders** view, the tree lists each immediate sub-folder of the defined folder (or each added
  folder when aggregated) as a top-level branch (`depth: 0`) plus any loose root audio files, reads
  child folders lazily on expand off the frame path, runs no artist fill, and populates the Hero
  from the selected folder's cover and tracks. In **Grouped** view, the artist fill reads the tags
  of the first five tracks of each album through the same `fetch_bounded` helper and
  `MAX_LEVEL_ALBUM_LISTINGS` bound (6) that the Subsonic fill uses (`app/music/fetch.rs`).
- Refresh drops the held listings of the destination (the shown groups/albums/tracks in **Grouped**
  view, or the root and expanded folders in **Folders** view) and reads them again. It keeps
  painting the held content until the reads replace it.
- Artwork: `ImageSource` (`crates/mbv-images/src/lib.rs`) gets `File { path }` and
  `EmbeddedPicture { track }`. The loader reads the bytes with `std::fs` or `mbv-filesystem` and then
  uses the existing decode and resize path. The cache key is `fs:<absolute path>:<size>`. An album
  with no cover records the miss until its list is reread.
- The list header: the GUI header shows the destination name as text for a Filesystem destination,
  through the same branch that Home uses. No Service mark is added.
- Queue rows: a Filesystem item whose `origin` is `this_machine()` gets its art through the same
  `album_cover` rule. Any other origin gets the media-kind placeholder.
- Find in Library resolves from the item's `library`, its relative path, and the active view: in
  **Folders** view it expands the ancestor folder chain of the track's relative path and selects the
  track's folder and track; in **Grouped** view it uses `levels` (the first path component is the
  group when `levels` has a group level, and the album is the folder that holds the track, or that
  folder's parent for a disc folder) and lands through `GuiLibraryCommand::MusicOpenInView`. An item
  whose origin is not this machine, or whose library is not a readable added folder, takes the
  library-error feedback.

### D5. The queue item

`FilesystemQueueItem` lives in `crates/mbv-queue/src/filesystem.rs`:

```text
FilesystemQueueItem {
    origin: String,        // this_machine() of the machine that holds the file
    library: String,       // absolute folder path, as saved
    path: String,          // track path relative to `library`, `/`-separated
    title, artist, album: String,
    duration_secs: Option<u64>,
    extension: String,     // lower-case file extension, for the content type
    share: Option<FilesystemShare>,
}
FilesystemShare { url: String }   // http://<ip>:<port>/fs/<token>
```

`QueueItem::Filesystem(Box<FilesystemQueueItem>)`, `QueueItemKind::Filesystem`, and
`QueueItemContentId::Filesystem { origin, library, path }` follow. The serde tag is `"Filesystem"`.
The item is audio, is music, requires `ServiceKind::Filesystem`, and keeps no position
(`resume_source` is `Beginning`). `FilesystemShare` has a hand-written `Debug` that prints the host
and port and redacts the token, so a logged queue item never shows a token. The share is part of the
item, so packaged `mbvd` stores it with its queue and can play the item after its own restart while
the origin Owner still runs.

### D6. Where an owner plays from, and admission

One function, `mbv_filesystem::play_target(item, this_machine, folders) -> Option<PlayTarget>`, gives
`PlayTarget::File(abs_path)` when `item.origin == this_machine`, one of `folders` contains the file
(canonical paths, as D7's `resolve` compares them), the file is audio, and it can be read;
`PlayTarget::Url(share.url)` when the item has a share, and `None` otherwise. `folders` is the live
list `ShareRegistry::local_folders()`, which is empty while the Filesystem Service is disabled. The
Owner hands it to the player (`Player::update_filesystem_folders`, on start and on each Filesystem
setup change) and to admission (`DaemonAdmission::local_folders`). A packaged `mbvd` passes an empty
list, so it plays only shared tracks. Every caller uses it:

- `prepare_source` in `mbv-player` gets a Filesystem arm: a file path or the URL, start 0, with
  `credential_in_url: true` for `PlayTarget::Url` so `PreparedSource::has_sensitive_source()`
  suppresses mpv log forwarding while a shared track plays. `None` is a load failure with the item
  name, which follows the existing failed-load path.
- `daemon_admits` gets a Filesystem input: the item is admissible when `play_target` is `Some` and
  the peer negotiated `filesystem-queue`. The boolean parameters already moved to a params struct in
  `add-subsonic-service` D10; the struct gets one more field.
- `missing_service_reason` gives a reason that names Filesystem for an item whose `play_target` is
  `None`, for every owner role. Filesystem needs no Queue credential, so packaged `mbvd` admits a
  shared item with none.
- The Emby Session load (`emby_session/load.rs`) refuses the item through its existing non-Emby arm,
  with the reason text naming Filesystem.
- The Cast arm shares a `File` target, passes a `Url` target through, and reports `None` as
  uncastable (D10).

### D7. The share registry and listener in the Owner

`crates/mbv-daemon/src/filesystem_share.rs` (with children under `filesystem_share/`) holds the
`ShareRegistry`. Only `DaemonRole::Local` constructs it; the packaged role holds `None`, so packaged
`mbvd` has no code path that can share.

- State: `tokens: HashMap<Token, SharedFile { abs_path, library }>`, `by_path: HashMap<PathBuf,
  Token>`, `listeners: HashMap<IpAddr, ShareListener>`, and the folder list with the enabled flag of
  the Filesystem Service. The Local role fills that list and flag from `DaemonStartupContext.config`
  at Owner start, and each `ApplyServiceSetup` replaces them. The Client sends `ApplyServiceSetup`
  only after a setup change, never at attach, so a registry that waited for it would refuse every
  share after an Owner start. The start fill opens no listener.
- `share(tracks, addr: IpAddr) -> Vec<Result<FilesystemShare, ShareRefusal>>`: each track must be
  inside a current folder (`library` is one of the folders and the canonical path of `library/path`
  starts with the canonical folder path, so `..` and symlinks out of the folder are refused), must be
  a regular file that `is_audio` accepts, and must be readable. A path already shared reuses its
  token. A new token is 16 bytes from `rand::rng()` (the thread-local CSPRNG of `rand` 0.10, already
  a workspace dependency), hex encoded. The first share for `addr` binds its listener.
- `ShareListener`: `tiny_http::Server::http((addr, 0))` on its own thread. That thread only receives
  requests and hands each one to its own detached thread, which sends the answer.
  `Request::respond` writes the full body before it returns, so a body on the listener thread would
  block every other request while one player is paused or slow. FFmpeg opens the new connection of a
  seek before it closes the old one, so such a seek would hang. Each request is handled
  by one function that matches exactly `GET` or `HEAD` and the path `/fs/<32 hex>`. Every other
  method or path is 404. At request time the stored path must canonicalize to itself and still be a
  regular audio file, so a file or folder replaced by a symlink after its share answers 404 like an
  unknown token. A known token opens the file at that time, answers `Content-Type` from
  `audio_content_type`, `Accept-Ranges: bytes`, and the body. A `Range` header with one range
  (`bytes=a-b`, `bytes=a-`, `bytes=-n`) answers 206 with `Content-Range`. An unsatisfiable range
  answers 416. A multi-range request is answered as a full 200. The handler never builds a path from
  the request; it only looks up the token.
- `apply(folders, enabled)`: on `ApplyServiceSetup { kind: Filesystem }`, the Owner reads
  `[filesystem]` and the flag, removes the tokens whose library is gone, and, when no folder remains
  or the Service is disabled, removes every token and closes every listener (`Server::unblock`, then
  join the listener thread only). It never joins a thread that sends a body: a paused player can hold
  that write open with no end, and the join would stop the daemon loop. Owner exit drops the
  registry and closes all.
- Logging: a share logs the count and the address, never a token or a URL. A request logs the
  method, the status, and the byte count, never the path. `mbv_core::applog::UrlPath` also redacts
  `/fs/<token>` to `/fs/<redacted>`, so existing `mbv-player` load logs, `mbv-daemon` Cast load
  logs, and `CastLoadedItem` `Debug` output never log a share token.

Dependency: **`tiny_http` 0.12.0**, no features (no TLS). It is the latest stable release (checked
2026-12-21). It is synchronous and thread-based, which fits *Prefer synchronous code* and keeps
tokio out of `mbv-daemon`. It does not do ranges itself; the handler above does. By default
it sends a body of 32768 bytes or more as chunked with no `Content-Length`, so each file answer sets
`with_chunked_threshold(usize::MAX)` and a receiver always learns the size. Alternatives
considered: `axum` or `hyper`, which need tokio in the Owner (against the tokio edge rule); a
hand-written HTTP/1.1 parser on `std::net::TcpListener`, which is bespoke protocol code with more
risk than one small crate.

### D8. The ctrl vocabulary

- `CTRL_CAP_FILESYSTEM_QUEUE = "filesystem-queue"`: static, in `CtrlHello::current()` beside
  `subsonic-queue`. It gates the slot in state and the rejection of a submitted item, as D10 of
  `add-subsonic-service` describes for Subsonic.
- `CTRL_CAP_FILESYSTEM_SHARE = "filesystem-share"`: added to the hello only by the Local role and
  only on a Unix connection. The control plane already knows the transport of each connection
  (`run/control_plane.rs`), so the hello builder takes it.
- `CtrlCmd::ShareFilesystemTracks { op: u64, addr: IpAddr, tracks: Vec<FilesystemTrackRef> }` with
  `FilesystemTrackRef { library, path }`. Answers: `CtrlEvent::FilesystemTracksShared { op, shares:
  Vec<FilesystemShare> }` in request order, or `CtrlEvent::FilesystemShareRejected { op, library,
  path, reason }` for the first refused track, in which case no token of the request is kept. The
  Owner rejects the command on a TCP connection with `CommandRejected`.
- `ApplyServiceSetup` accepts `ServiceKind::Filesystem` on the Owner's Unix socket and calls
  `ShareRegistry::apply`. Packaged `mbvd` rejects it with `UnsupportedService`.
- No `CTRL_PROTOCOL_VERSION` change. The recipe in `docs/recipes.md` (*Add a ctrl protocol
  variant*) lists the sites, and the fixtures under `protocol/ctrl/v10/` are re-blessed.

### D9. The folder picker through the portal

`mbv-desktop` gets `pick_folder(title: &str) -> Result<Option<PathBuf>, PortalError>`. It calls
`org.freedesktop.portal.FileChooser.OpenFile` on `org.freedesktop.portal.Desktop` with an empty
parent window, the title, and the options `directory: true`, `modal: true`, then waits for the
`Response` signal on the returned `org.freedesktop.portal.Request` object. Response 0 gives the
first URI, which is decoded from `file://` with `percent-encoding` (a workspace dependency) to an
absolute path. Response 1 is `Ok(None)` (cancelled). Any other response, or no portal on the bus, is
`Err(PortalError)`, which the GUI shows as the failure toast. It uses the zbus 6 that the
crate already has, with its tokio runtime, on a thread off the frame, and sends the result to the core as
one message. `PortalError` is a custom domain error type.

Why not `ashpd`: the portal call is one method and one signal, so a direct proxy on the zbus that
the crate already has is small and adds no dependency.

### D10. Share before send in the Client

One `App` method, `share_filesystem_items(&mut self, op: &mut QueueOp, link) -> Result<(),
ShareFailure>`, runs at the three sites named in the Context, before the Queue credential step,
when the target link is not the local Owner:

1. Collect the Filesystem items of the Replace or Append whose `origin` is `this_machine()`, also
   those that already carry a share. Return when there are none. An item that came back through Take,
   or that is in a peer's queue, carries an earlier share whose token can be dead and whose address
   can be wrong for this target. The registry reuses the token of a path that is still shared, so
   this mints nothing extra. An item of another origin keeps the share it has.
2. Take the address from the target link: for a TCP endpoint, the IP of the socket's `local_addr()`
   (`mbv-remote-player` exposes `local_ip()` beside `correlation_peer`); for a Unix endpoint, the
   loopback address, because that owner is on this machine but may run as another user.
3. Send `ShareFilesystemTracks` to the local Owner link and wait with the same bound and pump as
   `await_queue_op`.
4. Put each share into its item, in place of any earlier share. On a rejection, a missing `filesystem-share` capability, or a
   timeout, send nothing to the target, flash the failure with the track name, and return.

Cast does not pass here. The Owner's Cast arm uses `play_target`:

- `File(path)`: the Owner shares the track on its own registry with the local IP that routes to the
  receiver. Because `rust_cast` 0.21 keeps its TLS/TCP stream private inside `CastDevice` and
  `CastClient` lives on the `!Send` worker thread, the Owner resolves that local IP from
  `CastOutput.receiver.host` and `port` via an OS route lookup (`UdpSocket::bind` matching the
  address family, `connect((host, port))`, `local_addr().ip()`, cached on `CastOutput` or computed
  on `DaemonLoop` with an injectable test seam).
- `Url(url)`: the track came from another machine (for example, a Client on machine A plays to
  this peer Owner, and this Owner casts). The receiver gets the item's share URL as it is. This
  Owner's registry holds no folder of that machine, so a share here would be refused.
- `None`: the item is uncastable.

`prepare_cast_source` runs on a new thread with an owned `CastResolveContext`
(`cast_resolve.rs`, `spawn_cast_resolve`), and the registry is on the daemon loop. So the share
runs on the loop, before the resolve thread starts, at both sites that build the context:
`dispatch_cast_load` (`cast.rs`) and `spawn_handoff_resolve` (`cast/connect.rs`).
`DaemonOwnerContext` gets the registry (`None` for the packaged role). The share is a
canonical-path check, a stat, and at most one bind, so it is fast enough for the loop. The
`CastResolveContext` gets one field with the result for the item: the share URL, or the refusal.
The Filesystem arm of `prepare_cast_source` only maps that result to a `CastSource` with
`audio_content_type(extension)`, or to `Uncastable`. No registry is shared across threads.

### D11. Play and enqueue from a Filesystem destination

`App::play_music` and `App::enqueue_music` get a Filesystem arm. It lists the target's albums (one
disc level), reads the track facts, builds `QueueItem::Filesystem` values with `origin:
this_machine()` and no share, and submits them through `replace_queue_on_owner` and
`append_on_owner`. The share step of D10 then runs only when the target is not the local Owner. The
library route comes from `resolve_route_for_library` with the folder name.

### D12. Documentation

- `CONTEXT.md`: *Service* lists seven kinds. New terms: *Filesystem Service*, *Filesystem library*,
  and *Shared track* (avoid: local library, local playback, local file, share link). *Owner
  admission* and *Content identity* name the Filesystem rule and identity.
- New ADR 0053, *The Owner serves Filesystem tracks for playback only*: the context (no other host
  holds the file), the decision (on-demand listener, per-address bind, in-memory tokens, bytes of
  shared tracks only), and the rejected options (bytes over ctrl, push a copy, an always-open
  listener, a keyed-hash token that survives a restart).
- `docs/architecture/gui-client.md`: the Filesystem destination and the Settings page.
- `docs/recipes.md`: the "add a Service" sites gain the Filesystem entries where a recipe lists
  Service kinds.

### D13. Order of work and what lands buildable

The tasks run in this order: config, the `mbv-filesystem` crate, the Service kind and the queue item
with ctrl transport, admission and Owner playback, the share registry and listener, the share ctrl
command, the Client Service runtime and Settings page with the portal picker, the Filesystem Music
destination, share before send, Cast, and docs. Adding `ServiceKind::Filesystem` and
`QueueItem::Filesystem` breaks every exhaustive match at once. That task leaves the workspace
unbuildable until the task that fills the arms. The tasks name that pair.

## Risks / Trade-offs

- [A remote owner fails at its next Filesystem track after the origin Owner exits or restarts.]
  → This is the decided behaviour (on demand only, nothing stored). The owner reports the item by
  name through the failed-load path, so it is visible, not silent. With Stay-alive on, the origin
  Owner outlives the window.
- [A host firewall blocks the ephemeral port.] → The fetch fails and the remote owner reports it.
  The design does not open firewall ports. A fixed port would not help a default-deny firewall
  either.
- [The token travels in clear HTTP on the LAN.] → The token opens one file of the user's own music,
  for the life of one Owner run. The same LAN already carries the Cast and ctrl traffic. TLS would
  need a certificate that a Cast receiver trusts, which mbv cannot provide.
- [A stored `mbvd` queue keeps a share URL on that host's disk.] → The token is dead after the
  origin Owner exits, and it names one file. The Owner side keeps tokens only in memory, as the spec
  requires.
- [The local address of the Client's connection may not be reachable from the target, for example
  through NAT.] → The address is the one this machine used to reach the target, so on a LAN it is
  reachable from there. Across NAT, Direct remote control already fails in the same way.
- [Large folders slow the first listing.] → Folder view reads one directory for each level that the
  user opens, and only reads tags of shown albums. There is no full scan.
- [Tag reads of files on a slow mount block a worker.] → Reads are off the frame path with a bound
  on reads in flight. A slow mount shows the held content until the reads end.
- [The portal parent window is empty, so some desktops do not attach the dialog to the mbv window.]
  → The dialog is still modal to the request and works. Exporting a Wayland surface handle
  (`xdg-foreign`) is not available from Blitz today.

## Migration Plan

No migration. An absent `[filesystem]` means no folder, and an absent `filesystem` key in
`[services]` means enabled. Older peers without `filesystem-queue` never get a Filesystem slot.
Rollback is the removal of the `[filesystem]` tables. Earlier binaries ignore them.
