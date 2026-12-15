// Host contract tests for an embedded caller of `mbvd` (`add-android-tv-app`
// design D3 and D5): the startup's external `libmpv` IPC socket reaches the
// daemon Player, and the startup's in-process shutdown trigger stops the daemon
// without POSIX `SIGTERM`.

use super::*;
use std::path::PathBuf;

/// Contract: a startup that names an external `libmpv` IPC socket gives the
/// daemon a Player that runs against that socket instead of starting an `mpv`
/// child, and a startup that names none keeps the child-process host (design
/// D3). The Player reports the socket it drives, so the threading is checked on
/// the real builder instead of on the option alone.
#[test]
fn the_startup_external_mpv_ipc_is_the_socket_the_daemon_player_runs_against() {
    let socket_path = PathBuf::from("/run/user/1000/mbv-mpv.sock");
    let embedded = DaemonStartupContext {
        external_mpv_ipc: Some(socket_path.clone()),
        ..DaemonStartupContext::new(Config::default(), DaemonRole::Packaged)
    };
    let client = EmbyClient::new(embedded.config.clone());
    let (player_tx, _player_rx) = mpsc::channel();
    let player = daemon_player(
        &client,
        false,
        None,
        embedded.external_mpv_ipc.clone(),
        player_tx,
        None,
    );

    assert_eq!(
        player.external_mpv_ipc(),
        Some(socket_path.as_path()),
        "the daemon Player connects to the socket the startup named"
    );

    // The desktop callers pass no socket: the Player keeps its `mpv` child.
    let (player_tx, _player_rx) = mpsc::channel();
    let desktop = daemon_player(&client, false, None, None, player_tx, None);
    assert_eq!(
        desktop.external_mpv_ipc(),
        None,
        "a startup without an external socket keeps the child-process host"
    );
}

/// Contract: the startup's in-process shutdown trigger stops the daemon, with
/// no `SIGTERM` to the process and no process exit (design D5). The trigger
/// reaches the loop through the same merged channel every other event uses, and
/// the loop returns instead of ending the process, so an embedded host can join
/// its daemon thread. A second stop is harmless.
#[test]
fn the_in_process_shutdown_trigger_stops_the_daemon_without_sigterm() {
    let fixture = super::r#loop::test_loop_with_role(DaemonRole::Local);
    let shutdown = DaemonShutdown::new();
    // The daemon's other merged sources stay quiet: the Player and Emby-ws
    // forwarders see closed channels, and the SIGTERM source never fires.
    let (player_tx, player_rx) = mpsc::channel();
    drop(player_tx);
    let (_ws_tx, ws_rx) = mpsc::channel();
    let (_sigterm_tx, sigterm_rx) = mpsc::sync_channel(1);
    forward_merged_event_sources(
        &fixture.event_loop.merged_tx,
        player_rx,
        ws_rx,
        None,
        sigterm_rx,
        Some(shutdown.clone()),
    );

    shutdown.shutdown();
    shutdown.shutdown();

    let super::r#loop::TestLoop {
        mut event_loop,
        merged_rx,
        ..
    } = fixture;
    // Returns once the trigger's request reached the loop. A daemon that ended
    // the process instead would take the test binary with it.
    run_daemon_loop(&mut event_loop, &merged_rx);
}
