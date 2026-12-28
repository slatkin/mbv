use ksni::blocking::TrayMethods;
use mbv_ctrl::player::{PlayerCommand, PlayerStatus};
use mbv_ctrl::{
    AttachedClients, AttachedClientsCell, Direction, OwnerAction, PinnedSurfaceState,
    SnapclientTrayCell, SnapclientTrayState, TransportCommand,
};
use std::sync::mpsc::{Sender, SyncSender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const TRAY_ICON: &[u8] = include_bytes!("../../../assets/tray_icon.bin");

/// How often the attached-Clients watcher re-reads the shared state to push a
/// menu rebuild, mirroring the daemon event loop's 1 s `TrayState::poll`
/// cadence for tray reconciliation.
const ATTACHED_CLIENTS_WATCH_INTERVAL: Duration = Duration::from_secs(1);

/// Whether the now-playing rows (`Playing` / `<Title>`) should be shown.
///
/// Per #168: only when playback is actually playing *and* a title is
/// available -- idle, paused, stopped, and no-title states must not show a
/// (misleading) now-playing row, but must keep the rest of the menu.
fn is_playing_with_title(status: &PlayerStatus) -> bool {
    status.active && !status.paused && !status.title.is_empty()
}

/// Label for the transport play/pause item, reflecting current state.
fn play_pause_label(status: &PlayerStatus) -> &'static str {
    if status.active && !status.paused {
        "Pause"
    } else {
        "Play"
    }
}

/// Label for the Pin/Unpin item of the GUI window. It reads `Unpin` while the
/// shared attached-Clients state is `Pinned` and `Pin` otherwise; the Owner
/// resolves the toggle when the item is activated, so this label only mirrors
/// that state (tray-open-terminal D1).
fn pin_toggle_label(attached_clients: AttachedClients) -> &'static str {
    if attached_clients == AttachedClients::Pinned {
        "Unpin"
    } else {
        "Pin"
    }
}

struct MbvTray {
    shutdown_tx: SyncSender<()>,
    /// Snapshot of the in-process `Player`'s status, shared with the app's
    /// main loop (and mpris) -- read fresh each time the menu is opened.
    status: Arc<Mutex<PlayerStatus>>,
    /// Owner transport channel; relative steps are resolved by the daemon owner.
    transport_tx: Sender<TransportCommand>,
    /// Which local Clients are attached, refreshed by the ctrl registry on
    /// connect and disconnect (tray-open-terminal D1) -- read fresh each
    /// time the menu is opened, like `status`.
    attached_clients: Arc<AttachedClientsCell>,
    /// The saved play-here setting, refreshed by the daemon whenever a setup
    /// is applied and by this tray's own Connect and Disconnect Snapclient
    /// item -- read fresh each time the menu is opened.
    snapclient: Arc<SnapclientTrayCell>,
}

impl MbvTray {
    fn send_command(&self, cmd: PlayerCommand) {
        if let Err(e) = self.transport_tx.send(TransportCommand::Player(cmd)) {
            tracing::debug!(
                name: "tray.player_command.dropped",
                target: "tray",
                error = %e,
                "player command dropped"
            );
        }
    }

    /// Asks the Owner process to toggle the pinned surface. The left click and
    /// the Show/Hide item both send this request and nothing else.
    fn request_panel_toggle(&self) {
        if let Err(e) = self.transport_tx.send(TransportCommand::TogglePanel) {
            tracing::debug!(
                name: "tray.panel_toggle.dropped",
                target: "tray",
                error = %e,
                "pinned panel toggle request dropped"
            );
        }
    }

    #[cfg(test)]
    fn toggle_play_pause(&self) {
        self.send_command(PlayerCommand::TogglePause);
    }

    #[cfg(test)]
    fn next(&self) {
        let _ = self
            .transport_tx
            .send(TransportCommand::Step(Direction::Next));
    }
}

/// The Show/Hide item's label for the pinned surface the Owner reports (spec
/// local-daemon-tray "The Tray offers a Show/Hide item"). A hidden GUI window
/// reads `Show` and a shown one reads `Hide`. No pinned surface means no item.
fn show_hide_label(surface: PinnedSurfaceState) -> Option<&'static str> {
    match surface {
        PinnedSurfaceState::None => None,
        PinnedSurfaceState::WindowShown => Some("Hide"),
        PinnedSurfaceState::WindowHidden => Some("Show"),
    }
}

/// Builds the Show/Hide item with the label `show_hide_label` chose. It sends
/// the same panel-toggle request as the left click.
fn show_hide_item(label: &'static str) -> ksni::MenuItem<MbvTray> {
    use ksni::menu::StandardItem;

    StandardItem {
        label: label.into(),
        activate: Box::new(|tray: &mut MbvTray, _xdg_token| tray.request_panel_toggle()),
        ..Default::default()
    }
    .into()
}

/// Builds the **Open** item (only when no local Client is attached) and the
/// Pin/Unpin item, in menu order, from one snapshot of the attached-Clients
/// state.
fn open_and_pin_items(attached_clients: AttachedClients) -> Vec<ksni::MenuItem<MbvTray>> {
    use ksni::menu::StandardItem;

    let mut items: Vec<ksni::MenuItem<MbvTray>> = Vec::new();
    if attached_clients == AttachedClients::None {
        items.push(
            StandardItem {
                label: "Open".into(),
                activate: Box::new(|tray: &mut MbvTray, _xdg_token| {
                    let _ = tray
                        .transport_tx
                        .send(TransportCommand::OwnerAction(OwnerAction::Open));
                }),
                ..Default::default()
            }
            .into(),
        );
    }
    items.push(
        StandardItem {
            label: pin_toggle_label(attached_clients).into(),
            activate: Box::new(|tray: &mut MbvTray, _xdg_token| {
                // Owner actions route through the same transport channel
                // as the player commands; the Owner resolves the toggle
                // from its own state, not from this label.
                let _ = tray
                    .transport_tx
                    .send(TransportCommand::OwnerAction(OwnerAction::SwapPanel));
            }),
            ..Default::default()
        }
        .into(),
    );
    items
}

/// The Connect or Disconnect Snapclient item's label (change
/// `add-snapcast-service`): the item offers the opposite of the saved
/// play-here setting, and shows only while a Snapcast setup exists.
fn snapclient_toggle_label(state: SnapclientTrayState) -> Option<&'static str> {
    if !state.configured {
        return None;
    }
    Some(if state.enabled {
        "Disconnect Snapclient"
    } else {
        "Connect Snapclient"
    })
}

/// Builds the Snapclient item with the label [`snapclient_toggle_label`] chose.
/// It asks the Owner to flip the saved play-here setting, which starts or stops
/// the Snapclient the Owner supervises.
fn snapclient_item(label: &'static str) -> ksni::MenuItem<MbvTray> {
    use ksni::menu::StandardItem;

    StandardItem {
        label: label.into(),
        activate: Box::new(|tray: &mut MbvTray, _xdg_token| {
            if let Err(e) = tray.transport_tx.send(TransportCommand::ToggleSnapclient) {
                tracing::debug!(
                    name: "tray.snapclient_toggle.dropped",
                    target: "tray",
                    error = %e,
                    "snapclient toggle request dropped"
                );
            }
        }),
        ..Default::default()
    }
    .into()
}

impl ksni::Tray for MbvTray {
    fn id(&self) -> String {
        "mbv".into()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        vec![ksni::Icon {
            width: 24,
            height: 24,
            data: TRAY_ICON.to_vec(),
        }]
    }

    fn title(&self) -> String {
        "mbv".into()
    }

    /// A left click on the icon asks the Owner process to toggle the pinned
    /// panel: hide it when it is shown, show it when it is hidden
    /// (tray-panel-toggle design D1). The Owner decides whether a pinned
    /// panel exists, so the click sends the request and nothing more.
    fn activate(&mut self, _x: i32, _y: i32, _xdg_token: Option<String>) {
        self.request_panel_toggle();
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::{MenuItem, StandardItem};
        let status = self.status.lock().unwrap().clone();

        let mut items: Vec<MenuItem<Self>> = vec![
            StandardItem {
                label: play_pause_label(&status).into(),
                icon_name: if status.active && !status.paused {
                    "media-playback-pause".into()
                } else {
                    "media-playback-start".into()
                },
                activate: Box::new(|tray: &mut Self, _xdg_token| {
                    tray.send_command(PlayerCommand::TogglePause);
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Next".into(),
                icon_name: "media-skip-forward".into(),
                activate: Box::new(|tray: &mut Self, _xdg_token| {
                    let _ = tray
                        .transport_tx
                        .send(TransportCommand::Step(Direction::Next));
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Previous".into(),
                icon_name: "media-skip-backward".into(),
                activate: Box::new(|tray: &mut Self, _xdg_token| {
                    let _ = tray
                        .transport_tx
                        .send(TransportCommand::Step(Direction::Previous));
                }),
                ..Default::default()
            }
            .into(),
        ];

        if is_playing_with_title(&status) {
            items.push(MenuItem::Separator);
            items.push(
                StandardItem {
                    label: "Playing".into(),
                    enabled: false,
                    activate: Box::new(|_: &mut Self, _xdg_token| {}),
                    ..Default::default()
                }
                .into(),
            );
            items.push(
                StandardItem {
                    label: status.title.clone(),
                    enabled: false,
                    activate: Box::new(|_: &mut Self, _xdg_token| {}),
                    ..Default::default()
                }
                .into(),
            );
        }

        // Spec tray-open-terminal "No Client attached": **Open**
        // sits directly above the Pin/Unpin item and only while no local
        // Client is attached; Owner-action, admin, and TCP-only attachments
        // keep it hidden because the registry does not count them as
        // attached Clients.
        items.push(MenuItem::Separator);
        let attached = self.attached_clients.snapshot();
        if let Some(label) = snapclient_toggle_label(self.snapclient.snapshot()) {
            items.push(snapclient_item(label));
        }
        if let Some(label) = show_hide_label(attached.pinned_surface) {
            items.push(show_hide_item(label));
        }
        items.extend(open_and_pin_items(attached.attached));

        items.push(MenuItem::Separator);
        items.push(
            StandardItem {
                label: "Quit".into(),
                icon_name: "application-exit".into(),
                activate: Box::new(|tray: &mut Self, _xdg_token| {
                    tracing::info!(
                        name: "tray.quit.requested",
                        target: "tray",
                        "quit requested from system tray"
                    );
                    let _ = tray.shutdown_tx.try_send(());
                }),
                ..Default::default()
            }
            .into(),
        );

        items
    }
}

/// Spawns the tray (#156 T7 / #168 T-phase-2).
///
/// The daemon enables the Tray when Stay-alive is on or "Show systray icon"
/// is on, and stops it when both turn off, so the returned box is the stop
/// operation: dropping it removes the icon (a bare ksni handle drop does not
/// stop the service loop), which is why it is wrapped in [`RunningTray`].
///
/// `transport_tx` routes controls through the local daemon owner; the tray
/// must stay on the local-daemon side of the architecture and must not
/// become a ctrl-socket client. `shutdown_tx` keeps the existing real-quit
/// behavior (equivalent to `mbv -q` / graceful shutdown), now driven by the
/// local daemon's own `shutdown_signal_tx` (see `local_daemon.rs`'s
/// `on_tray_ready` hook) rather than a self-SIGTERM inside `App`.
pub fn spawn(
    shutdown_tx: SyncSender<()>,
    status: Arc<Mutex<PlayerStatus>>,
    transport_tx: Sender<TransportCommand>,
    attached_clients: Arc<AttachedClientsCell>,
    snapclient: Arc<SnapclientTrayCell>,
) -> Option<Box<dyn Send>> {
    let state_for_watcher = Arc::clone(&attached_clients);
    let snapclient_for_watcher = Arc::clone(&snapclient);
    MbvTray {
        shutdown_tx,
        status,
        transport_tx,
        attached_clients,
        snapclient,
    }
    .spawn()
    .map(|handle| {
        spawn_tray_state_watcher(handle.clone(), state_for_watcher, snapclient_for_watcher);
        Box::new(RunningTray(Some(handle))) as Box<dyn Send>
    })
    .map_err(|e| {
        tracing::warn!(
            name: "tray.availability.failed",
            target: "tray",
            error = %e,
            "not available"
        );
    })
    .ok()
}

/// Pushes a menu rebuild shortly after the shared attached-Clients, pinned
/// surface, or Snapclient state changes, so the Open, Pin/Unpin, Show/Hide,
/// and Connect/Disconnect Snapclient items are correct the next time the menu
/// opens (the Pin/Unpin label SHALL reflect the attached Clients each time the
/// menu opens; local-daemon-tray: the Show/Hide label follows each panel
/// toggle).
///
/// ksni serves the menu from a cache and re-runs `Tray::menu` only when
/// something asks for an update: a click, an `AboutToShow` from hosts that
/// signal one, or [`ksni::blocking::Handle::update`]. Nothing here can rely
/// on the host signaling `AboutToShow`, so the change is pushed instead: a
/// watcher thread polls the shared state -- the same shape as the daemon
/// event loop's 1 s `TrayState::poll`, but with its real clock, because the
/// injected-instant test seam cannot cross the ksni service boundary. The
/// rebuild diffs against the cached items, so a poll that finds no change
/// emits no D-Bus traffic. The thread ends within one interval of the tray
/// service stopping (`RunningTray` drop), and process exit reclaims it
/// regardless.
fn spawn_tray_state_watcher(
    handle: ksni::blocking::Handle<MbvTray>,
    attached_clients: Arc<AttachedClientsCell>,
    snapclient: Arc<SnapclientTrayCell>,
) {
    let _ = std::thread::Builder::new()
        .name("mbv-tray-clients-watch".into())
        .spawn(move || {
            let mut attached = attached_clients.snapshot();
            let mut snapclient_state = snapclient.snapshot();
            loop {
                if handle.is_stopped() {
                    return;
                }
                let now = attached_clients.snapshot();
                let now_snapclient = snapclient.snapshot();
                if now != attached || now_snapclient != snapclient_state {
                    attached = now;
                    snapclient_state = now_snapclient;
                    handle.update(|_| {});
                }
                std::thread::sleep(ATTACHED_CLIENTS_WATCH_INTERVAL);
            }
        });
}

/// Owning wrapper around the ksni handle: dropping it stops the tray
/// service and waits for that to complete, so dropping the boxed value
/// removes the icon. Dropping a raw ksni handle does not stop the service
/// (ksni 0.4.0 `service.rs` ignores a closed handle channel).
///
/// That wait is a thread join, and the drop is reachable on the daemon's
/// tick path (`TrayState::reconcile`), so the stop runs on a short-lived
/// killer thread instead of the dropping thread: a wedged tray service
/// thread must not stall every Client behind the daemon loop. A killer
/// thread outlived by process exit needs no joining — the process's D-Bus
/// connection closing removes the icon too.
struct RunningTray(Option<ksni::blocking::Handle<MbvTray>>);

impl Drop for RunningTray {
    fn drop(&mut self) {
        let Some(handle) = self.0.take() else { return };
        // Thread creation failing (resource exhaustion) drops the handle
        // without the graceful stop; the icon then goes only when the
        // process's D-Bus connection closes. Practically unreachable.
        let _ = std::thread::Builder::new()
            .name("mbv-tray-stop".into())
            .spawn(move || handle.shutdown().wait());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ksni::Tray as _;
    use rstest::rstest;

    fn status(active: bool, paused: bool, title: &str) -> PlayerStatus {
        PlayerStatus {
            active,
            paused,
            title: title.to_string(),
            ..Default::default()
        }
    }

    #[test]
    fn now_playing_rows_shown_only_when_playing_with_title() {
        assert!(is_playing_with_title(&status(true, false, "A Song")));
        assert!(!is_playing_with_title(&status(false, false, "A Song")));
        assert!(!is_playing_with_title(&status(true, true, "A Song")));
        assert!(!is_playing_with_title(&status(true, false, "")));
    }

    /// Builds a tray wired to a fresh command channel, so tests can assert
    /// on what `toggle_play_pause`/`next`/`activate_item_labelled` actually
    /// send without a real mpv thread. Mirrors `PlayerProxy::spy_on_commands`
    /// (crates/mbv-player/src/proxy.rs).
    fn spy_tray(
        st: PlayerStatus,
        attached_clients: AttachedClients,
    ) -> (MbvTray, std::sync::mpsc::Receiver<TransportCommand>) {
        spy_tray_with_cell(Arc::new(AttachedClientsCell::new(attached_clients)), st)
    }

    /// Like [`spy_tray`], but the caller keeps the shared cell `Arc`, so a
    /// test can flip it after construction.
    fn spy_tray_with_cell(
        attached_clients: Arc<AttachedClientsCell>,
        st: PlayerStatus,
    ) -> (MbvTray, std::sync::mpsc::Receiver<TransportCommand>) {
        spy_tray_with_state(attached_clients, st, SnapclientTrayState::default())
    }

    /// Like [`spy_tray_with_cell`], but the Snapclient item's shared state is
    /// the caller's, so a test can assert the item the menu builds.
    fn spy_tray_with_snapclient(
        st: PlayerStatus,
        snapclient: SnapclientTrayState,
    ) -> (MbvTray, std::sync::mpsc::Receiver<TransportCommand>) {
        spy_tray_with_state(
            Arc::new(AttachedClientsCell::new(AttachedClients::None)),
            st,
            snapclient,
        )
    }

    /// Builds a spy tray with both shared cells' initial states.
    fn spy_tray_with_state(
        attached_clients: Arc<AttachedClientsCell>,
        st: PlayerStatus,
        snapclient: SnapclientTrayState,
    ) -> (MbvTray, std::sync::mpsc::Receiver<TransportCommand>) {
        let (transport_tx, cmd_rx) = std::sync::mpsc::channel();
        let (shutdown_tx, _shutdown_rx) = std::sync::mpsc::sync_channel(1);
        let tray = MbvTray {
            shutdown_tx,
            status: Arc::new(Mutex::new(st)),
            transport_tx,
            attached_clients,
            snapclient: Arc::new(SnapclientTrayCell::new(snapclient)),
        };
        (tray, cmd_rx)
    }

    /// Labels of the menu's enabled standard items, in order.
    fn menu_labels(tray: &MbvTray) -> Vec<String> {
        tray.menu()
            .into_iter()
            .filter_map(|item| match item {
                ksni::menu::MenuItem::Standard(item) if item.enabled => Some(item.label),
                _ => None,
            })
            .collect()
    }

    /// Activates the menu's standard item with `label` on `tray`.
    fn activate_item_labelled(tray: &mut MbvTray, label: &str) {
        for item in tray.menu() {
            if let ksni::menu::MenuItem::Standard(item) = item
                && item.label == label
            {
                (item.activate)(tray, None);
            }
        }
    }

    // Regression test for a bug caught in review: toggle_play_pause used to
    // compute a target-state via `toggle_to_reach`, which is meant for
    // remote-command dedup (only send if state actually differs) but was
    // fed an inverted target, so it was a no-op in both the "playing" and
    // "paused" cases -- the only two states a user would ever click it in.
    #[test]
    fn toggle_play_pause_sends_toggle_pause_while_playing() {
        let (tray, rx) = spy_tray(status(true, false, "A Song"), AttachedClients::None);
        tray.toggle_play_pause();
        assert!(matches!(
            rx.try_recv(),
            Ok(TransportCommand::Player(PlayerCommand::TogglePause))
        ));
    }

    #[test]
    fn next_emits_relative_next_command() {
        let (tray, rx) = spy_tray(status(true, false, "A Song"), AttachedClients::None);
        tray.next();
        assert!(matches!(
            rx.try_recv(),
            Ok(TransportCommand::Step(Direction::Next))
        ));
    }

    /// Contract: spec local-daemon-tray "The Tray icon toggles the pinned
    /// panel" — a left click on the icon sends the panel-toggle request to
    /// the Owner process, which decides whether a pinned panel exists.
    #[test]
    fn clicking_the_icon_sends_the_panel_toggle_request() {
        let (mut tray, rx) = spy_tray(status(true, false, "A Song"), AttachedClients::Pinned);

        tray.activate(0, 0, None);

        assert!(matches!(rx.try_recv(), Ok(TransportCommand::TogglePanel)));
    }

    /// Contract: local-daemon-tray "The Tray offers a Show/Hide item" — the
    /// label follows the pinned surface: `Show` for a hidden GUI window, `Hide`
    /// for a shown one, and no item without a pinned surface.
    #[rstest]
    #[case::no_pinned_surface(PinnedSurfaceState::None, None)]
    #[case::pinned_gui_window_shown(PinnedSurfaceState::WindowShown, Some("Hide"))]
    #[case::pinned_gui_window_hidden(PinnedSurfaceState::WindowHidden, Some("Show"))]
    fn show_hide_label_follows_the_pinned_surface_state(
        #[case] surface: PinnedSurfaceState,
        #[case] label: Option<&str>,
    ) {
        let (tray, _rx) = spy_tray_with_pinned_surface(AttachedClients::Pinned, surface);

        assert_eq!(show_hide_label(surface), label);
        let offered = menu_labels(&tray)
            .iter()
            .find(|item| matches!(item.as_str(), "Show" | "Hide"))
            .map(|item| item.as_str().to_owned());
        assert_eq!(offered.as_deref(), label);
    }

    /// Contract: local-daemon-tray "The Tray offers a Show/Hide item" — choosing
    /// the Show/Hide item sends the same panel-toggle request the left click
    /// sends, whichever label it shows.
    #[test]
    fn activating_show_hide_sends_the_panel_toggle_request() {
        let (mut tray, rx) =
            spy_tray_with_pinned_surface(AttachedClients::Pinned, PinnedSurfaceState::WindowShown);

        activate_item_labelled(&mut tray, "Hide");

        assert!(matches!(rx.try_recv(), Ok(TransportCommand::TogglePanel)));
    }

    /// Builds a spy tray whose shared cell reports the given pinned surface.
    fn spy_tray_with_pinned_surface(
        attached_clients: AttachedClients,
        surface: PinnedSurfaceState,
    ) -> (MbvTray, std::sync::mpsc::Receiver<TransportCommand>) {
        let cell = Arc::new(AttachedClientsCell::default());
        cell.publish(mbv_ctrl::AttachedSnapshot::new(attached_clients, surface));
        spy_tray_with_cell(cell, status(true, false, "A Song"))
    }

    /// Tray-open-terminal spec "No Client attached" / "A terminal Client is
    /// attached" / "A pinned Client is attached": exactly one Pin/Unpin item,
    /// labelled from the attached-Clients state, and **Open** only in the
    /// `None` state, directly above it; activating the Pin/Unpin item sends
    /// `OwnerAction(SwapPanel)`, the same Owner action the CLI flag runs.
    #[rstest]
    #[case::no_client(AttachedClients::None, &["Open", "Pin"], "Pin")]
    #[case::unpinned_client_attached(AttachedClients::Unpinned, &["Pin"], "Pin")]
    #[case::pinned_client_attached(AttachedClients::Pinned, &["Unpin"], "Unpin")]
    fn pin_toggle_item_label_and_activation_follow_the_attached_clients(
        #[case] attached_clients: AttachedClients,
        #[case] expected_swap_items: &[&str],
        #[case] item_label: &str,
    ) {
        let (mut tray, rx) = spy_tray(status(true, false, "A Song"), attached_clients);

        let labels = menu_labels(&tray);
        assert_eq!(labels.last().map(String::as_str), Some("Quit"));
        let swap_items: Vec<&str> = labels
            .iter()
            .map(String::as_str)
            .filter(|label| matches!(*label, "Open" | "Pin" | "Unpin"))
            .collect();
        assert_eq!(swap_items, expected_swap_items);

        activate_item_labelled(&mut tray, item_label);
        assert!(matches!(
            rx.try_recv(),
            Ok(TransportCommand::OwnerAction(OwnerAction::SwapPanel))
        ));
    }

    /// Contract: the Pin/Unpin label SHALL reflect the attached Clients each
    /// time the menu opens -- the label is computed from the
    /// shared state at each menu build, not captured at construction. This
    /// pins the read side of the fix; the write side (pushing a rebuild when
    /// the state changes) is `spawn_tray_state_watcher`, whose polling
    /// loop needs the real ksni service and is exercised only live.
    #[test]
    fn pin_toggle_label_follows_a_state_change_after_construction() {
        let state = Arc::new(AttachedClientsCell::default());
        let (tray, _rx) = spy_tray_with_cell(Arc::clone(&state), status(true, false, "A Song"));

        assert_eq!(pin_toggle_label_of(&tray), "Pin");
        state.publish(mbv_ctrl::AttachedSnapshot::new(
            AttachedClients::Pinned,
            PinnedSurfaceState::None,
        ));
        assert_eq!(pin_toggle_label_of(&tray), "Unpin");
        state.publish(mbv_ctrl::AttachedSnapshot::new(
            AttachedClients::None,
            PinnedSurfaceState::None,
        ));
        assert_eq!(pin_toggle_label_of(&tray), "Pin");
    }

    /// Tray-open-terminal spec "No Client attached": activating the
    /// **Open** item sends `OwnerAction(Open)`, the Owner action the
    /// `--open` CLI flag runs.
    #[test]
    fn activating_open_sends_open_terminal() {
        let (mut tray, rx) = spy_tray(status(true, false, "A Song"), AttachedClients::None);

        activate_item_labelled(&mut tray, "Open");
        assert!(matches!(
            rx.try_recv(),
            Ok(TransportCommand::OwnerAction(OwnerAction::Open))
        ));
    }

    /// The Pin/Unpin item's label of the current menu build (the item sits
    /// before the Quit separator, hence second to last).
    fn pin_toggle_label_of(tray: &MbvTray) -> String {
        let labels = menu_labels(tray);
        labels[labels.len() - 2].clone()
    }

    /// Contract: change `add-snapcast-service` (the Owner's tray toggle) -- the
    /// Snapclient item shows only while a Snapcast setup exists, and its label
    /// offers the opposite of the saved play-here setting.
    #[rstest]
    #[case::not_configured(
        SnapclientTrayState { configured: false, enabled: false },
        None
    )]
    #[case::configured_off(
        SnapclientTrayState { configured: true, enabled: false },
        Some("Connect Snapclient")
    )]
    #[case::configured_on(
        SnapclientTrayState { configured: true, enabled: true },
        Some("Disconnect Snapclient")
    )]
    fn snapclient_item_follows_the_saved_play_here(
        #[case] state: SnapclientTrayState,
        #[case] label: Option<&str>,
    ) {
        let (tray, _rx) = spy_tray_with_snapclient(status(false, false, ""), state);

        let offered = menu_labels(&tray)
            .into_iter()
            .find(|item| item.contains("Snapclient"));
        assert_eq!(offered.as_deref(), label);
    }

    /// Contract: change `add-snapcast-service` -- the Snapclient label is read
    /// from the shared state at each menu build, so a Settings change reaches
    /// the next menu without a tray restart.
    #[test]
    fn snapclient_label_follows_a_state_change_after_construction() {
        let (tray, _rx) = spy_tray_with_snapclient(
            status(false, false, ""),
            SnapclientTrayState {
                configured: true,
                enabled: false,
            },
        );

        assert!(
            menu_labels(&tray)
                .iter()
                .any(|label| label == "Connect Snapclient")
        );
        tray.snapclient.publish(SnapclientTrayState {
            configured: true,
            enabled: true,
        });
        assert!(
            menu_labels(&tray)
                .iter()
                .any(|label| label == "Disconnect Snapclient")
        );
    }

    /// Contract: change `add-snapcast-service` -- activating the Snapclient
    /// item asks the Owner to flip the saved play-here setting; the Owner, not
    /// the tray, reconciles the child.
    #[test]
    fn activating_the_snapclient_item_sends_the_toggle() {
        let (mut tray, rx) = spy_tray_with_snapclient(
            status(false, false, ""),
            SnapclientTrayState {
                configured: true,
                enabled: true,
            },
        );

        activate_item_labelled(&mut tray, "Disconnect Snapclient");

        assert!(matches!(
            rx.try_recv(),
            Ok(TransportCommand::ToggleSnapclient)
        ));
    }
}
