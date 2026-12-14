//! The pinned-window facts a ctrl connection carries: the capability a Hello
//! advertises, and the pinned and hidden state a connection last reported.

/// `pinned-window` (add-gui-pin-window D12): only such a peer may report its
/// window pinned.
pub(crate) type PinnedWindow = crate::ctrl::Capability;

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
