//! Whether the pinned window presents frames (`gui-pin-window` design D12).
//!
//! A hidden panel has no buffer on screen. The compositor sends no frame
//! callback to it, and the panel host drops every buffer the window attaches
//! while hidden. A frame presented then can stop the GPU driver for good: its
//! FIFO present waits for a frame callback or a buffer release that never
//! comes, so the event loop stops and a later show never runs. The window
//! therefore presents no frame while its panel is hidden.
//!
//! A show requests no frame of its own. The host re-maps the panel with a
//! commit that carries no buffer, and a layer surface that re-maps must wait
//! for its configure before it accepts a buffer (wlr-layer-shell: the client
//! "can re-map the surface ... waiting for a configure event"). The window's
//! first frame after a show follows that configure, which winit reports as a
//! redraw request. A frame attached before the configure is a client error:
//! the compositor closes the panel's connection (live run 2026-12-01 09:12:33:
//! a show drew at once, and the event loop failed with EPIPE 5 ms later).
//!
//! The host has no visibility query, so the window derives the fact from the
//! toggles the host accepted. The host keeps its hidden flag when the panel
//! window ends, and this state does too: an unpinned window always presents,
//! and a Pin shows a hidden panel before it opens the new one.

use blitz_shell::View;
use dioxus_native::DioxusNativeWindowRenderer;

use super::host::PanelHost;

/// The panel's visibility as the accepted toggles left it. A panel starts
/// shown.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PanelVisibility {
    hidden: bool,
}

impl PanelVisibility {
    /// Records a toggle the host accepted: a shown panel hides, a hidden one
    /// shows.
    pub fn toggle(&mut self) {
        self.hidden = !self.hidden;
    }

    /// Whether the panel is hidden, as the accepted toggles left it. The window
    /// reports it to the core, which reports it to the Owner.
    #[must_use]
    pub fn hidden(self) -> bool {
        self.hidden
    }

    /// Shows a hidden panel before a Pin opens a new one (spec "A hidden pinned
    /// window keeps its state": a Pin shows the window). With no panel window
    /// open, the host's toggle only clears its hidden flag. A refusal keeps
    /// the flag on both sides, so the gate still matches the host.
    pub fn show_before_pin(&mut self, host: &dyn PanelHost) {
        if !self.hidden {
            return;
        }
        match host.toggle() {
            Ok(()) => {
                self.hidden = false;
                tracing::info!(target: "gui_pin", "a Pin shows the hidden panel first");
            }
            Err(error) => tracing::warn!(
                target: "gui_pin",
                reason = error.reason(),
                "the panel host refused to show the hidden panel for a Pin"
            ),
        }
    }

    /// Whether a window presents its frames. Only a pinned window with a hidden
    /// panel stops.
    #[must_use]
    pub fn presents(self, pinned: bool) -> bool {
        !(pinned && self.hidden)
    }
}

/// Applies the frame gate to the current window. Blitz still resolves the
/// document while `is_visible` is false; it only skips the present. The gate
/// requests no redraw: see the module documentation for why a show waits for
/// the compositor's configure.
pub fn apply_frame_gate(
    visibility: PanelVisibility,
    pinned: bool,
    view: Option<&mut View<DioxusNativeWindowRenderer>>,
) {
    let Some(view) = view else {
        return;
    };
    let presents = visibility.presents(pinned);
    view.is_visible = presents;
    tracing::info!(target: "gui_pin", presents, "the window frame gate is set");
}

#[cfg(test)]
mod tests;
