//! The pinwin adapter for `PanelHost` (`add-gui-pin-window` design D2, D3).
//! It maps the GUI-side panel types to pinwin's `embed` types and forwards each
//! control call to one `pinwin::embed::Host`. The mapping is the only logic
//! here. The boundary needs the real compositor, so it has no unit test; the
//! manual run covers it.

use std::num::NonZeroU32;

use pinwin::embed as pw;

use super::host::{Edge, Gutters, PanelError, PanelHost, PanelOptions, Reserve};

#[derive(Debug)]
/// A `PanelHost` over one pinwin panel host. `main.rs` starts the host and
/// hands it over. Dropping this value ends the panel thread.
pub struct PinwinHost {
    host: pw::Host,
}

impl PinwinHost {
    /// Wraps a started pinwin host.
    #[must_use]
    pub fn new(host: pw::Host) -> Self {
        Self { host }
    }
}

impl PanelHost for PinwinHost {
    fn open_panel(&self, options: &PanelOptions) -> Result<(), PanelError> {
        self.host
            .open_panel(panel_options(options))
            .map_err(PanelError::from)
    }

    fn release_panel(&self) -> Result<(), PanelError> {
        self.host.release_panel().map_err(PanelError::from)
    }

    fn set_size(&self, px: u32, reserve: Reserve, tween_ms: Option<u32>) -> Result<(), PanelError> {
        self.host
            .set_size(px, reserve_mode(reserve), tween_ms)
            .map_err(PanelError::from)
    }

    fn set_edge(&self, edge: Edge) -> Result<(), PanelError> {
        self.host
            .set_edge(edge_value(edge))
            .map_err(PanelError::from)
    }

    fn set_gutters(&self, gutters: Gutters) -> Result<(), PanelError> {
        self.host
            .set_gutters(gutters_value(gutters))
            .map_err(PanelError::from)
    }

    fn set_reserve(&self, reserve: Reserve) -> Result<(), PanelError> {
        self.host
            .set_reserve(reserve_mode(reserve))
            .map_err(PanelError::from)
    }

    fn toggle(&self) -> Result<(), PanelError> {
        self.host.toggle().map_err(PanelError::from)
    }

    fn output_size(&self) -> Option<(u32, u32)> {
        self.host.output_size()
    }

    fn cropped(&self) -> bool {
        self.host.cropped()
    }

    fn on_crop_change(&self, listener: Box<dyn Fn(bool) + Send + 'static>) {
        self.host.on_crop_change(listener);
    }
}

/// The pinwin options for a GUI-side `PanelOptions`. The tween is always set,
/// so pinwin never picks its own duration for a GUI-owned value.
fn panel_options(options: &PanelOptions) -> pw::PanelOptions {
    pw::PanelOptions {
        edge: edge_value(options.edge),
        size_px: options.size_px,
        reserve: reserve_mode(options.reserve),
        focus_ring: focus_ring(options.focus_ring),
        gutters: gutters_value(options.gutters),
        tween_ms: Some(options.tween_ms),
    }
}

/// The focus ring as pinwin's setting. `None`, and a width of zero, draw no
/// ring.
fn focus_ring(ring: Option<(u8, u8, u8, u32)>) -> pw::FocusRing {
    let Some((red, green, blue, width)) = ring else {
        return pw::FocusRing::Off;
    };
    match NonZeroU32::new(width) {
        Some(width) => pw::FocusRing::On {
            color: pw::Rgb::new(red, green, blue),
            width,
        },
        None => pw::FocusRing::Off,
    }
}

const fn edge_value(edge: Edge) -> pw::Edge {
    match edge {
        Edge::Left => pw::Edge::Left,
        Edge::Right => pw::Edge::Right,
    }
}

const fn reserve_mode(reserve: Reserve) -> pw::Reserve {
    match reserve {
        Reserve::Push => pw::Reserve::Push,
        Reserve::Cover => pw::Reserve::Cover,
        Reserve::None => pw::Reserve::None,
    }
}

/// pinwin takes the gutters as left, right, top, bottom. The GUI-side type
/// names them top, bottom, left, right, so the order is mapped here.
const fn gutters_value(gutters: Gutters) -> pw::Gutters {
    pw::Gutters::new(gutters.left, gutters.right, gutters.top, gutters.bottom)
}

/// A refused control, with pinwin's reason text.
impl From<pw::PanelError> for PanelError {
    fn from(error: pw::PanelError) -> Self {
        Self::new(error.to_string())
    }
}
