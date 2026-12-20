//! The neutral facts the Clients differ on (design D6a). The core names no
//! Client: wherever the TUI and the GUI Client behave differently, the core
//! reads one of these capabilities instead of a Client-kind flag.

/// One thing a Client presents. The core never names a Client.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClientCapability {
    /// The Client may present one panel only, and hides an empty queue
    /// column in its two-panel layout (TUI: yes, GUI: no).
    TerminalPanelRules,
    /// The Client paints the visualizer and the visual-slot hide control
    /// (TUI: yes, GUI: no).
    VisualSlotControls,
    /// The Client shows one queue entry at a time that the user picks: a
    /// Named queue or the peer's queue (TUI: no, GUI: yes).
    ShownQueueEntries,
    /// The Client paints the transport chips, the seek-10/30 controls, the
    /// playback-target chooser, and moves queue rows by key (TUI: no,
    /// GUI: yes).
    TransportChipKeys,
    /// The Client reports whether its pinned window is shown (`ReportPinnedWindow`)
    /// and receives the pinned-window toggle fact (`TogglePinnedWindow`) from the
    /// local Owner. Its Hello claims `pinned-window` on the local Owner link only.
    PinnedWindow,
    /// The Client's window can host the mpv core of a video playback run, so it
    /// offers the route and answers the Owner's core request. Its Hello claims
    /// `window-video-route` on the local Owner link only, so the Owner keeps
    /// spawning its own mpv child for every other Client.
    WindowVideoRoute,
    /// The Client *is* the one GUI window: its Hello claims `single-gui-window`
    /// on the local Owner link, so the Owner refuses a second one over it and
    /// forwards a launch's focus request to it (add-gui-inline-video D16).
    SingleGuiWindow,
    /// The Client shows this machine's output devices and moves mbv's streams
    /// between them. Its Hello claims `output-devices` on the local Owner link
    /// only (output-priority D6, D9), so another machine's Owner never sends
    /// its own sinks as this machine's.
    OutputDevices,
}

impl ClientCapability {
    /// The bit this capability owns in `ClientCapabilities`.
    const fn bit(self) -> u8 {
        match self {
            Self::TerminalPanelRules => 1 << 0,
            Self::VisualSlotControls => 1 << 1,
            Self::ShownQueueEntries => 1 << 2,
            Self::TransportChipKeys => 1 << 3,
            Self::PinnedWindow => 1 << 4,
            Self::WindowVideoRoute => 1 << 5,
            Self::SingleGuiWindow => 1 << 6,
            Self::OutputDevices => 1 << 7,
        }
    }
}

/// The capabilities of this Client. Each Client builds its own value: the
/// default holds none of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClientCapabilities(u8);

impl ClientCapabilities {
    /// No capabilities.
    #[must_use]
    pub const fn empty() -> Self {
        Self(0)
    }

    /// This set plus `capability`.
    #[must_use]
    pub const fn with(self, capability: ClientCapability) -> Self {
        Self(self.0 | capability.bit())
    }

    /// This set without `capability`.
    #[must_use]
    pub const fn without(self, capability: ClientCapability) -> Self {
        Self(self.0 & !capability.bit())
    }

    /// Whether this set holds `capability`.
    #[must_use]
    pub const fn has(self, capability: ClientCapability) -> bool {
        self.0 & capability.bit() != 0
    }
}
