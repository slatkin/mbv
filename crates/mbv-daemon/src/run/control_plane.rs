//! Starts the daemon's local and TCP ctrl listeners and reports readiness.

use super::{
    bind_tcp_control, register_capabilities, serve_tcp_control, spawn_status_broadcast,
    start_local_control_server,
};
use crate::{
    ClientRegistry, DaemonEvent, DaemonHelloCaps, DaemonRole, EmbyOwnerContext,
    OwnerSettingsReader, SharedQueueState,
};
use mbv_emby::EmbyClient;
use mbv_player::Player;
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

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
