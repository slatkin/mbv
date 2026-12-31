//! Why the command dispatcher ignores a command another path owns: each
//! function is one documented no-op, so `dispatch_ctrl_command` stays an
//! exhaustive match over `CtrlCmd` with no wildcard arm.
//!
//! A command whose state lives on the event loop (`CtrlContext` does not carry
//! it) reaches its real handler before this dispatcher, which only names the
//! reason a direct caller gets nothing.

/// Documented no-op: the event loop's owner-action handler takes
/// `RunOwnerAction`.
pub(super) fn log_owner_action_outside_loop() {
    tracing::debug!(name: "daemon.ctrl_owner_action.ignored", target: "daemon", "ignoring RunOwnerAction outside the event-loop owner-action path");
}

/// Documented no-op: the Cast connector lives on the event loop, which
/// `CtrlContext` does not carry.
pub(super) fn log_output_selection_outside_loop() {
    tracing::debug!(name: "daemon.ctrl_select_output.ignored", target: "daemon", "ignoring an output selection outside the event-loop selection path");
}

/// Documented no-op: a route switch hands an active run to another playback
/// host, so it needs the event loop's owner state, which `CtrlContext` does not
/// carry (change `toggle-video-in-window`, design D2).
pub(super) fn log_window_video_route_switch_outside_loop() {
    tracing::debug!(name: "daemon.ctrl_window_video_route_switch.ignored", target: "daemon", "ignoring a window video route switch outside the event-loop hand-off path");
}

/// Documented no-op: a follow report reaches the Owner's follow hook, which
/// the event loop holds and `CtrlContext` does not carry (design D5).
pub(super) fn log_follow_outside_loop() {
    tracing::debug!(name: "daemon.ctrl_follow_remote_owner.ignored", target: "daemon", "ignoring a follow report outside the event-loop follow path");
}

/// Documented no-op: a share request reaches the share registry, which the
/// event loop holds and `CtrlContext` does not carry. The debug line names the
/// track count only: a share URL carries its token (design D7, D8).
pub(super) fn log_share_outside_loop() {
    tracing::debug!(name: "daemon.ctrl_share_filesystem_tracks.ignored", target: "daemon", "ignoring a Filesystem share request outside the event-loop share path");
}

pub(super) fn log_unexpected_hello_after_negotiation() {
    tracing::warn!(
        name: "daemon.ctrl_client_hello.unexpected",
        target: "daemon",
        "unexpected ctrl protocol hello after negotiation"
    );
}
