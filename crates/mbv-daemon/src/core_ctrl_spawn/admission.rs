//! Ctrl admission: what a classified Hello is refused for, and what a
//! restricted role may send once admitted.
//!
//! Split from `core_ctrl_spawn.rs` so the accept path stays under the
//! file-length bound; [`HelloClassification`] stays with the path that
//! classifies it and is read here.

use super::HelloClassification;
use crate::DaemonRole;
use crate::ctrl::{CtrlConnectionRole, CtrlTransport};
use mbv_ctrl::{CtrlCmd, CtrlEvent, PlaybackIntentAction};

/// What `send_admission_refusal` decided about one Hello.
pub(super) enum AdmissionOutcome {
    /// The connection proceeds as a normal (or admin-role) connection.
    Admitted,
    /// The refusal event was sent; the connection ends.
    Refused,
    /// Admitted as the Pin swap's replacement Client: the pending one-shot
    /// token was consumed (design D4). The caller reports the attach to the
    /// loop, which completes the swap.
    AdmittedOpen(String),
}

pub(super) fn send_admission_refusal(
    clients: &crate::ctrl::CtrlClients,
    role: DaemonRole,
    transport: CtrlTransport,
    stay_alive: bool,
    hello: &HelloClassification,
    ev_tx: &crate::ctrl::CtrlSender,
) -> AdmissionOutcome {
    let admin_connection = hello.role != CtrlConnectionRole::Client;
    if role == DaemonRole::Local && clients.shutting_down {
        crate::send_to(
            ev_tx,
            &CtrlEvent::Disconnected {
                reason: mbv_ctrl::DisconnectReason::OwnerShuttingDown,
            },
        );
        return AdmissionOutcome::Refused;
    }
    // One GUI window per Owner (design D16): a second GUI Client's Hello is
    // refused, and the attached window comes forward with the token this
    // launch carried. This covers two launches that raced past the launch
    // check (design D17), so it comes before the exclusive-owner rule that
    // would otherwise refuse the second window with no focus request.
    if transport == CtrlTransport::Local
        && hello.role == CtrlConnectionRole::Client
        && hello.capabilities.single_gui_window.is_supported()
        && clients.focus_gui_window(hello.activation_token.clone(), false)
    {
        crate::send_to(
            ev_tx,
            &CtrlEvent::Disconnected {
                reason: mbv_ctrl::DisconnectReason::GuiWindowAlreadyOpen,
            },
        );
        return AdmissionOutcome::Refused;
    }
    // A Hello carrying the pending one-shot token is the replacement Client
    // the Owner itself started for a Pin swap (design D4): it is admitted
    // despite `ExclusiveOwner`, and the token is spent whatever the
    // admission outcome — a second Hello presenting it finds nothing
    // pending. Under Stay-alive on, or with no Client attached, nothing
    // refuses the replacement, but the swap still completes when it
    // attaches. The token travels only through the child's environment and
    // the local Unix socket.
    if transport == CtrlTransport::Local
        && hello.role == CtrlConnectionRole::Client
        && clients
            .pending_open()
            .take_matching(hello.swap_token.as_deref())
        && let Some(token) = hello.swap_token.as_deref()
    {
        return AdmissionOutcome::AdmittedOpen(token.to_string());
    }
    if role == DaemonRole::Local && !stay_alive && clients.has_driver() && !admin_connection {
        crate::send_to(
            ev_tx,
            &CtrlEvent::Disconnected {
                reason: mbv_ctrl::DisconnectReason::ExclusiveOwner {
                    pid: std::process::id(),
                },
            },
        );
        return AdmissionOutcome::Refused;
    }
    AdmissionOutcome::Admitted
}

/// Refuses an Owner-action Hello that arrived over TCP (spec owner-actions
/// "Over TCP"): the connection closes without a reply, like a failed
/// credential.
pub(super) fn owner_action_refused_over_tcp(
    transport: CtrlTransport,
    role: CtrlConnectionRole,
) -> bool {
    let refused = role == CtrlConnectionRole::OwnerAction && transport == CtrlTransport::Tcp;
    if refused {
        tracing::warn!(name: "daemon.ctrl_client.owner_action_over_tcp", target: "daemon", "ctrl client rejected: owner actions are local-only");
    }
    refused
}

/// Whether a restricted-role connection may send `cmd`; `Some` is the
/// `CommandRejected` reason (design D7: each admin role allows only its own
/// command).
pub(super) fn restricted_command_rejection(
    role: CtrlConnectionRole,
    cmd: &CtrlCmd,
) -> Option<String> {
    match role {
        CtrlConnectionRole::Client => None,
        CtrlConnectionRole::ServiceSetupAdmin
            if matches!(
                cmd,
                CtrlCmd::ApplyServiceSetup { .. } | CtrlCmd::ApplySnapclientSetup { .. }
            ) =>
        {
            // The Snapclient setup reread is a setup-admin command
            // (add-snapcast-service design D12): the same restricted
            // connection carries it, and the client-side capability gate
            // (`snapclient-host`) keeps it off daemons that cannot answer.
            None
        }
        CtrlConnectionRole::ServiceSetupAdmin => {
            Some("service-setup admin connections cannot send other commands".to_string())
        }
        // A launch's window requests ride the owner-action connection
        // (add-gui-inline-video design D17): the launch is not a Client.
        CtrlConnectionRole::OwnerAction
            if matches!(
                cmd,
                CtrlCmd::RunOwnerAction(_) | CtrlCmd::FocusGuiWindow { .. }
            ) =>
        {
            None
        }
        CtrlConnectionRole::OwnerAction => {
            Some("owner action connections cannot send other commands".to_string())
        }
        // A follower drives this Owner's transport through its own player: it
        // may play, pause, step, seek, and stop that run, and it holds no
        // queue of its own, so every queue edit and every lifecycle request
        // stays rejected (design D9). A `Play` intent starts a run from item
        // ids, which replaces the queue, so it is a queue edit whatever it is
        // called.
        CtrlConnectionRole::Follower
            if matches!(cmd, CtrlCmd::PlayerCmd(_) | CtrlCmd::Stop)
                || matches!(
                    cmd,
                    CtrlCmd::PlaybackIntent(intent)
                        if !matches!(intent.action, PlaybackIntentAction::Play { .. })
                ) =>
        {
            None
        }
        CtrlConnectionRole::Follower => {
            Some("playback follower connections can send transport commands only".to_string())
        }
    }
}
