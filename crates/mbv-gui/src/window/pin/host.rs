//! The GUI side of the panel host seam (design D2, D3). The pin logic calls
//! only `PanelHost`: the control methods, the panel's options, and the refusal
//! type. `pinwin_host::PinwinHost` implements the trait. `main.rs` passes
//! `PinAvailability::Unavailable` when no host starts, which hides the Pin
//! control.

use std::fmt;

/// The screen edge the panel docks to. mbv docks only to the side edges.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Left,
    Right,
}

/// How the panel's width sits against the windows beside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reserve {
    /// The panel keeps its width clear, so other windows stay off it.
    Push,
    /// The panel floats over other windows and holds the strip that an earlier
    /// `Push` reserved.
    Cover,
    /// The panel floats over other windows and reserves no strip, releasing
    /// any strip an earlier `Push` held.
    None,
}

/// The four gaps, in logical pixels, between the panel and the screen edges.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gutters {
    pub top: i32,
    pub bottom: i32,
    pub left: i32,
    pub right: i32,
}

/// The options a panel opens with (design D2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PanelOptions {
    pub edge: Edge,
    pub size_px: u32,
    pub reserve: Reserve,
    /// The focus ring as `(red, green, blue, width_px)`, or `None` for no ring.
    pub focus_ring: Option<(u8, u8, u8, u32)>,
    pub gutters: Gutters,
    pub tween_ms: u32,
}

/// A refused panel control, carrying the host's reason text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelError {
    reason: String,
}

impl PanelError {
    /// Builds a refusal from the host's reason text.
    #[must_use]
    pub fn new(reason: impl Into<String>) -> Self {
        Self {
            reason: reason.into(),
        }
    }

    /// The host's reason text.
    #[must_use]
    pub fn reason(&self) -> &str {
        &self.reason
    }
}

impl fmt::Display for PanelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.reason)
    }
}

impl std::error::Error for PanelError {}

/// The control surface of one panel host (design D2). Every method returns
/// after validation and never exits the process or panics across the API.
pub trait PanelHost {
    /// Arms one panel: the next toplevel the client opens docks with `options`.
    fn open_panel(&self, options: &PanelOptions) -> Result<(), PanelError>;

    /// Disarms the panel: the next toplevel passes through.
    fn release_panel(&self) -> Result<(), PanelError>;

    /// Sets the panel's width, its reserve, and the tween length. `None`
    /// leaves the tween to the host.
    fn set_size(&self, px: u32, reserve: Reserve, tween_ms: Option<u32>) -> Result<(), PanelError>;

    fn set_edge(&self, edge: Edge) -> Result<(), PanelError>;

    fn set_gutters(&self, gutters: Gutters) -> Result<(), PanelError>;

    fn set_reserve(&self, reserve: Reserve) -> Result<(), PanelError>;

    /// Hides or shows the already-open panel. The pin stays set, so the host
    /// moves only the panel's surface (`gui-pin-window` design D12).
    fn toggle(&self) -> Result<(), PanelError>;

    /// The logical size of the panel's output, once the host knows it.
    fn output_size(&self) -> Option<(u32, u32)>;

    /// Whether the host crops the panel's surface now (`add-gui-inline-video`
    /// design D9): a width change's tween crops it while it runs, and a crop
    /// does not cut a child surface. A host that crops nothing keeps the panel
    /// whole and reports `false`.
    fn cropped(&self) -> bool {
        false
    }

    /// Sets the listener called at each change of [`PanelHost::cropped`]
    /// (`add-gui-inline-video` design D9). It runs on the host's own thread, so
    /// it returns quickly and calls nothing on the host. A host that crops
    /// nothing calls it never.
    fn on_crop_change(&self, _listener: Box<dyn Fn(bool) + Send + 'static>) {}
}

/// Whether the GUI has a panel host. `Unavailable` hides the Pin control.
pub enum PinAvailability {
    Available(Box<dyn PanelHost>),
    Unavailable,
}

impl fmt::Debug for PinAvailability {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Available(_) => f.write_str("Available"),
            Self::Unavailable => f.write_str("Unavailable"),
        }
    }
}
