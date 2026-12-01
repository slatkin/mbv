use serde::{Deserialize, Serialize};

/// An action the Owner process runs on request from the Tray or a CLI flag.
/// Each variant has exactly one CLI flag; `cli_flag`, `help`, `from_cli_flag`,
/// and `ALL` are the only places a flag string lives. A variant outside `ALL`
/// has its flag owned by another binary (see `TogglePanel`).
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
    /// binary's. `mbv-tui` keeps its own direct pinwin `--toggle`, so this
    /// variant stays out of `ALL` and `from_cli_flag` never returns it.
    #[serde(rename = "toggle-panel")]
    TogglePanel,
}

impl OwnerAction {
    /// Every Owner action that `mbv-tui` lists and resolves, in help-listing
    /// order. Hand-kept: a variant missing from this list has no `mbv-tui`
    /// flag and no help row. `TogglePanel` is left out on purpose: `mbv-tui`
    /// help and flag lookup must keep its direct pinwin `--toggle`, and the
    /// GUI binary sends `TogglePanel` for its own `--toggle`.
    pub const ALL: &'static [OwnerAction] = &[OwnerAction::SwapPanel, OwnerAction::Open];

    /// The one `mbv-tui` CLI flag that runs this action.
    #[must_use]
    pub fn cli_flag(self) -> &'static str {
        match self {
            OwnerAction::SwapPanel => "--swap-panel",
            OwnerAction::Open => "--open",
            OwnerAction::TogglePanel => "--toggle",
        }
    }

    /// One-line help text shown by `mbv-tui --help`.
    #[must_use]
    pub fn help(self) -> &'static str {
        match self {
            OwnerAction::SwapPanel => {
                "pin or unpin the GUI window (opens it pinned if none is open)"
            }
            OwnerAction::Open => "open the mbv window",
            OwnerAction::TogglePanel => "show or hide the pinned window",
        }
    }

    /// Resolve a CLI flag to its action. Searches [`OwnerAction::ALL`], so a
    /// flag with no `ALL` entry is unreachable from the CLI.
    #[must_use]
    pub fn from_cli_flag(flag: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .copied()
            .find(|action| action.cli_flag() == flag)
    }
}
