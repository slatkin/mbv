use super::*;

fn clients() -> CtrlClients {
    let (tx, _rx) = mpsc::channel();
    CtrlClients::new(
        tx,
        Arc::new(AttachedClientsCell::default()),
        Arc::new(crate::PendingOpenToken::default()),
    )
}

/// Attaches one plain Client on `transport`.
fn connect_plain_client(clients: &mut CtrlClients, transport: CtrlTransport) -> CtrlClientId {
    let (tx, _rx) = mpsc::channel();
    clients.connect_with_role(
        tx,
        transport,
        false,
        false,
        PeerHelloCapabilities::default(),
        CtrlConnectionRole::Client,
    )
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
