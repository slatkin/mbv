# Invariant 50 — Only a user's leave drops the followed owner

**Scope:** the one command a Client sends about the Player owner of another device that it controls
by [*Direct remote control*](../../CONTEXT.md#direct-remote-control): `CtrlCmd::FollowRemoteOwner`
(`crates/mbv-ctrl`), sent from `App::report_followed_owner`
(`crates/mbv-client-core/src/app/state/shell_writes/playback.rs`), and the link the local Owner
honors it on (`mbv-daemon`'s `follow_remote` hook). Landed by the MPRIS handover to the Owner: two
callers reported a leave on a path where the Client held no attachment at all, and each report
stopped a follow the user never ended.

## The invariant

A Client SHALL report the owner it follows only when that report matches the attachment it holds.
It SHALL name the endpoint of the Player owner of another device it attached to, and SHALL report
none only when the user left that device. A restore or a local play that finds this Client already
local SHALL report nothing, because it held no remote attachment to leave. A lost connection SHALL
report nothing, so the local Owner keeps its link and retries it. Teardown SHALL report nothing.
The local Owner SHALL apply the command from any local ctrl connection, and SHALL ignore it from a
TCP connection.

## Why it matters

The command is not tied to the life of the connection that carries it: the Owner takes it from any
local connection and holds one [*Followed owner*](../../CONTEXT.md#followed-owner) at a time. A report
the Owner never receives leaves its follow as it was, and a report it receives wrongly drops the
link that another path or another window established. Nothing fails loudly in either case: the
second MPRIS name leaves the bus and a desktop widget goes quiet.

`rebind_mpris_to_current_player` marked every attachment change, and a Client could not tell a
restore that left a device from a restore that had nothing to leave. A no-op restore while the
Client was already local, and a confirmed local play that had nothing to prepare, each sent a leave
after a user action that never touched the device.

## How the code upholds it today

- `RemoteExit` (`crates/mbv-client-core/src/app/dispatch/session/switch.rs`) makes every caller
  state its case: `Left` for a user's leave, `Lost` for a connection that dropped, and `Stayed` for
  a Client that was already local and had no attachment to leave.
- `finish_local_mode` is the only place that reports a leave. It sends
  `FollowRemoteOwner { endpoint: None }` for `Left` alone, so `Lost` and `Stayed` report nothing.
- Its three call sites state the case. `restore_local_mode` answers `Stayed` when this Client is
  local with no suspended player, and otherwise passes its caller's exit through.
  `play_pending_local_play` answers `Stayed` when `prepare_local_player` prepared nothing and `Left`
  otherwise. Every other caller of `restore_local_mode` names `Left`; the three in
  `crates/mbv-client-core/src/app/dispatch/session/player_event.rs` (an announced daemon shutdown,
  the stop after a disconnect, and a remote disconnect) name `Lost`.
- The attach side reports the endpoint from `attach_remote_owner`, and again from the reattach in
  `session/connect.rs`, for a non-local endpoint only.
- `report_followed_owner` sends the command on the local Owner link when that link's Hello
  advertises `remote-follow`, and on no other link. A Client keeps no MPRIS of its own, so the
  report is its whole part in what the Owner publishes.
- Guard tests: `a_connect_reports_the_endpoint_on_the_home_link`,
  `a_disconnect_by_the_user_reports_no_followed_owner`, `a_lost_connection_reports_nothing`,
  `a_no_op_restore_reports_nothing`, `a_confirmed_local_play_that_is_already_local_reports_nothing`,
  and `teardown_reports_nothing`, all in `crates/mbv-client-core/src/app/tests/followed_owner.rs`,
  pin the six cases on the existing link stubs.

## Where it still fails

- The report is best-effort. `report_followed_owner` ignores the result of the send, and it sends
  nothing at all when this Client holds no local link, or when the local Owner predates
  `remote-follow`. A user's leave then leaves the old Owner following the device until that Owner
  exits. `restore_local_mode` reaches that state whenever its reconnect to the local Owner fails.
- One Owner follows one endpoint, and the command names no Client. A window that attaches to a
  second device replaces the follow of the first window, and the leave of either window ends it.
  The Owner cannot tell which window a follow belongs to, so two windows that control two devices
  cannot both be published.
- `RemoteExit` is an argument, not a proof. A new caller can pass `Left` on a path that held no
  attachment, and nothing rejects it. The guard tests cover the six known paths and no other.
