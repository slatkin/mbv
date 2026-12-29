use super::*;
use crate::window_video::WindowVideoCoreOutcome;

fn clients() -> CtrlClients {
    let (tx, _rx) = mpsc::channel();
    CtrlClients::new(
        tx,
        Arc::new(AttachedClientsCell::default()),
        Arc::new(crate::PendingOpenToken::default()),
    )
}

/// Attaches one connection of `role` on `transport`.
fn connect_as(
    clients: &mut CtrlClients,
    transport: CtrlTransport,
    role: CtrlConnectionRole,
) -> CtrlClientId {
    let (tx, _rx) = mpsc::channel();
    clients.connect_with_role(
        tx,
        transport,
        false,
        false,
        PeerHelloCapabilities::default(),
        role,
    )
}

/// Attaches one plain Client on `transport`.
fn connect_plain_client(clients: &mut CtrlClients, transport: CtrlTransport) -> CtrlClientId {
    connect_as(clients, transport, CtrlConnectionRole::Client)
}

/// Attaches one follower on `transport`: the link the followed Owner's publisher
/// opens (design D9 of `owner-publishes-remote-mpris`).
fn connect_follower(clients: &mut CtrlClients, transport: CtrlTransport) -> CtrlClientId {
    connect_as(clients, transport, CtrlConnectionRole::Follower)
}

/// A registry and the receiver of the events it sends the daemon loop, so a
/// test reads what the loop would.
fn clients_with_loop_events() -> (CtrlClients, mpsc::Receiver<crate::DaemonEvent>) {
    let (tx, events) = mpsc::channel();
    let clients = CtrlClients::new(
        tx,
        Arc::new(AttachedClientsCell::default()),
        Arc::new(crate::PendingOpenToken::default()),
    );
    (clients, events)
}

/// Contract: spec owner-actions "An Owner action request is not a
/// Client" / design D7 — the two admin roles keep the admin registry
/// rules: never a driver, never the authority holder.
#[test]
fn non_client_roles_are_never_drivers_or_authority_holders() {
    let mut clients = clients();
    let (tx, _rx) = mpsc::channel();
    clients.connect_with_role(
        tx,
        CtrlTransport::Local,
        false,
        false,
        PeerHelloCapabilities::default(),
        CtrlConnectionRole::OwnerAction,
    );
    let (tx, _rx) = mpsc::channel();
    clients.connect_with_role(
        tx,
        CtrlTransport::Local,
        false,
        false,
        PeerHelloCapabilities::default(),
        CtrlConnectionRole::ServiceSetupAdmin,
    );

    assert!(!clients.has_driver());
    assert_eq!(clients.authority, AuthorityHolder::None);
}

/// Contract: owner-publishes-remote-mpris design D9 — the last Client's exit is
/// reported while a follower stays, so a Stay-alive-off Owner never outlives its
/// Client because another computer follows it. The follower keeps the status
/// broadcast and holds no `Ctrl` authority.
#[test]
fn the_last_clients_exit_is_reported_while_a_follower_stays() {
    let (mut clients, events) = clients_with_loop_events();
    let client = connect_plain_client(&mut clients, CtrlTransport::Local);
    connect_follower(&mut clients, CtrlTransport::Tcp);
    assert_eq!(clients.authority, AuthorityHolder::Ctrl);

    clients.remove(client);

    assert!(matches!(
        events.try_recv(),
        Ok(crate::DaemonEvent::LastClientGone)
    ));
    assert_eq!(clients.authority, AuthorityHolder::None);
    assert!(!clients.has_driver());
    assert!(
        clients.has_status_reader(),
        "the follower still reads the status broadcast"
    );
}

/// Contract: owner-publishes-remote-mpris design D9 — a follower never takes the
/// one Client place. The admission rule asks `has_driver`, so a Client that
/// attaches after a follower is still admitted.
#[test]
fn a_follower_never_takes_the_one_client_place() {
    let mut clients = clients();
    connect_follower(&mut clients, CtrlTransport::Tcp);

    assert!(!clients.has_driver());
    assert!(!clients.held_client);
    assert_eq!(clients.authority, AuthorityHolder::None);

    connect_plain_client(&mut clients, CtrlTransport::Local);

    assert!(clients.has_driver());
}

/// Contract: local-daemon-tray "The Tray offers a Show/Hide item" — a GUI
/// window that reports pinned sets the pinned-surface fact.
#[test]
fn a_reported_pinned_window_sets_the_pinned_surface_fact() {
    let mut clients = clients();
    let window = connect_pinned_window(&mut clients);
    clients.set_pinned_window_reported(window, true, false);

    assert_eq!(
        clients.attached_clients.pinned_surface(),
        PinnedSurfaceState::WindowShown
    );
}

/// Contract: local-daemon-tray "The Tray offers a Show/Hide item" — the label
/// follows the window's reported hidden state: a hidden window reads `Show`
/// and a shown window reads `Hide`, and each report updates the shared state.
#[test]
fn the_pinned_surface_state_follows_the_window_report() {
    let mut clients = clients();
    let window = connect_pinned_window(&mut clients);
    clients.set_pinned_window_reported(window, true, true);
    assert_eq!(
        clients.attached_clients.pinned_surface(),
        PinnedSurfaceState::WindowHidden
    );

    clients.set_pinned_window_reported(window, true, false);
    assert_eq!(
        clients.attached_clients.pinned_surface(),
        PinnedSurfaceState::WindowShown
    );
}

/// Contract: local-daemon-tray "The Tray offers a Show/Hide item" — the hidden
/// state ends with the window. A later pinned window attaches shown, even when
/// the window that left was hidden.
#[test]
fn a_new_pinned_window_attaches_shown_after_a_hidden_one_leaves() {
    let mut clients = clients();
    let hidden_window = connect_pinned_window(&mut clients);
    clients.set_pinned_window_reported(hidden_window, true, true);
    clients.remove(hidden_window);
    assert_eq!(
        clients.attached_clients.pinned_surface(),
        PinnedSurfaceState::None
    );

    let next_window = connect_pinned_window(&mut clients);
    clients.set_pinned_window_reported(next_window, true, false);
    assert_eq!(
        clients.attached_clients.pinned_surface(),
        PinnedSurfaceState::WindowShown
    );
}

/// Contract: spec pin-swap "The Tray offers Open while no Client is
/// attached" — a local Client with no pinned surface reports `Unpinned`,
/// while an Owner-action-role connection alone reports `None`.
#[test]
fn unpinned_local_clients_report_unpinned_and_owner_action_roles_report_none() {
    let mut registry = clients();
    connect_plain_client(&mut registry, CtrlTransport::Local);
    assert_eq!(registry.attached_clients.load(), AttachedClients::Unpinned);

    let mut admin_only = clients();
    let (tx, _rx) = mpsc::channel();
    admin_only.connect_with_role(
        tx,
        CtrlTransport::Local,
        false,
        false,
        PeerHelloCapabilities::default(),
        CtrlConnectionRole::OwnerAction,
    );
    assert_eq!(admin_only.attached_clients.load(), AttachedClients::None);
}

/// Contract: TCP connections never count as attached local Clients (design
/// D1).
#[test]
fn tcp_clients_never_count_as_attached() {
    let mut clients = clients();
    connect_plain_client(&mut clients, CtrlTransport::Tcp);

    assert_eq!(clients.attached_clients.load(), AttachedClients::None);
}

fn connect_pinned_window(clients: &mut CtrlClients) -> CtrlClientId {
    let (tx, _rx) = mpsc::channel();
    clients.connect_with_role(
        tx,
        CtrlTransport::Local,
        false,
        false,
        PeerHelloCapabilities {
            pinned_window: PinnedWindow::Supported,
            ..PeerHelloCapabilities::default()
        },
        CtrlConnectionRole::Client,
    )
}

/// Contract: add-gui-pin-window D12 — the toggle reaches the newest pinned
/// GUI window, so the newer of two pinned windows wins.
#[test]
fn the_toggle_reaches_the_newest_pinned_window() {
    let mut clients = clients();
    let window = connect_pinned_window(&mut clients);
    clients.set_pinned_window_reported(window, true, false);
    assert_eq!(clients.newest_pinned_surface(), Some(window));

    let newer_window = connect_pinned_window(&mut clients);
    clients.set_pinned_window_reported(newer_window, true, false);
    assert_eq!(clients.newest_pinned_surface(), Some(newer_window));
}

/// Contract: add-gui-pin-window design D13 — a GUI window that reports pinned
/// makes the attached state `Pinned`, so the Tray labels Unpin, and its
/// unpinned report returns the state to `Unpinned`.
#[test]
fn a_reported_pinned_window_sets_the_attached_state_to_pinned() {
    let mut clients = clients();
    let window = connect_pinned_window(&mut clients);
    assert_eq!(clients.attached_clients.load(), AttachedClients::Unpinned);

    clients.set_pinned_window_reported(window, true, false);
    assert_eq!(clients.attached_clients.load(), AttachedClients::Pinned);

    clients.set_pinned_window_reported(window, false, false);
    assert_eq!(clients.attached_clients.load(), AttachedClients::Unpinned);
}

/// Contract: spec pin-swap "The Tray offers Open while no Client is
/// attached" — the attached state is `Pinned` while a pinned GUI window is
/// attached, and it returns to `None` when the window leaves (the Open item
/// shows only for `None`).
#[test]
fn pinned_state_clears_when_the_pinned_window_leaves() {
    let mut clients = clients();
    let window = connect_pinned_window(&mut clients);
    clients.set_pinned_window_reported(window, true, false);
    assert_eq!(clients.attached_clients.load(), AttachedClients::Pinned);

    clients.remove(window);

    assert_eq!(clients.attached_clients.load(), AttachedClients::None);
}

/// Connects one local Client that advertised `window-video-route`, returning its
/// id and the receiver of the events the Owner sends it.
fn connect_route_host(clients: &mut CtrlClients) -> (CtrlClientId, mpsc::Receiver<CtrlOutbound>) {
    let (tx, rx) = mpsc::channel();
    let id = clients.connect_with_role(
        tx,
        CtrlTransport::Local,
        false,
        false,
        PeerHelloCapabilities {
            window_video_route: crate::ctrl::Capability::Supported,
            ..PeerHelloCapabilities::default()
        },
        CtrlConnectionRole::Client,
    );
    (id, rx)
}

/// Connects one peer that advertised `window-video-route` on `transport` in
/// `role`, returning its id. The receiver goes with it, so the connection takes
/// no event.
fn connect_route_peer(
    clients: &mut CtrlClients,
    transport: CtrlTransport,
    role: CtrlConnectionRole,
) -> CtrlClientId {
    let (tx, _rx) = mpsc::channel();
    clients.connect_with_role(
        tx,
        transport,
        false,
        false,
        PeerHelloCapabilities {
            window_video_route: Capability::Supported,
            ..PeerHelloCapabilities::default()
        },
        role,
    )
}

/// The next event the Owner sent one connection.
fn next_event(rx: &mpsc::Receiver<CtrlOutbound>) -> CtrlEvent {
    match rx.try_recv().expect("the Owner sent an event") {
        CtrlOutbound::Event(json) => serde_json::from_str(&json).unwrap(),
        CtrlOutbound::Flush(_) => panic!("expected a control event"),
    }
}

/// Contract: add-gui-inline-video design D6 — a route ends with its holder's
/// connection, so an offer followed by that connection's close leaves no route.
#[test]
fn an_offer_then_a_disconnect_leaves_no_route() {
    let mut clients = clients();
    let (host, _rx) = connect_route_host(&mut clients);
    clients.set_window_video_route(host);
    assert!(clients.window_video_route.is_some());

    clients.remove(host);

    assert!(clients.window_video_route.is_none());
}

/// Contract: add-gui-inline-video design D6 — the latest offer replaces the
/// holder, so only the second window receives the core request.
#[test]
fn a_second_offer_replaces_the_first_holder() {
    let mut clients = clients();
    let (first, first_rx) = connect_route_host(&mut clients);
    let (second, second_rx) = connect_route_host(&mut clients);
    clients.set_window_video_route(first);

    clients.set_window_video_route(second);

    let route = clients
        .window_video_route
        .clone()
        .expect("the second offer holds the route");
    let wait = route
        .request_core("/run/mpv.sock".to_string(), vec!["--idle=yes".to_string()])
        .expect("the holder receives the core request");
    assert!(matches!(
        next_event(&second_rx),
        CtrlEvent::WindowVideoCoreRequest { run, .. } if run == wait.run()
    ));
    assert!(
        first_rx.try_recv().is_err(),
        "the replaced holder receives nothing"
    );
}

/// Contract: add-gui-inline-video design D5 — the holder's own re-offer (the
/// Client re-evaluates it on a setting toggle or a reconnect) changes nothing,
/// so a start already waiting on the route still receives its reply.
#[test]
fn a_repeated_offer_from_the_holder_keeps_the_waiting_start() {
    let mut clients = clients();
    let (host, _rx) = connect_route_host(&mut clients);
    clients.set_window_video_route(host);
    let route = clients
        .window_video_route
        .clone()
        .expect("the offer holds the route");
    let wait = route
        .request_core("/run/mpv.sock".to_string(), Vec::new())
        .expect("the holder receives the core request");
    let run = wait.run();
    let replies = wait.replies();

    clients.set_window_video_route(host);

    clients.complete_window_video_core(host, run, WindowVideoCoreOutcome::Ready);
    assert_eq!(
        replies
            .recv()
            .expect("the start receives the reply")
            .outcome,
        WindowVideoCoreOutcome::Ready
    );
}

/// Contract: add-gui-inline-video design D5, D6 — another window's offer
/// replaces the holder and fails the previous route's waiting start, so a run
/// never starts on a core nobody is hosting.
#[test]
fn another_windows_offer_fails_the_previous_waiting_start() {
    let mut clients = clients();
    let (first, _first_rx) = connect_route_host(&mut clients);
    let (second, _second_rx) = connect_route_host(&mut clients);
    clients.set_window_video_route(first);
    let route = clients
        .window_video_route
        .clone()
        .expect("the offer holds the route");
    let wait = route
        .request_core("/run/mpv.sock".to_string(), Vec::new())
        .expect("the holder receives the core request");

    clients.set_window_video_route(second);

    assert!(
        wait.replies().recv().is_err(),
        "the replaced route drops its waiting start"
    );
}

/// Contract: add-gui-inline-video design D3 — the run number belongs to the
/// Owner, not to one route value, so a route installed after a withdraw never
/// reuses a spent number: the reply to the abandoned run cannot answer the new
/// route's start, which would connect a socket nobody serves.
#[test]
fn a_late_reply_for_an_abandoned_run_never_answers_the_new_route() {
    let mut clients = clients();
    let (host, _rx) = connect_route_host(&mut clients);
    clients.set_window_video_route(host);
    let abandoned = clients
        .window_video_route
        .clone()
        .expect("the offer holds the route")
        .request_core("/run/mpv-1.sock".to_string(), Vec::new())
        .expect("the holder receives the core request");
    let abandoned_run = abandoned.run();

    // The Client withdraws and offers again (a setting toggle), and the next
    // run start asks the new route value for a core.
    clients.clear_window_video_route(host);
    clients.set_window_video_route(host);
    let waiting = clients
        .window_video_route
        .clone()
        .expect("the re-offer holds the route")
        .request_core("/run/mpv-2.sock".to_string(), Vec::new())
        .expect("the holder receives the new core request");
    let run = waiting.run();
    let replies = waiting.replies();

    assert_ne!(
        run, abandoned_run,
        "a spent run number is never handed out again"
    );
    clients.complete_window_video_core(host, abandoned_run, WindowVideoCoreOutcome::Ready);
    assert!(
        replies.try_recv().is_err(),
        "the abandoned run's reply does not answer the new run's start"
    );
}

/// Contract: add-gui-inline-video design D6 — a peer that did not advertise
/// `window-video-route` cannot offer its window as a host.
#[test]
fn a_peer_without_the_capability_holds_no_route() {
    let mut clients = clients();
    let plain = connect_plain_client(&mut clients, CtrlTransport::Local);

    clients.set_window_video_route(plain);

    assert!(clients.window_video_route.is_none());
}

/// Contract: add-gui-inline-video design D5, D6 — a route is a local Client's
/// window (PR 1134 review finding 3): a TCP peer and an admin role advertise the
/// capability, but neither hosts an mpv core, so their offer records nothing.
#[test]
fn only_a_local_client_holds_the_route() {
    let mut clients = clients();
    let tcp = connect_route_peer(&mut clients, CtrlTransport::Tcp, CtrlConnectionRole::Client);
    let admin = connect_route_peer(
        &mut clients,
        CtrlTransport::Local,
        CtrlConnectionRole::ServiceSetupAdmin,
    );

    clients.set_window_video_route(tcp);
    clients.set_window_video_route(admin);

    assert!(clients.window_video_route.is_none());
}

/// Contract: add-gui-inline-video design D6 — the Player's copy of the route ends
/// with the holder, whichever path prunes it (PR 1134 review finding 4): a
/// broadcast whose send fails drops the holder, and the copy then reports itself
/// ended, so the next run spawns its own child instead of failing on it.
#[test]
fn a_prune_ends_the_players_route_copy() {
    let mut clients = clients();
    let (host, host_rx) = connect_route_host(&mut clients);
    clients.set_window_video_route(host);
    let route = clients
        .window_video_route
        .as_ref()
        .expect("the offer holds the route")
        .player_route();
    drop(host_rx);

    clients.broadcast_to_all("{}");

    assert!(
        clients.window_video_route.is_none(),
        "the failed send prunes the holder"
    );
    assert!(!route.is_live(), "the Player's copy ends with it");
}

/// Contract: add-gui-inline-video design D3, D6 — the core request reaches only
/// the holder, carries the run counter, socket path, and options, and counts up
/// per request.
#[test]
fn a_core_request_reaches_only_the_holder_and_counts_runs() {
    let mut clients = clients();
    let (host, host_rx) = connect_route_host(&mut clients);
    let (_other, other_rx) = connect_route_host(&mut clients);
    clients.set_window_video_route(host);
    let route = clients
        .window_video_route
        .clone()
        .expect("the offer holds the route");

    let first = route
        .request_core("/run/mpv.sock".to_string(), vec!["--idle=yes".to_string()])
        .expect("the holder receives the first core request");
    let second = route
        .request_core("/run/mpv-2.sock".to_string(), vec![])
        .expect("the holder receives the second core request");

    let first_event = next_event(&host_rx);
    let CtrlEvent::WindowVideoCoreRequest {
        run,
        socket_path,
        options,
    } = first_event
    else {
        panic!("expected a core request, got {first_event:?}");
    };
    assert_eq!(run, first.run());
    assert_eq!(socket_path, "/run/mpv.sock");
    assert_eq!(options, vec!["--idle=yes".to_string()]);

    let second_event = next_event(&host_rx);
    let CtrlEvent::WindowVideoCoreRequest {
        run,
        socket_path,
        options,
    } = second_event
    else {
        panic!("expected a core request, got {second_event:?}");
    };
    assert_eq!(run, second.run());
    assert_eq!(socket_path, "/run/mpv-2.sock");
    assert_eq!(options, Vec::<String>::new());
    assert!(second.run() > first.run());
    assert!(
        other_rx.try_recv().is_err(),
        "a peer without the route receives no core request"
    );
}

/// Contract: add-gui-inline-video design D3, D6 — the holder's `ready` reply
/// reaches the run start waiting on the route.
#[test]
fn the_ready_reply_reaches_the_waiting_start() {
    let mut clients = clients();
    let (host, _rx) = connect_route_host(&mut clients);
    clients.set_window_video_route(host);
    let route = clients
        .window_video_route
        .clone()
        .expect("the offer holds the route");
    let wait = route
        .request_core("/run/mpv.sock".to_string(), Vec::new())
        .expect("the holder receives the core request");

    clients.complete_window_video_core(host, wait.run(), WindowVideoCoreOutcome::Ready);

    assert_eq!(
        wait.replies()
            .recv()
            .expect("the start receives the reply")
            .outcome,
        WindowVideoCoreOutcome::Ready
    );
}

/// Contract: add-gui-inline-video design D3, D6 — a `failed` reply reaches the
/// waiting start with the Client's reason, so the run fails with it.
#[test]
fn a_failed_reply_reaches_the_waiting_start_with_its_reason() {
    let mut clients = clients();
    let (host, _rx) = connect_route_host(&mut clients);
    clients.set_window_video_route(host);
    let route = clients
        .window_video_route
        .clone()
        .expect("the offer holds the route");
    let wait = route
        .request_core("/run/mpv.sock".to_string(), Vec::new())
        .expect("the holder receives the core request");

    clients.complete_window_video_core(
        host,
        wait.run(),
        WindowVideoCoreOutcome::Failed {
            reason: "no GL renderer".to_string(),
        },
    );

    assert_eq!(
        wait.replies()
            .recv()
            .expect("the start receives the reply")
            .outcome,
        WindowVideoCoreOutcome::Failed {
            reason: "no GL renderer".to_string()
        }
    );
}

/// Contract: add-gui-inline-video design D5 — a withdrawal fails the waiting
/// start instead of leaving it to time out.
#[test]
fn a_withdrawal_fails_the_waiting_start() {
    let mut clients = clients();
    let (host, _rx) = connect_route_host(&mut clients);
    clients.set_window_video_route(host);
    let route = clients
        .window_video_route
        .clone()
        .expect("the offer holds the route");
    let wait = route
        .request_core("/run/mpv.sock".to_string(), Vec::new())
        .expect("the holder receives the core request");

    clients.clear_window_video_route(host);

    assert!(clients.window_video_route.is_none());
    assert!(
        wait.replies().recv().is_err(),
        "the withdrawn route drops the waiting start"
    );
}

/// Contract: add-gui-inline-video design D3, D6 — only the holder's reply, and
/// only for the run it was asked for, answers a waiting start.
#[test]
fn a_reply_from_another_connection_or_for_another_run_changes_nothing() {
    let mut clients = clients();
    let (host, _rx) = connect_route_host(&mut clients);
    let (other, _other_rx) = connect_route_host(&mut clients);
    clients.set_window_video_route(host);
    let route = clients
        .window_video_route
        .clone()
        .expect("the offer holds the route");
    let wait = route
        .request_core("/run/mpv.sock".to_string(), Vec::new())
        .expect("the holder receives the core request");
    let run = wait.run();
    let replies = wait.replies();

    clients.complete_window_video_core(other, run, WindowVideoCoreOutcome::Ready);
    clients.complete_window_video_core(host, run + 1, WindowVideoCoreOutcome::Ready);

    let _ = replies.try_recv().unwrap_err();
    clients.complete_window_video_core(host, run, WindowVideoCoreOutcome::Ready);
    assert_eq!(
        replies
            .recv()
            .expect("the holder's own reply arrives")
            .outcome,
        WindowVideoCoreOutcome::Ready
    );
}
