# Proposal

## Why

When a window controls playback on a connected device, only the window publishes that playback on
MPRIS. When the window closes, the device continues to play, but its MPRIS player goes away and
media keys no longer reach it. The local Owner process is the process that stays, and it already
publishes local playback.

## What Changes

- The local Owner process publishes the connected device as a second MPRIS player. The first
  player, for this computer, does not change.
- The window tells the Owner which device it controls. The Owner opens its own link to that device,
  reads its playback state, and sends it media-key commands. The window keeps its own link for
  browse and queue work.
- The device's player shows while the device plays or is paused and this computer is not playing.
  It goes away when playback on the device stops, and it comes back when playback starts again.
  This is the same with the window open or closed.
- The Owner keeps its link when the window closes or crashes. It drops the link when the user
  leaves the device or connects to a different one. It connects again after a lost connection.
- No window publishes MPRIS. The bus name `org.mpris.MediaPlayer2.mbv.instance<pid>` is removed.
- The Owner fetches the cover art of both players itself, so art follows a track change with no
  window open.
- A device does not count the Owner's link as an attached Client. The link never takes the one
  Client place of an Owner with Stay-alive off, and never keeps that Owner alive.

With Stay-alive off, the Owner exits with its window, so both players go away. That does not change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `local-owner-mpris`: the Owner publishes the connected device in place of the Client, the rule
  for when that player shows, the life of the Owner's link, and cover art without a window.
- `ctrl-protocol`: two additive capabilities. One lets a Client tell its local Owner which remote
  Player owner to follow. The other marks the Owner's link to a device as a follower.
- `daemon-lifecycle`: a follower is not a client for admission or for exit with Stay-alive off.

## Impact

- `crates/mbv-desktop` (`mpris`): one publisher for each player, both started by the Owner. The
  Client entry point, its rebind, and the instance name are removed.
- `crates/mbv-owner`: a new module that holds the link to the followed device.
- `crates/mbv-ctrl`, `crates/mbv-remote-player`, `crates/mbv-daemon`: the command, the two
  capabilities, and the follower connection role.
- `crates/mbv-client-core`: the MPRIS start and rebind are removed. The Client reports the device
  at the same places.
- `crates/mbv-player` (`artwork`): the existing fetcher also answers the path of the cached file.
- `protocol/ctrl/v10`: one command fixture, one hello fixture, and the regenerated schemas. The
  protocol version does not change.
- No new or upgraded external dependency. `mbv-owner` gains the in-repository crates
  `mbv-remote-player`, `mbv-queue`, and `mbv-images`, which it already links through `mbv-daemon`
  and `mbv-desktop`; `mbv-desktop` drops its now-unused `mbv-images` dependency.
