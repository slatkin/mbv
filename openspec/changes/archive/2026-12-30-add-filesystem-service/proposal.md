# Proposal

## Why

The user keeps music in plain folders on disk and on mounts. mbv can play music only from a server
(Emby, Audiobookshelf, Subsonic) or a feed. A folder on this machine must be a library that mbv
browses and plays, with the same Music behaviour as an Emby or Subsonic library. Its music must also
play on a remote Player owner (packaged `mbvd` or a peer mbv Owner) and on a Cast receiver, and these
cannot read this machine's disk.

## What Changes

- New: **Filesystem is a Service.** It is a singleton Service beside Emby, Audiobookshelf, Subsonic,
  OPDS, Feeds, and Snapcast. It is always present, like Feeds. It has no server and no Service credential.
  Its setup is a list of folders. Its states are Not configured (no folder), Disabled, Ready (one or
  more folders can be read), and Unavailable (no folder can be read). It has an enabled flag
  `filesystem` in `[services]`.
- New: **each added folder is a Music library destination.** Its Library list header carries a
  view toggle between **Folders** (the default plain folder tree, where each sub-folder in the
  defined folder is a top-level branch expanding lazily to arbitrary depth without artist grouping)
  and **Grouped** (the `levels`-driven Music view, as Subsonic browses a music folder: `levels`
  gives groups and albums, disc sub-folders join their album, and the artist comes from the track
  tags). Several folders aggregate into one destination (each added folder as a top-level branch in
  **Folders** view, or as a group in **Grouped** view). mbv reads the tags and finds the covers
  itself. It keeps no index and does no full scan. Album/folder art is the folder image first, then
  the embedded picture of the first track. Only audio files are tracks. The tabs sit after the
  Subsonic tabs and before OPDS Books and Feeds. The list header shows a text title, because
  Filesystem has no brand mark.
- New: **a Filesystem page under Services in Settings.** It sits between Subsonic and OPDS. It
  shows the folders, each with its state, an Add action that opens the XDG desktop portal folder
  picker, a Remove action for each folder, and the Library layout pick. Filesystem settings are
  `[filesystem]` (`folders`) and `[filesystem.music]` (`levels`, `aggregate_libraries`,
  `aggregate_name`).
- New: **a filesystem queue item kind.** It names its library folder and the track's path relative to
  that folder, and carries display facts. It keeps no resume position and reports no played state.
  It is music, so it is fire-and-forget.
- New: **the Owner process shares filesystem tracks for playback.** A remote Player owner or a Cast
  receiver gets a filesystem track as an HTTP URL that the origin Owner serves. The Owner opens the
  listener on demand, the first time it shares a track, on the local address that reaches that
  remote owner or receiver. It mints a random token for each shared track and keeps the tokens only
  in memory. It serves only the bytes of shared tracks: no listing, no artwork, no tags, no other use.
  It closes the listener when the Owner process exits, when the last folder is removed, or when the
  Service is disabled. After an origin restart, a remote owner's filesystem tracks are unplayable
  items until a Client shares them again.
- New: **a Client shares before it sends.** Before a Client sends filesystem tracks to a remote Player
  owner (Direct remote control, Queue handoff, a Library route), it asks its local Owner to share
  them and sends the shared form. The share request is accepted only on the Owner's Unix socket.
- New: **additive ctrl capabilities.** `filesystem-queue` is a static item-transport capability, like
  `subsonic-queue`. `filesystem-share` is advertised only by the per-user Owner process. There is no
  protocol version bump.
- Changed: **Cast can play filesystem tracks.** The Cast rule "mbv SHALL NOT bind a listening network
  socket to serve media" gets one exception: the Owner process serves shared filesystem tracks. An
  Emby Session output refuses a filesystem item under its current rule, so that rule does not change.
- Changed: **the start rule for the Settings screen.** mbv opens Settings at start only when, in
  addition to the current conditions, the Filesystem Service is disabled or has no folder.
- Vocabulary: `CONTEXT.md` widens *Service* to seven kinds and adds *Filesystem Service*, *Filesystem
  library*, and *Shared track*. A new ADR records that the Owner serves filesystem tracks for
  playback only.

### Not in this change

- No video, audiobook, or other media kind in a Filesystem library. Non-audio files are skipped.
- No tag index, no full scan, no file watch. Refresh rereads the shown folders.
- No Home sections, Search sidebar, Playlists, Favourites, or Latest mode for Filesystem, as Subsonic
  has none.
- No sharing of artwork, tags, or folder listings to any other machine. A Client on another machine
  shows a placeholder for a shared track's art.
- No Filesystem library in packaged `mbvd`, and no `mbvd --connect filesystem`. `mbvd` only plays
  shared tracks.
- No Filesystem library on the Android TV Client.
- No change to the Emby Session output.

## Capabilities

### New Capabilities

- `filesystem-service`: the Filesystem Service: its folders, Service state, enabled flag, folder add
  and remove, the `[filesystem]` tables, and its Settings page.
- `filesystem-music-library`: a Filesystem folder as a Music destination: folder-view shape from
  `levels`, tag reading, artist resolution, artwork, track order, play, enqueue, shuffle, refresh,
  aggregation, Library routes, and tab identity.
- `filesystem-playback`: the filesystem queue item, its admission by each Player owner and output,
  the Shared track, the Owner's share listener and its limits, and the Client's share-before-send
  rule.

### Modified Capabilities

- `cast-media-dispatch`: the no-listening-socket rule gains the shared-filesystem-track exception,
  and filesystem items get their URL from the share.
- `service-enablement`: the enabled-flag key list gains `filesystem`, and a disabled Filesystem
  Service shows no tabs and serves nothing.
- `service-library-config`: `[filesystem]` and `[filesystem.music]` are read and saved, and
  `[library_routes]` names can match a Filesystem folder name.
- `service-browse-dispatch`: a Filesystem library is a browse destination of its own kind, with its
  tab position, refresh, and stale-identity rule.
- `ctrl-protocol`: `filesystem-queue` item transport and the Owner-only `filesystem-share` request.
- `gui-settings-screen`: the sidebar and the Services overview gain the Filesystem page, the page
  carries the folder list and the portal picker, and the start rule counts Filesystem folders.
- `service-independent-startup`: the start rule counts Filesystem folders.
- `item-library-navigation`: a filesystem queue item navigates to its album.

## Impact

- New crate `crates/mbv-filesystem/`: folder-view listing, tag and picture reading, the mapping to
  neutral Music rows, and `FilesystemError`. New dependency `lofty` 0.26.0.
- `crates/mbv-config/`: `[filesystem]`, `[filesystem.music]`, and `Service::Filesystem`.
- `crates/mbv-queue/`: the filesystem item kind and every exhaustive arm that follows.
- `crates/mbv-ctrl/`: the two capabilities, the share request, and its answers.
- `crates/mbv-core/`: `UrlPath` redacts `/fs/<token>` so playback and Cast logs never write a share
  token.
- `crates/mbv-daemon/`: admission, the share registry, and the share listener. New dependency
  `tiny_http` 0.12.0.
- `crates/mbv-player/`: source preparation (path or shared URL) and resume.
- `crates/mbv-cast/`: the filesystem item's URL from the share.
- `crates/mbv-client-core/`: the Filesystem runtime, destinations, the share-before-send step on
  every remote send path, and the Settings state.
- `crates/mbv-desktop/`: the FileChooser portal call through the zbus that the crate already uses.
- `crates/mbv-ui-model/`, `crates/mbv-gui/`, `crates/mbv-images/`: the destination, the Settings page,
  and cover art from disk.
- Docs: `CONTEXT.md`, `docs/architecture/gui-client.md`, and a new ADR.
- No queue authority change and no ctrl protocol version bump.
