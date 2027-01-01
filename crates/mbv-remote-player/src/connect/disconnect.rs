//! What a closed connection means: the reason text the Client surfaces, and
//! the events the read loop reports for it.

use mbv_ctrl::DisconnectReason;
use mbv_ctrl::player::PlayerEvent;

use super::events::RemoteSink;

pub(super) fn apply_disconnected_event(
    reason: DisconnectReason,
    event_tx: &impl RemoteSink,
    notify: bool,
) {
    if !notify {
        return;
    }
    let msg = disconnect_reason_message(reason).to_string();
    match reason {
        DisconnectReason::TakenOverByEmbyRemote => {
            let _ = event_tx.send_player(PlayerEvent::EmbyAuthorityTaken(msg));
        }
        // Handled by the reader thread's end-of-loop logic below
        // (`is_structured_disconnect`), which sends
        // `PlayerEvent::DaemonShutdownAnnounced` once the connection closes.
        DisconnectReason::DaemonShutdown
        | DisconnectReason::ExclusiveOwner { .. }
        | DisconnectReason::OwnerShuttingDown => {}
        // The Owner refuses this second GUI window and closes the connection
        // (design D16): the run ends with no toast and no notification. The
        // window's own quit edge is the GUI Client's (add-gui-inline-video
        // task 11.2), so this read loop reports the refusal and nothing more —
        // and nothing follows it, see `RemoteLine::WindowRefused`.
        DisconnectReason::GuiWindowAlreadyOpen => {
            let _ = event_tx.send_player(PlayerEvent::GuiWindowAlreadyOpen);
        }
    }
}

fn disconnect_reason_message(reason: DisconnectReason) -> &'static str {
    match reason {
        DisconnectReason::TakenOverByEmbyRemote => {
            "Emby remote control took over — returned to local mode"
        }
        DisconnectReason::DaemonShutdown => "the daemon was stopped",
        DisconnectReason::ExclusiveOwner { .. } => "the owner already has a client",
        DisconnectReason::OwnerShuttingDown => "the owner is shutting down",
        DisconnectReason::GuiWindowAlreadyOpen => "another mbv window is already open",
    }
}
