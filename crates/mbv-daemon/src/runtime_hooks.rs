//! Runtime hooks and output hooks a daemon host supplies.

use std::sync::{Arc, Mutex, mpsc};

use mbv_queue::{PlaybackQueue, QueueItem, QueueSlotId};

type SharedQueueArtworkSource = (
    Arc<Mutex<PlaybackQueue>>,
    Arc<Mutex<Option<QueueSlotId>>>,
    Arc<Mutex<Option<QueueSlotId>>>,
);

/// Cloneable handle for fetching raw stage artwork bytes for the active (or
/// specified) queue slot using the daemon's live Service credentials.
#[derive(Clone, Debug)]
pub struct DaemonArtworkHandle {
    player: mbv_player::PlayerArtworkHandle,
    queue: Arc<Mutex<Option<SharedQueueArtworkSource>>>,
}

impl DaemonArtworkHandle {
    pub(crate) fn new(player: mbv_player::PlayerArtworkHandle) -> Self {
        Self {
            player,
            queue: Arc::new(Mutex::new(None)),
        }
    }

    pub(crate) fn attach_queue(&self, shared: &crate::SharedQueueState) {
        *self.queue.lock().unwrap() = Some((
            Arc::clone(&shared.queue),
            Arc::clone(&shared.observed_active_slot),
            Arc::clone(&shared.start_slot),
        ));
    }

    /// Fetches stage artwork bytes for `slot_id` (or the active slot when
    /// `None`). Releases all queue locks before performing any I/O.
    #[must_use]
    pub fn fetch_slot_artwork(&self, slot_id: Option<QueueSlotId>) -> Option<Vec<u8>> {
        let item = self.resolve_item(slot_id)?;
        self.player.fetch_for_item(&item)
    }

    /// The queue item the local player is on, or `None` when the shared queue
    /// is not attached or holds nothing.
    ///
    /// The last slot the player reported wins, then the queue's own active
    /// slot. There is no `start_slot` fallback: that names the slot a queued
    /// start will begin at, not the one now playing, so a publisher reading
    /// this never shows the art of a track that has not started.
    #[must_use]
    pub fn active_item(&self) -> Option<QueueItem> {
        let (queue, observed, _) = self.queue.lock().ok()?.clone()?;
        let target_id = *observed.lock().ok()?;
        Self::item_now_playing(&queue, target_id)
    }

    /// The path of the on-disk image cache entry `PlayerArtworkHandle`'s
    /// `fetch_for_item` reads and writes for `item`, or `None` when nothing is
    /// cached for it yet.
    #[must_use]
    pub fn cached_path_for_item(&self, item: &QueueItem) -> Option<std::path::PathBuf> {
        self.player.cached_path_for_item(item)
    }

    /// Fetches and caches `item`'s stage artwork with the daemon's live Service
    /// credentials (including Queue credentials for Audiobookshelf and
    /// `Subsonic`).
    #[must_use]
    pub fn fetch_for_item(&self, item: &QueueItem) -> Option<Vec<u8>> {
        self.player.fetch_for_item(item)
    }

    fn resolve_item(&self, slot_id: Option<QueueSlotId>) -> Option<QueueItem> {
        let (queue, observed, start) = self.queue.lock().ok()?.clone()?;
        let target_id = slot_id
            .or_else(|| *observed.lock().ok()?)
            .or_else(|| *start.lock().ok()?);
        Self::item_now_playing(&queue, target_id)
    }

    fn item_now_playing(
        queue: &Mutex<PlaybackQueue>,
        target_id: Option<QueueSlotId>,
    ) -> Option<QueueItem> {
        let queue = queue.lock().ok()?;
        let slot = target_id
            .and_then(|id| queue.slots().iter().find(|slot| slot.slot_id == id))
            .or_else(|| queue.active_slot())?;
        Some(slot.item.clone())
    }
}

/// Which GUI window the window launch machine starts (tray-pin-swap design
/// D5, as amended: the TUI Pin swap is removed). The launch machine starts
/// only GUI windows.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LaunchFlavor {
    /// Start a GUI Client window, with no effect on any attached Client.
    Open,
    /// Start a GUI Client window born pinned (`mbv --pin`), with no effect on any
    /// attached Client (add-gui-pin-window design D13).
    Pinned,
}

/// Resolves the command that starts the GUI window (design D5). `Err` carries
/// the user-facing reason: the daemon notifies with it and the launch stays
/// idle.
pub(crate) type OpenCommandHook =
    Box<dyn Fn(LaunchFlavor) -> Result<std::process::Command, String> + Send>;
/// Desktop-notification hook for launch failures (design D5).
pub(crate) type NotifyHook = Box<dyn Fn(&str) + Send>;

#[derive(Clone, Debug)]
pub struct DaemonPlayerHandle {
    pub status: std::sync::Arc<std::sync::Mutex<mbv_ctrl::player::PlayerStatus>>,
    pub transport_tx: mpsc::Sender<mbv_ctrl::TransportCommand>,
    /// Which local Clients are attached — shared with the ctrl registry,
    /// which refreshes it on connect and disconnect (design D1). The Tray
    /// reads it to label its Pin swap item.
    pub attached_clients: std::sync::Arc<mbv_ctrl::AttachedClientsCell>,
    /// The saved play-here setting — written by the daemon when a setup is
    /// applied or the Tray's own toggle lands. The Tray reads it to label
    /// its Connect and Disconnect Snapclient item.
    pub snapclient_tray: std::sync::Arc<mbv_ctrl::SnapclientTrayCell>,
    /// Stage artwork fetcher backed by the daemon's live queue and Service
    /// credentials (including Queue credentials for ABS and Subsonic).
    pub artwork: DaemonArtworkHandle,
}

type OnPlayerReady = Box<dyn FnOnce(DaemonPlayerHandle)>;
pub(crate) type OnTrayReady = Box<dyn FnMut(mpsc::SyncSender<()>) -> Option<Box<dyn Send>>>;

pub struct DaemonRuntimeHooks {
    pub on_player_ready: OnPlayerReady,
    pub on_tray_ready: OnTrayReady,
    pub open_command: OpenCommandHook,
    pub notify: NotifyHook,
    /// Reports whether the started daemon's local and configured TCP ctrl
    /// listeners came up. Called once, before the event loop runs; a host that
    /// waits for the report can refuse to call a failed start "running".
    pub on_started: Box<dyn FnOnce(Result<(), String>)>,
}

/// This machine's `PipeWire` output worker and its Output priority rule,
/// behind one trait (output-priority design D1). `mbv-daemon` names no
/// `mbv-audio-output` or `pipewire` type, so `mbvd` links no `libpipewire`
/// and the packaged entry cannot supply a host at all.
///
/// `Send`, because the daemon thread owns the host once the run starts.
pub trait OutputDeviceHost: Send {
    /// The newest state of this machine's output devices, as the
    /// `output-devices` event carries it (design D6).
    #[must_use]
    fn state(&self) -> mbv_ctrl::OutputDevicesState;

    /// Play through `sink_name`, or the system default when it is `None`
    /// (design D2). The worker ignores a name that names no present sink.
    fn choose(&self, sink_name: Option<String>);

    /// Apply `ranking` as the Output priority, highest rank first (design
    /// D5). The worker keeps it until the next call.
    fn set_priority(&self, ranking: Vec<mbv_config::PriorityDevice>);

    /// Apply or clear this machine's Snapclient match: whether the Snapclient
    /// this Owner hosts plays through the chosen sink (design D7).
    fn set_snapclient_match(&self, on: bool);

    /// Subscribes `notify` to this host's changes: the output worker calls it
    /// after each state publish, and the `BlueZ` watcher after each list change
    /// (output-priority design D7). The daemon calls it once, when its run
    /// starts, with a closure that sends `DaemonEvent::OutputDevicesChanged`
    /// into the daemon's merged event channel; the host keeps the box and calls
    /// it from its own threads, so it must be `Send + Sync`. A host that calls
    /// it more often than its state changes costs one skipped send: the loop
    /// sends nothing for a state equal to the last one it sent.
    fn subscribe(&self, notify: Box<dyn Fn() + Send + Sync>);
}

/// The remote-output hooks only the Local process can supply. They ride on
/// the Local run entry point, not on [`DaemonRuntimeHooks`], so the packaged
/// entry's signature cannot name a Cast connector, an Emby Session output, or
/// an [`OutputDeviceHost`]: a packaged owner has no way to express a remote
/// output, and local playback stays its only output by construction.
pub struct LocalOutputHooks {
    /// Cast connector for the runtime (cast-owner-output design D2): the
    /// Local daemon is the only Cast-output host and always supplies one.
    /// A receiver that cannot be reached is learned at selection time.
    pub cast_connector: crate::cast::CastConnector,
    /// Whether this runtime can host an Emby Session output
    /// (emby-session-owner-output design D2): the Local daemon sets it.
    /// It gates the `emby-session-output` capability in the Hello and the
    /// Emby Session arms of the output selection.
    pub emby_session_output: bool,
    /// The `PipeWire` output worker and the Output priority rule, when the
    /// runtime started one (output-priority design D1). `None` means the
    /// worker failed to start: the Owner then reports `PipeWire` unreachable
    /// in the state it sends (design D6).
    pub output_devices: Option<Box<dyn OutputDeviceHost>>,
    /// What this Owner follows (owner-publishes-remote-mpris design D5): the
    /// destination of `CtrlCmd::FollowRemoteOwner`, with the endpoint it names
    /// and `None` to follow nothing. Only the Local entry supplies it, so the
    /// packaged entry cannot follow anything by construction.
    pub follow_remote: Option<Box<dyn Fn(Option<String>) + Send>>,
}

impl std::fmt::Debug for LocalOutputHooks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The connector is a boxed callback with no Debug form; presence is
        // always `Some` on the Local entry (design D2). The host has no Debug
        // form either, so only its presence shows.
        f.debug_struct("LocalOutputHooks")
            .field("cast_connector", &"<callback>")
            .field("emby_session_output", &self.emby_session_output)
            .field(
                "output_devices",
                &self.output_devices.as_ref().map(|_| "<host>"),
            )
            .field("follow_remote", &"<callback>")
            .finish()
    }
}

impl DaemonRuntimeHooks {
    /// Hooks for a host with no tray, desktop session, or notification
    /// surface; `open_refusal` answers a request to open a window.
    #[must_use]
    pub fn headless(open_refusal: &'static str) -> Self {
        Self {
            on_player_ready: Box::new(|_| {}),
            on_tray_ready: Box::new(|_| None),
            open_command: Box::new(move |_| Err(open_refusal.to_string())),
            notify: Box::new(|_| {}),
            on_started: Box::new(|_| {}),
        }
    }
}

impl std::fmt::Debug for DaemonRuntimeHooks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // One-shot callbacks have no Debug form; presence is structural.
        f.debug_struct("DaemonRuntimeHooks")
            .field("on_player_ready", &"<callback>")
            .field("on_tray_ready", &"<callback>")
            .field("open_command", &"<callback>")
            .field("notify", &"<callback>")
            .field("on_started", &"<callback>")
            .finish()
    }
}
