//! Starts the daemon's local and TCP ctrl listeners and reports readiness.

use super::spawn_status_broadcast;
use crate::connection_limit::{
    ConnectionLimit, MAX_TCP_CTRL_CONNECTIONS, MAX_TCP_CTRL_CONNECTIONS_PER_PEER,
};
use crate::core::bind_ctrl_listener;
use crate::{
    AcceptedCtrl, ClientRegistry, CtrlTransport, DaemonEvent, DaemonHelloCaps, DaemonRole,
    EmbyOwnerContext, OwnerSettingsReader, SharedQueueState, spawn_ctrl_client,
};
use mbv_emby::{EmbyClient, mbv_direct_tcp_port_command};
use mbv_net::stream::SocketStream;
use mbv_player::Player;
use std::net::TcpListener;
use std::sync::{Arc, Mutex, mpsc};

fn bind_startup_tcp(
    listen: &str,
    direct_commands: &mut Vec<String>,
) -> (Option<TcpListener>, Option<String>) {
    match bind_tcp_control(listen, direct_commands) {
        Ok(listener) => (listener, None),
        Err(error) => {
            tracing::warn!(name: "daemon.ctrl_tcp_bind.failed", target: "daemon", address = %listen, error = %error, "daemon TCP control bind failed");
            (
                None,
                Some(format!("TCP ctrl listener could not bind: {error}")),
            )
        }
    }
}

pub(super) struct ControlPlane<'a> {
    pub role: DaemonRole,
    pub caps: DaemonHelloCaps,
    pub config: &'a mbv_config::Config,
    pub control_credential: Option<&'a String>,
    pub owner_settings: &'a OwnerSettingsReader,
    pub client: &'a Arc<Mutex<EmbyClient>>,
    pub emby_runtime: Option<&'a EmbyOwnerContext>,
    pub audio_only: bool,
    pub player: &'a Player,
    pub merged_tx: &'a std::sync::mpsc::Sender<DaemonEvent>,
    pub ctrl_clients: &'a ClientRegistry,
    pub shared_queue: &'a SharedQueueState,
}

pub(super) fn start_control_plane(plane: &ControlPlane<'_>) -> (Vec<String>, Option<String>) {
    let local_ctrl_ready = start_local_control_server(
        plane.role,
        plane.caps,
        plane.merged_tx,
        plane.ctrl_clients,
        plane.player,
        plane.shared_queue,
        plane.control_credential,
        Arc::clone(plane.owner_settings),
    );
    let mut startup_error =
        (!local_ctrl_ready).then(|| "local ctrl socket could not bind".to_string());
    let mut direct_commands = Vec::new();
    let (tcp_listener, tcp_error) =
        bind_startup_tcp(&plane.config.daemon_server_tcp_listen, &mut direct_commands);
    if startup_error.is_none() {
        startup_error = tcp_error;
    }
    register_capabilities(
        plane.client,
        plane.emby_runtime,
        &direct_commands,
        plane.audio_only,
    );
    serve_tcp_control(
        tcp_listener,
        plane.role,
        plane.caps,
        plane.ctrl_clients,
        plane.merged_tx,
        plane.player,
        plane.shared_queue,
        plane.control_credential,
        Arc::clone(plane.owner_settings),
    );
    spawn_status_broadcast(plane.client, plane.player, plane.ctrl_clients);
    (direct_commands, startup_error)
}

fn start_local_control_server(
    role: DaemonRole,
    caps: crate::DaemonHelloCaps,
    merged_tx: &mpsc::Sender<DaemonEvent>,
    ctrl_clients: &ClientRegistry,
    player: &Player,
    shared_queue: &SharedQueueState,
    control_credential: Option<&String>,
    owner_settings: crate::OwnerSettingsReader,
) -> bool {
    // Bind and start the control socket only once the daemon can immediately
    // accept and speak the protocol, so local clients never connect and hang
    // waiting for the daemon hello.
    let Some(listener) = bind_ctrl_listener() else {
        return false;
    };
    let ctrl_clients = Arc::clone(ctrl_clients);
    let merged_tx2 = merged_tx.clone();
    let player_status = Arc::clone(&player.status);
    let shared_queue = shared_queue.clone();
    let control_credential = control_credential.cloned();
    std::thread::spawn(move || {
        let settings_reader = owner_settings;
        for stream in listener.incoming() {
            let Ok(stream) = stream else { continue };
            spawn_ctrl_client(
                AcceptedCtrl {
                    stream: SocketStream::Unix(stream),
                    transport: CtrlTransport::Local,
                    slot: None,
                },
                merged_tx2.clone(),
                Arc::clone(&ctrl_clients),
                control_credential.clone(),
                Arc::clone(&player_status),
                shared_queue.clone(),
                caps,
                role,
                Arc::clone(&settings_reader),
            );
        }
    });
    true
}

fn bind_tcp_control(
    listen: &str,
    direct_commands: &mut Vec<String>,
) -> Result<Option<TcpListener>, std::io::Error> {
    if listen.trim().is_empty() {
        return Ok(None);
    }
    let listener = TcpListener::bind(listen.trim())?;
    let port = listener.local_addr().map_or(0, |addr| addr.port());
    if port > 0 {
        direct_commands.push(mbv_direct_tcp_port_command(port));
        tracing::info!(name: "daemon.ctrl_tcp_listen.started", target: "daemon", address = %listener.local_addr().map_or_else(|_| listen.to_string(), |addr| addr.to_string()), "daemon TCP control listening");
    }
    Ok(Some(listener))
}

fn register_capabilities(
    client: &Arc<Mutex<EmbyClient>>,
    emby_runtime: Option<&EmbyOwnerContext>,
    direct_commands: &[String],
    audio_only: bool,
) {
    // Register capabilities off the startup path so it doesn't block on the
    // Emby HTTP round trip.
    if emby_runtime.is_some() {
        let client = client.lock().unwrap().clone();
        let direct_commands = direct_commands.to_vec();
        std::thread::spawn(move || {
            client.register_capabilities_with_options(&direct_commands, audio_only);
        });
    }
}

fn serve_tcp_control(
    listener: Option<TcpListener>,
    role: DaemonRole,
    caps: crate::DaemonHelloCaps,
    ctrl_clients: &ClientRegistry,
    merged_tx: &mpsc::Sender<DaemonEvent>,
    player: &Player,
    shared_queue: &SharedQueueState,
    control_credential: Option<&String>,
    owner_settings: crate::OwnerSettingsReader,
) {
    if let Some(listener) = listener {
        let ctrl_clients = Arc::clone(ctrl_clients);
        let merged_tx2 = merged_tx.clone();
        let player_status = Arc::clone(&player.status);
        let shared_queue = shared_queue.clone();
        let control_credential = control_credential.cloned();
        let limit =
            ConnectionLimit::new(MAX_TCP_CTRL_CONNECTIONS, MAX_TCP_CTRL_CONNECTIONS_PER_PEER);
        std::thread::spawn(move || {
            let settings_reader = owner_settings;
            for stream in listener.incoming() {
                let Ok(stream) = stream else { continue };
                // A peer address is what the per-peer cap counts, so a stream
                // that cannot name its peer takes no slot.
                let Ok(peer) = stream.peer_addr() else {
                    tracing::warn!(name: "daemon.ctrl_tcp_client.refused_no_peer", target: "daemon", "ctrl TCP client refused: no peer address");
                    continue;
                };
                let Some(slot) = limit.try_acquire(peer.ip()) else {
                    // Dropping the stream closes it.
                    tracing::warn!(name: "daemon.ctrl_tcp_client.refused_at_limit", target: "daemon", peer = %peer, max = MAX_TCP_CTRL_CONNECTIONS, per_peer = MAX_TCP_CTRL_CONNECTIONS_PER_PEER, "ctrl TCP client refused: connection limit reached");
                    continue;
                };
                spawn_ctrl_client(
                    AcceptedCtrl {
                        stream: SocketStream::Tcp(stream),
                        transport: CtrlTransport::Tcp,
                        slot: Some(slot),
                    },
                    merged_tx2.clone(),
                    Arc::clone(&ctrl_clients),
                    control_credential.clone(),
                    Arc::clone(&player_status),
                    shared_queue.clone(),
                    caps,
                    role,
                    Arc::clone(&settings_reader),
                );
            }
        });
    }
}
