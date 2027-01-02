//! The window channel and the core link (D4 of `replace-tauri-with-blitz`):
//! one channel carries everything that reaches the window's Dioxus tree from
//! outside it, and [`CoreLink`] holds the core's channel as the window's
//! context value, with one method per command. The one fact that
//! does not travel it is a resize's layout size, which the launch copy writes
//! into the tree directly so that it lands before the frame that resolves at
//! the new size (`window::layout::ViewportSize`, D9).

use std::sync::{Arc, Mutex};

use dioxus_native::prelude::Callback;
use futures_channel::mpsc::{UnboundedReceiver, UnboundedSender};
use mbv_client_core::WindowVideoCoreRequest;
use mbv_ui_msg::KeyEvent;

use crate::bridge::intent::{
    GuiHeroIntent, GuiListIntent, GuiPointerAct, GuiPointerGesture, GuiSummaryIntent,
};
use crate::bridge::keys::KeyTarget;
use crate::bridge::layout::{LayoutReport, RegionTarget};
use crate::bridge::library::GuiLibraryCommand;
use crate::bridge::playlists::GuiPlaylistsCommand;
use crate::bridge::sections::GuiSectionBatch;
use crate::bridge::settings::GuiSettingsCommand;
use crate::core_thread::{CoreInput, CoreInputSender};
use crate::gui_core::{GuiPinCommand, GuiReaderCommand, GuiSnapcastCommand};
use crate::window::clock::TimerId;
use crate::window::net::ArtEvent;

/// One event that reaches the window's Dioxus tree from outside it (D4).
#[derive(Debug)]
pub enum WindowEvent {
    /// A section batch from the core thread (D4). The batch is the Rust
    /// value; no wire encoding runs.
    Batch(Box<GuiSectionBatch>),
    /// The core's quit edge (D4): the root answers with the shell's close.
    Quit,
    /// An art route answer (D7): the natural size of a found source, or the
    /// failure of a missed one.
    Art(ArtEvent),
    /// A timer the clock (D10) passed: the id routes it to the surface that
    /// asked for it.
    Timer(TimerId),
    /// The window resized or its scale factor changed (D5, D9): the scale
    /// factor the art caps divide by (D7) is the drain's. The layout size does
    /// not travel here — the launch copy writes it into the tree before the
    /// frame that resolves at the new size (D9), because a channel hop lands a
    /// turn after that resolve.
    Viewport,
    /// The window lost its keyboard focus (`gui-pin-window` design D5). `guarded`
    /// is set while the re-dock guard holds, so the loss is one the GUI's own
    /// re-dock caused.
    FocusLost { guarded: bool },
    /// A re-dock the panel host accepted and the re-create completed
    /// (`gui-pin-window` design D5, step 4). The drain commits the pin state
    /// from it; the shell sends it only after the new window is in place.
    PinCommitted { pinned: bool },
    /// The panel's hidden state after the window's own show or hide (`gui-pin-window`
    /// design D12). The window sends it after each accepted toggle and after a Pin's
    /// show, so the core reports the state the Owner's Tray reads.
    PanelVisibility { hidden: bool },
    /// The Owner's toggle fact, forwarded by the core thread (`gui-pin-window`
    /// design D12). A pinned window hides or shows its panel through the host;
    /// an unpinned window ignores it.
    TogglePinnedWindow,
    /// The Owner's pin request, forwarded by the core thread (`gui-pin-window`
    /// design D13). The window re-docks as a header press does, and does nothing
    /// when its state already matches `pinned`.
    SetPinnedWindow { pinned: bool },
    /// The Owner's request that the window host the mpv core of a video
    /// playback run, forwarded by the core thread (`add-gui-inline-video`
    /// design D7). The drain hands it to the shell, which starts the route on
    /// the main thread, and the answer names the run and crosses back on
    /// [`CoreLink`].
    WindowVideoCoreRequest(WindowVideoCoreRequest),
    /// The daemon-lost edge: the Owner link is gone, so the Client stops the
    /// window's video route and returns the stage to the still
    /// (`add-gui-inline-video` design D7).
    StopVideoRoute,
    /// The Owner's request that this window come forward, forwarded by the
    /// core thread (`add-gui-inline-video` design D16, D19). `activation_token`
    /// is the token the launch that asked read from `XDG_ACTIVATION_TOKEN`, and
    /// `None` asks the compositor for attention instead.
    FocusWindow { activation_token: Option<String> },
}

/// The window channel's sender, cloned by every producer (D4).
pub type WindowEventSender = UnboundedSender<WindowEvent>;

/// The receiver the root's drain task takes once (D4). Producers hold
/// senders from before the tree builds, so the receiver travels in a slot
/// and the first caller takes it.
#[derive(Clone, Debug)]
pub struct EventSlot(Arc<Mutex<Option<UnboundedReceiver<WindowEvent>>>>);

impl EventSlot {
    /// A slot that holds `receiver` until the first [`EventSlot::take`].
    #[must_use]
    pub fn new(receiver: UnboundedReceiver<WindowEvent>) -> Self {
        Self(Arc::new(Mutex::new(Some(receiver))))
    }

    /// The receiver, for the first caller only.
    #[must_use]
    pub fn take(&self) -> Option<UnboundedReceiver<WindowEvent>> {
        self.0.lock().ok()?.take()
    }
}

/// The core thread's channel as the window holds it (D4): every
/// command is a method, and each push is the command's whole body. A failed
/// send means the core thread is gone — the window's close ended it — so the
/// input logs its drop, as a full channel does.
#[derive(Clone, Debug)]
pub struct CoreLink {
    core: CoreInputSender,
}

impl CoreLink {
    /// A link over `core`, the input sender the core thread's attach outcome
    /// carries.
    #[must_use]
    pub fn new(core: CoreInputSender) -> Self {
        Self { core }
    }

    /// The `key` command (D4): the already-translated neutral chord, with the
    /// panel the window's pointer resolved for it (design D2 of
    /// `gui-pointer-target-interaction`). The input layer (D8) builds both from
    /// the Dioxus key event and the key router's answer.
    pub fn key(&self, key: KeyEvent, target: KeyTarget) {
        self.push(CoreInput::Key { key, target }, "key");
    }

    /// The pointer-activity command (D8): a pointer event that names no
    /// target — a move, a release, a cancel, a leave, or a wheel. Its one
    /// effect is the prefix-mode disarm every pointer event applies.
    pub fn pointer_activity(&self) {
        self.push(CoreInput::PointerActivity, "pointer_activity");
    }

    /// The outside-press command (D8): a press or right press the window root
    /// received and no control claimed. It disarms prefix mode and closes an
    /// open overlay, if any.
    pub fn outside_press(&self) {
        self.push(CoreInput::OutsidePress, "outside_press");
    }

    /// The `report_layout` command (D4): the report applies to the Surface
    /// state's capacity; it marks no section and forces no batch.
    pub fn layout(&self, report: LayoutReport) {
        self.push(CoreInput::Layout(report), "layout");
    }

    /// The `library` command (D4): the window's semantic request converts to
    /// the neutral command here, with `into`.
    pub fn library(&self, command: GuiLibraryCommand) {
        self.push(CoreInput::Library(command.into()), "library");
    }

    /// The `settings` command (D4): a request this build cannot address — a
    /// setting name no key declares — logs and drops,
    /// does.
    pub fn settings(&self, command: GuiSettingsCommand) {
        if let Some(command) = crate::bridge::settings::neutral(command) {
            self.push(CoreInput::Settings(command), "settings");
        } else {
            tracing::debug!(
                target: "gui_commands",
                "the settings command names no setting this build declares; the request drops"
            );
        }
    }

    /// The `playlists` command: the Playlists screen's semantic request.
    pub fn playlists(&self, command: GuiPlaylistsCommand) {
        self.push(
            CoreInput::Playlists(crate::bridge::playlists::neutral(command)),
            "playlists",
        );
    }

    /// The `snapcast` command: the Snapcast screen's semantic request, which
    /// the top bar's Snapcast route sends.
    pub fn snapcast(&self, command: GuiSnapcastCommand) {
        self.push(CoreInput::Snapcast(command), "snapcast");
    }

    /// The `reader` command (design D8 of `add-opds-ebook-reader`): one reading
    /// position the reader reported, or the close that drops the open book.
    pub fn reader(&self, command: GuiReaderCommand) {
        self.push(CoreInput::Reader(command), "reader");
    }

    /// One neutral list act (design D7 of `gui-component-architecture`): the
    /// window sends the list and the row identity, never a destination.
    pub fn list(&self, intent: GuiListIntent) {
        self.push(CoreInput::List(intent), "list");
    }

    /// One neutral Hero act (design D7): the window sends the Hero's list and
    /// the act, never a destination.
    pub fn hero(&self, intent: GuiHeroIntent) {
        self.push(CoreInput::Hero(intent), "hero");
    }

    /// One summary-panel act (design D1 of `library-summary-panel`): the window
    /// sends the act alone, because the panel paints for the destination the
    /// window shows.
    pub fn summary(&self, intent: GuiSummaryIntent) {
        self.push(CoreInput::Summary(intent), "summary");
    }

    /// The rename dialog's commit answer (change
    /// `filesystem-item-rename-delete`, task 3.1, design D5): the name the
    /// field holds and the dialog's request id, so a stale commit drops.
    pub fn commit_filesystem_rename(&self, request_id: u64, name: String) {
        self.push(
            CoreInput::CommitFilesystemRename { request_id, name },
            "commit_filesystem_rename",
        );
    }

    /// The rename dialog's cancel answer (design D5): the dialog's request id,
    /// so a stale cancel drops.
    pub fn cancel_filesystem_rename(&self, request_id: u64) {
        self.push(
            CoreInput::CancelFilesystemRename { request_id },
            "cancel_filesystem_rename",
        );
    }

    /// One pointer act (design D8): the component sends the semantic target
    /// it painted and the gesture, never a point.
    pub fn pointer_act(&self, act: GuiPointerAct) {
        self.push(CoreInput::PointerAct(act), "pointer_act");
    }

    /// The `sync` command (D4): the window asks for a full snapshot once its
    /// section listener is subscribed.
    pub fn sync(&self) {
        self.push(CoreInput::Sync, "sync");
    }

    /// The pin command (`gui-pin-window` design D10): a refused host answer,
    /// which the core shows as a toast, or the pin state an accepted re-dock
    /// committed.
    pub fn pin(&self, command: GuiPinCommand) {
        self.push(CoreInput::Pin(command), "pin");
    }

    /// Report whether the window can host a video run's mpv core
    /// (`add-gui-inline-video` design D7, D8): `true` once the renderer runs on
    /// the GL backend, `false` when the window closes.
    pub fn video_route_available(&self, available: bool) {
        self.push(
            CoreInput::WindowVideoRoute { available },
            "video_route_available",
        );
    }

    /// Answer the Owner's request that this window host `run`'s mpv core
    /// (`add-gui-inline-video` design D7): `Ok(())` when the route's core lives
    /// and its IPC socket listens, `Err(reason)` with the text the Owner fails
    /// the run with.
    pub fn reply_window_video_core(&self, run: u64, result: Result<(), String>) {
        self.push(
            CoreInput::WindowVideoCoreReply { run, result },
            "reply_window_video_core",
        );
    }

    /// Push one input into the core thread's queue (D4).
    fn push(&self, input: CoreInput, command: &'static str) {
        if self.core.send(input).is_err() {
            tracing::warn!(
                target: "gui_commands",
                command,
                "the core thread is gone; the input drops"
            );
        }
    }
}

/// The press one painted control sends (design D8, task 10.4): the control
/// names the target it painted, and the core runs the per-target handling the
/// hit map reaches today, so no point is resolved for it. A control that sends
/// its act reports no region: the core has no dedupe, and a region beside the
/// act would let the hit map dispatch the same press a second time. A tree with
/// no link — a headless test paints none — sends nothing.
pub(in crate::window) fn press_act(
    link: Option<CoreLink>,
    target: RegionTarget,
) -> Option<Callback<()>> {
    let link = link?;
    Some(Callback::new(move |()| {
        link.pointer_act(GuiPointerAct {
            target: target.clone(),
            gesture: GuiPointerGesture::Press,
        });
    }))
}

/// The slide one painted slider sends: the target it painted and the absolute
/// value the pointer named on the slider's own range, so the core runs the
/// per-target handling the press path runs. A tree with no link sends nothing.
pub(in crate::window) fn slide_act(
    link: Option<CoreLink>,
    target: RegionTarget,
) -> Option<Callback<i64>> {
    let link = link?;
    Some(Callback::new(move |value: i64| {
        link.pointer_act(GuiPointerAct {
            target: target.clone(),
            gesture: GuiPointerGesture::Slide(value),
        });
    }))
}
