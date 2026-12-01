use super::*;

fn clients() -> CtrlClients {
    let (tx, _rx) = mpsc::channel();
    CtrlClients::new(
        tx,
        Arc::new(AttachedClientsCell::default()),
        Arc::new(crate::PendingSwapToken::default()),
    )
}

fn connect_surface(
    clients: &mut CtrlClients,
    transport: CtrlTransport,
    surface: Option<SwapSurface>,
) -> CtrlClientId {
    let (tx, _rx) = mpsc::channel();
    clients.connect_with_role(
        tx,
        transport,
        false,
        false,
        PeerHelloCapabilities::default(),
        surface,
        CtrlConnectionRole::Client,
    )
}

/// Contract: spec pin-swap "Pin replaces the newest unpinned Client",
/// two-Client scenario — the Pin target is the terminal Client that
/// attached last, and falls back to the older one when it leaves.
#[test]
fn pin_targets_the_newest_attached_terminal_client() {
    let mut clients = clients();
    let first = connect_surface(
        &mut clients,
        CtrlTransport::Local,
        Some(SwapSurface::Terminal),
    );
    let second = connect_surface(
        &mut clients,
        CtrlTransport::Local,
        Some(SwapSurface::Terminal),
    );

    assert_eq!(
        clients.newest_swap_client(SwapSurface::Terminal),
        Some(second)
    );

    clients.remove(second);

    assert_eq!(
        clients.newest_swap_client(SwapSurface::Terminal),
        Some(first)
    );
}

/// Contract: spec pin-swap "The Tray offers one Pin swap action" — only
/// Clients attached over the local transport count as swap targets, and
/// a TCP pinned Client never sets the shared flag.
#[test]
fn tcp_clients_are_never_swap_clients() {
    let mut clients = clients();
    connect_surface(
        &mut clients,
        CtrlTransport::Tcp,
        Some(SwapSurface::Terminal),
    );
    connect_surface(&mut clients, CtrlTransport::Tcp, Some(SwapSurface::Pinned));

    assert_eq!(clients.newest_swap_client(SwapSurface::Terminal), None);
    assert_eq!(clients.newest_swap_client(SwapSurface::Pinned), None);
    // Two TCP Clients never count as attached local Clients (design D1).
    assert_eq!(clients.attached_clients.load(), AttachedClients::None);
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
        None,
        CtrlConnectionRole::OwnerAction,
    );
    let (tx, _rx) = mpsc::channel();
    clients.connect_with_role(
        tx,
        CtrlTransport::Local,
        false,
        false,
        PeerHelloCapabilities::default(),
        None,
        CtrlConnectionRole::ServiceSetupAdmin,
    );

    assert!(!clients.has_driver());
    assert_eq!(clients.authority, AuthorityHolder::None);
}

/// Contract: spec pin-swap "The Tray offers Open while no Client is
/// attached" — the shared state is `Pinned` while a pinned Client is
/// attached and `None` when it leaves (the Open item shows only for
/// `None`).
#[test]
fn pinned_state_clears_when_the_pinned_client_leaves() {
    let mut clients = clients();
    let pinned = connect_surface(
        &mut clients,
        CtrlTransport::Local,
        Some(SwapSurface::Pinned),
    );

    assert_eq!(clients.attached_clients.load(), AttachedClients::Pinned);

    clients.remove(pinned);

    assert_eq!(clients.attached_clients.load(), AttachedClients::None);
}

/// Contract: spec pin-swap "The Tray offers Open while no Client is
/// attached" — a local Client with no pinned surface reports `Unpinned`
/// (whether or not it advertises `pin-swap`), while an Owner-action-role
/// connection alone reports `None`.
#[test]
fn unpinned_local_clients_report_unpinned_and_owner_action_roles_report_none() {
    let mut registry = clients();
    connect_surface(&mut registry, CtrlTransport::Local, None);
    assert_eq!(registry.attached_clients.load(), AttachedClients::Unpinned);

    let mut admin_only = clients();
    let (tx, _rx) = mpsc::channel();
    admin_only.connect_with_role(
        tx,
        CtrlTransport::Local,
        false,
        false,
        PeerHelloCapabilities::default(),
        None,
        CtrlConnectionRole::OwnerAction,
    );
    assert_eq!(admin_only.attached_clients.load(), AttachedClients::None);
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
        None,
        CtrlConnectionRole::Client,
    )
}

/// Contract: add-gui-pin-window D12 — the toggle reaches the newest
/// pinned surface of either kind, so the newer of a pinned GUI window and
/// a pinned TUI panel wins whichever attached last.
#[test]
fn the_toggle_reaches_the_newer_of_a_pinned_window_and_a_pinned_panel() {
    let mut clients = clients();
    let window = connect_pinned_window(&mut clients);
    clients.set_pinned_window_reported(window, true);
    connect_surface(
        &mut clients,
        CtrlTransport::Local,
        Some(SwapSurface::Pinned),
    );
    assert_eq!(
        clients.newest_pinned_surface(),
        Some(PinnedSurfaceTarget::Panel)
    );

    let newer_window = connect_pinned_window(&mut clients);
    clients.set_pinned_window_reported(newer_window, true);
    assert_eq!(
        clients.newest_pinned_surface(),
        Some(PinnedSurfaceTarget::Window(newer_window))
    );
}

/// Contract: add-gui-pin-window design D13 — a GUI window that reports pinned
/// makes the attached state `Pinned`, so the Tray labels Unpin, and its
/// unpinned report returns the state to `Unpinned`.
#[test]
fn a_reported_pinned_window_sets_the_attached_state_to_pinned() {
    let mut clients = clients();
    let window = connect_pinned_window(&mut clients);
    assert_eq!(clients.attached_clients.load(), AttachedClients::Unpinned);

    clients.set_pinned_window_reported(window, true);
    assert_eq!(clients.attached_clients.load(), AttachedClients::Pinned);

    clients.set_pinned_window_reported(window, false);
    assert_eq!(clients.attached_clients.load(), AttachedClients::Unpinned);
}
