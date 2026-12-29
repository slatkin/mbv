---
status: accepted
---

# The Owner Serves Filesystem Tracks for Playback Only

The Owner process on the machine that holds a Filesystem file serves that file
over HTTP to a remote Player owner or a Cast receiver. It serves a track's bytes
for playback. It serves no other file, and it has no other purpose.

## Context

A Filesystem track is a queue item that names a file on one machine. No server
holds a copy of that file, so only the process on that machine can read it.

A queue reaches other processes. Packaged `mbvd` on a second machine admits a
Filesystem track, and a Cast receiver on the LAN asks for the file with one HTTP
`GET`. Neither of them can open a path on the machine that holds the file, and
neither of them holds the file.

Both cases ask the local Owner first. A Client gets a share from its local Owner
before it sends a Filesystem track to another Player owner, and the Cast output
gets one in the Owner process before it gives a receiver a URL.

The Owner needs a small read-only service, and it must not become a file server
for the machine.

## Decision

- **The Owner mints a random token for a track.** A share request names a saved folder
  and the track's path in that folder. For each track it accepts, the Owner mints
  one token of 16 random bytes in hex, which is 32 characters. The share URL is
  `http://<address>:<port>/fs/<token>`, and that URL is the whole authorization.
- **A token lives in memory only.** No configuration, queue, or state file holds
  a token, and a restart mints new ones. The Owner keys the token by the file's
  canonical path, so a second share of one file answers the same URL. No log line
  and no `Debug` form carries a token.
- **The listener opens on demand, on the address the request names.** The Owner
  binds no listener before the first share. The first share for a local address
  binds one listener on that address at a port that the system picks, and every
  later share on that address reuses it. An Owner that plays only files from
  disk binds no port.
- **A request names a token, and the Owner re-checks the path.** The listener
  answers `GET` and `HEAD` on `/fs/<32 hex>` with the file's bytes, its content
  type from the file extension, and one byte range. It answers every other method
  and path with 404. For each request it turns the token into the stored path,
  canonicalizes that path again, and refuses it when the path is now a symlink or
  is no longer a regular audio file. A file that changed after its share answers
  404, and it never answers the bytes of another file.
- **Only a track inside a saved folder is shared.** The folder must be one of the
  Filesystem Service's folders, and the Service must be enabled. The Owner
  canonicalizes the folder and the track's path, and the file must start with the
  folder's canonical path. A path that climbs with `..`, a symlink that points
  out of the folder, a file that is not audio, and a file that does not open are
  each refused with a reason, and no token is minted.
- **One request answers every track or none.** The Owner checks every track of a
  request before it mints the first token, so one refused track leaves no token
  and no listener behind.
- **Only the local Owner serves, and only over its Unix socket.** The Local role
  builds the registry. Packaged `mbvd` holds no registry, so it has no code path
  that can share, and a request on a TCP connection is refused with a reason.
- **A share ends with its folder, the Service, or the process.** A folder that
  leaves the list ends the tokens that came from it. Disabling the Service, or
  removing the last folder, ends every token and closes every listener. Nothing
  is persisted, so no share outlives the process that minted it.
- **The listener serves playback and nothing else.** It answers no directory
  listing, no artwork, no tag, and no file that was not shared. A seek works,
  because a player asks for one byte range.
- **A paused player does not hold the listener.** The listener thread only
  receives. It gives each request to its own thread, so a player that reads its
  answer slowly, or stops reading, does not delay the next request.

## Considered options

- **Send the bytes over the ctrl connection (rejected).** `mpv` and a Cast
  receiver open a URL, and neither can read mbv's ctrl framing. A share URL also
  outlives the one request that asked for it, which a ctrl stream does not.
- **Push a copy of the file to the other owner (rejected).** The copy would
  outlive the playback, nobody would remove it, and mbv would move media that the
  user did not ask it to copy.
- **Keep one listener open for the life of the Owner (rejected).** An Owner that
  plays only files from disk would hold a port on the network, and a firewall
  prompt would arrive with no playback.
- **Use a keyed hash of the path as the token (rejected).** The same path would
  answer the same URL after a restart, so a URL in a stored `mbvd` queue would
  stay valid for good. A random token that only this process holds ends with the
  process.
- **Serve a file by its path, with no token (rejected).** Then any host on the
  LAN could name any file that the user can read. The token limits a listener to
  the tracks that the Owner shared.

## Consequences

- A remote owner plays a Filesystem track only while the Owner that shared it
  runs. After a restart the queue holds dead shares, and the owner reports each
  one by name as a failed load.
- A firewall that denies the ephemeral port fails the fetch. mbv does not open
  firewall ports, and a fixed port would not help a default-deny firewall.
- The token travels in clear HTTP on the LAN. It opens one file of the user's own
  music, for the life of one Owner run, and the same LAN already carries the Cast
  and ctrl traffic. TLS needs a certificate that a Cast receiver trusts, which
  mbv cannot provide.
- The Owner process reads the files and serves them, so a Filesystem track costs
  a read on that machine for each listener that plays it.
- [ADR 0019](0019-player-owners-resolve-service-playback.md) keeps the source
  resolution in the Player owner, and
  [ADR 0030](0030-owner-process-is-the-only-local-player-owner.md) keeps the
  Owner the only local Player owner.
  [ADR 0044](0044-the-owner-runs-from-its-own-program.md) keeps the Owner in its
  own program, so packaged `mbvd` builds no share registry.
  [Owner admission / Service eligibility](../../CONTEXT.md#owner-admission--service-eligibility)
  admits a track by the file on its own machine or by its share URL, the
  [Shared track](../../CONTEXT.md#shared-track) term defines the share, and the
  [Filesystem Service](../../CONTEXT.md#filesystem-service) term defines the
  folders that a share may name.
