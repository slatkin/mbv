//! The pinned-window facts a ctrl connection carries: the capability a Hello
//! advertises, and the pinned and hidden state a connection last reported.

/// Whether one Hello advertised `pinned-window` (add-gui-pin-window D12). A
/// state rather than a bool, like [`NamedQueues`], keeps
/// [`PeerHelloCapabilities`] under the excessive-bools lint.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum PinnedWindow {
    /// The peer did not advertise `pinned-window`.
    #[default]
    Unsupported,
    /// The peer advertised `pinned-window`.
    Supported,
}

impl PinnedWindow {
    /// The capability a Hello advertised.
    pub(crate) fn of(advertised: bool) -> Self {
        if advertised {
            Self::Supported
        } else {
            Self::Unsupported
        }
    }

    /// Whether this peer may report its window pinned.
    pub(crate) fn is_supported(self) -> bool {
        self == Self::Supported
    }
}

/// The pinned and hidden state a connection last reported (add-gui-pin-window
/// D12, local-daemon-tray Show/Hide). A state rather than two bools, so a hidden
/// fact never exists without a pinned one. It ends with the connection, so a new
/// pinned surface always starts shown.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum ReportedPinnedWindow {
    /// The window did not report pinned, or reported unpinned.
    #[default]
    Unpinned,
    /// The window reported pinned and its panel shown.
    Shown,
    /// The window reported pinned and its panel hidden.
    Hidden,
}

impl ReportedPinnedWindow {
    pub(super) fn from_report(pinned: bool, hidden: bool) -> Self {
        match (pinned, hidden) {
            (false, _) => Self::Unpinned,
            (true, false) => Self::Shown,
            (true, true) => Self::Hidden,
        }
    }

    pub(super) fn is_pinned(self) -> bool {
        self != Self::Unpinned
    }
}
