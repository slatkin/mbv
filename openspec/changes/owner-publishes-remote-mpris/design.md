# Design

## Context

See proposal.md for the motivation. These facts shape the approach:

- `mbv_desktop::mpris` has two entry points over one polling loop. `start_owner` runs in
  `mbv-owner` and holds `org.mpris.MediaPlayer2.mbv`. `start` runs in the Client, and
  `App::rebind_mpris_to_current_player` re-points it at each change of attachment.
- The Client keeps its link to the local Owner while it controls a remote Player owner
  (`App::suspended_local`). `App::local_owner_link` answers that link in both states, and
  `report_pinned_window` already sends a fact on it.
- `RemotePlayer` gives the Owner side all it needs: `connect_endpoint`, `status_snapshot`,
  `unified_queue_state`, `send_transport`, `is_disconnected`, `disconnect`.
- `mbv-owner` already links `mbv-remote-player` through `mbv-daemon` and `mbv-player`.
- `CtrlClients` counts connections by role for admission (`has_driver`). It decides "last client
  gone" and the release of authority with `connection.is_empty()`, whatever the role.
- `PlayerArtworkHandle::fetch_for_item` fetches and caches art for Emby, Audiobookshelf, and
  Subsonic items with the Player's live Service contexts. MPRIS does not use it: it only looks for
  files that a window cached under the Emby card keys.

## Goals / Non-Goals

**Goals:**

- One publisher process, with one code path for both players.
- The Owner's link has no effect on the followed Player owner's lifetime, admission, or queue.
- The link works with a packaged `mbvd` that predates this change.

**Non-Goals:**

- The Tray keeps its control of local playback only.
- The Owner does not become a Direct remote control Client: it shows, edits, and stores nothing of
  the followed queue.
- The follow is not saved to disk. A window starts the Owner, so the window's own
  `auto_reconnect` restores the target and reports it.

## Decisions

### D1 — The Owner holds its own link

The window sends the endpoint, and the Owner opens a second connection to the device.

- *Relay the device's status through the window (rejected):* it ends with the window, which is the
  defect.
- *Hand the link over when the window closes (rejected):* a crash hands over nothing, and two
  processes must agree on the moment of the change.
- *Move all remote control into the Owner (rejected):* the window needs the device's queue and
  library routing. That is a much larger change with no gain for MPRIS.

### D2 — Two fixed bus names

The local player keeps `org.mpris.MediaPlayer2.mbv`. The followed player uses
`org.mpris.MediaPlayer2.mbv.remote`. The MPRIS Bus Name Policy asks for a dot and a unique
identifier that does not start with a digit, and one Owner runs per user. A fixed name lets a
desktop consumer keep its state across window restarts. One combined player was rejected by the
user: a paused local track must stay reachable while the device plays.

### D3 — The publishing rule

`client_publishes` becomes a pure function in `mpris/rule.rs`:

    remote_publishes(remote: Option<&PlayerStatus>, local: &PlayerStatus) -> bool
      = remote is Some and active, and not (local.active and not local.paused)

`None` means no live link. The polling loop and `NameClaim` already claim and release a name as a
rule turns, so they stay. The loop runs at 500 ms, so the name can follow a change by that time.

### D4 — One entry point in `mbv-desktop`

`start`, `rebind`, `instance_name`, `start_owner`, and the `disconnected` closure are replaced by
one `start_publisher(PublisherConfig)`. The config holds the bus name and four closures: `status`,
`send`, `publish`, and `art`. Nothing re-points a publisher now, so the source needs no mutex. The
two calls in `mbv-owner` differ only in the config. Test builds keep the D-Bus code compiled out.

`art` answers the current item's `Option<PathBuf>`. It replaces the `art_path` lookup function, and
`resolve_art_url` moves its cache-key order into D8's resolver. `tick.rs` calls `art` only while
`status.active && !status.title.is_empty()` (matching `metadata.rs`), so a stopped publisher never
resolves or fetches artwork.

### D5 — The command and its capability

`CtrlCmd::FollowRemoteOwner { endpoint: Option<String> }`, wire tag `FollowRemoteOwner`, gated by
`CTRL_CAP_REMOTE_FOLLOW` (`remote-follow`). The endpoint uses `DaemonEndpoint::Tcp`'s
`tcp://host:port` text form; the Owner accepts only `DaemonEndpoint::Tcp(_)` (matching
`resolve_library_route`, because `DaemonEndpoint::parse` treats any string without `://` —
including `Local`'s display text — as a `Unix` path) and treats everything else as no target.
`mutates_owner_queue` answers `false`, and `requires_owner` answers `OwnerGate::Any`.

The daemon library carries the command but not the link. `LocalOutputHooks` gains
`follow_remote: Box<dyn Fn(Option<String>) + Send>`, which only the Local entry supplies, so `mbvd`
cannot follow anything by construction. The Hello advertises the capability only when the hooks
exist, as `output-devices` does. The event loop takes the command before `dispatch_ctrl_command`,
as it does `ReportPinnedWindow`, and ignores it from a TCP connection. Without that check, a
network peer could make the Owner open connections.

### D6 — When the Client reports

`rebind_mpris_to_current_player` marks every place where the attachment changes. The report
replaces it at `attach_remote_owner`, the reattach in `session/connect.rs`, and `finish_local_mode`.
It is removed from `restart_local_daemon`: a new Owner follows nothing.

- A non-local endpoint reports that endpoint. The same endpoint again is not a change, so the
  Owner keeps its link.
- A return to local playback reports none only when the user left the device. `restore_local_mode`
  takes a new argument, `RemoteExit::Left` or `RemoteExit::Lost`. The three callers in
  `player_event.rs` (daemon shutdown announced, stopped by disconnect, remote disconnected) pass
  `Lost` and report nothing. Every other caller passes `Left`. The argument makes each caller state
  its case, so a new caller cannot get it wrong silently.
- `teardown_inner` reports nothing. That is what keeps the player after the window closes.

### D7 — The follower module in `mbv-owner`

`crates/mbv-owner/src/remote_follow.rs` runs one thread that owns the target and the link:

    idle --endpoint--> connecting --ok--> linked
                        ^   |               |
                        |   +--fail: wait---+--drop: wait
                        +-------------------+
    any state: none -> idle;  other endpoint -> disconnect, connecting

- The hook sends each target into the thread's channel and returns at once, so the daemon loop
  never waits for a connect.
- Retry waits start at 1 second and double to 30 seconds. A successful link resets them. A new
  target interrupts a wait, because the wait is a receive with a timeout on that channel.
- The thread must drain the `PlayerEvent` receiver that `connect_endpoint` returns, or the channel
  grows without limit. It discards the events: `RemotePlayer` keeps status and queue state itself.
- The live `RemotePlayer` sits in a shared `Mutex<Option<RemotePlayer>>`. The publisher's closures
  read it. A disconnected link reads as `None`.
- The retry schedule and the state change are pure functions, so their tests need no socket and no
  sleep.

### D8 — One art resolver for both players

An `ArtResolver` in `mbv-owner` answers the `art` closure of each publisher. It takes the active
`QueueItem`: from the shared queue for the local player (`DaemonArtworkHandle`), and from the
active slot of `unified_queue_state` for the followed player. The status's `art_item_id` is not
sufficient, because it does not say which Service holds the id. A fetch by that id could send an
Audiobookshelf id to the Emby server.

Order for one item:

1. For an Emby item, the file cached under the card key, then under the landscape key. This keeps
   the `queue-playback-panel` rule.
2. Else the file from `PlayerArtworkHandle`. A new `cached_path_for_item` answers the path of the
   entry that `fetch_for_item` reads and writes, so the cache keys stay in one module.
3. Else one fetch on a worker thread. Until it ends, and when it fails, the answer is `None`.

The resolver holds the content id of the item and its answer. A new item clears the answer first,
so old art never shows for a new item. A failed fetch is not repeated until the item changes. The
credentials are the local user's own Service setups. The device receives no request for art.

This also gives art to Audiobookshelf and Subsonic items and to the local player with no window
open. Both came from the same missing fetch, and one resolver is less code than two rules.

### D9 — The follower role

`CTRL_CAP_PLAYBACK_FOLLOWER` (`playback-follower`) in the link's Hello selects
`CtrlConnectionRole::Follower`. `HandshakeRole::Follower` builds the plain Client hello plus this
capability, with the queue-transport capabilities, so all item kinds arrive.

- `restricted_command_rejection` allows `PlayerCmd`, `Stop`, and `PlaybackIntent` for every action
  but `Play`. A `Play` intent starts a run from item ids, so it replaces the queue and stays
  rejected like any other queue edit.
- Admission already lets a non-Client role pass the one-client rule.
- `notify_last_client_gone` and the release of `Ctrl` authority must ignore followers. Today both
  test `connection.is_empty()`. An unchanged test would keep a Stay-alive-off Owner alive for as
  long as another computer follows it.
- The status broadcast runs while a Client *or* a follower is connected. `has_driver` keeps its
  meaning for admission and exit, and the broadcast uses a new `has_status_reader`.
- A Hello that claims `playback-follower` with an admin capability is rejected, like two admin
  capabilities.

An older peer ignores the capability and sees a Client. On an older `mbvd` that has no effect,
because `mbvd` admits every Client and does not exit. On an older per-user Owner with Stay-alive
off, the link is refused while the window holds the place, and the device's player does not show.
An upgrade of that computer corrects it.

### D10 — Documents

ADR 0053 is taken by the open change `gui-settings-window`, so this change adds no ADR. It amends
ADR 0044, whose dependency list for `mbv-owner` changes. `CONTEXT.md` gains the terms *Followed
owner* and *Follower*. Invariants 40 and 41 each state that MPRIS fetches no art, which stops being
true.

## Risks / Trade-offs

- [A device that starts a new playback run between items can report a short stop, and the player
  then leaves and comes back] → The 500 ms poll hides most of these. No delay is added, because a
  delay would also hold a stopped player on the desktop.
- [The device sees two connections from this computer] → The follower role removes the effect on
  admission, exit, and authority.
- [A follow with no end: the window closes and the user never returns to the device] → While the
  device is stopped, nothing shows. The cost is one idle socket, or one connect attempt each
  30 seconds while the device is off. It ends when a Client leaves the device or the Owner exits.
- [An art fetch goes to a server at each uncached track change] → One request per item, with the
  result on disk under a key that the stage art shares.
- [`run.rs`, `core_ctrl_spawn.rs`, `control.rs`, and `ctrl.rs` in `mbv-daemon` are near the
  800-line limit] → The tasks move the admission code and the follower code into child modules.

## Migration Plan

One release. The attach gate pairs a window with an Owner of its own build, so no window meets an
Owner without `remote-follow` in normal use, and the capability covers the rest. No state or
configuration migrates. A revert restores the Client publisher.
