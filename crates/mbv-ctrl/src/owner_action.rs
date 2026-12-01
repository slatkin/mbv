use serde::{Deserialize, Serialize};

/// An action the Owner process runs on request from the Tray or a CLI flag.
/// Each variant has its CLI flag in `cli_flag`; that is the only place a flag
/// string lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub enum OwnerAction {
    /// The Tray's Pin and Unpin: unpin an attached pinned GUI window, pin an
    /// unpinned one, or open a GUI window pinned when none is attached. The
    /// wire name predates the TUI Pin-swap removal and stays for
    /// compatibility; it no longer swaps a Client.
    #[serde(rename = "swap-panel")]
    SwapPanel,
    /// Start a fresh GUI Client window attached to this Owner, with no
    /// effect on any attached Client. The wire name predates the GUI Client
    /// and stays for compatibility.
    #[serde(rename = "open-terminal")]
    Open,
    /// Show or hide the newest pinned surface. The flag `--toggle` is the GUI
    /// binary's.
    #[serde(rename = "toggle-panel")]
    TogglePanel,
}

impl OwnerAction {
    /// The CLI flag that runs this action.
    #[must_use]
    pub fn cli_flag(self) -> &'static str {
        match self {
            OwnerAction::SwapPanel => "--swap-panel",
            OwnerAction::Open => "--open",
            OwnerAction::TogglePanel => "--toggle",
        }
    }

    /// Resolve a CLI flag to its action: the flag `cli_flag` names, or `None`.
    /// Every variant resolves, so the `mbv` binary answers for all three.
    #[must_use]
    pub fn from_cli_flag(flag: &str) -> Option<Self> {
        [Self::SwapPanel, Self::Open, Self::TogglePanel]
            .into_iter()
            .find(|action| action.cli_flag() == flag)
    }
}
