//! Whether the pinned window presents frames (`gui-pin-window` design D12).
//!
//! A hidden panel has no buffer on screen. The compositor sends no frame
//! callback to it, and the panel host drops every buffer the window attaches
//! while hidden. A frame presented then can stop the GPU driver for good: its
//! FIFO present waits for a frame callback or a buffer release that never
//! comes, so the event loop stops and a later show never runs. The window
//! therefore presents no frame while its panel is hidden, and it asks for a
//! fresh frame when the panel shows again.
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

/// What the current window does with frames after a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameGate {
    /// Whether the window presents the frames it draws.
    pub presents: bool,
    /// Whether the window asks for a fresh frame now: it was not presenting
    /// and it presents again.
    pub redraw: bool,
}

impl PanelVisibility {
    /// Records a toggle the host accepted: a shown panel hides, a hidden one
    /// shows.
    pub fn toggle(&mut self) {
        self.hidden = !self.hidden;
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
                tracing::debug!(target: "gui_pin", "a Pin shows the hidden panel first");
            }
            Err(error) => tracing::warn!(
                target: "gui_pin",
                reason = error.reason(),
                "the panel host refused to show the hidden panel for a Pin"
            ),
        }
    }

    /// The frame gate of a window that presented frames (`was_presenting`)
    /// and is now pinned or not. Only a pinned window with a hidden panel
    /// stops.
    #[must_use]
    pub fn gate(self, pinned: bool, was_presenting: bool) -> FrameGate {
        let presents = !(pinned && self.hidden);
        FrameGate {
            presents,
            redraw: presents && !was_presenting,
        }
    }
}

/// Applies the frame gate to the current window. Blitz still resolves the
/// document while `is_visible` is false; it only skips the present.
pub fn apply_frame_gate(
    visibility: PanelVisibility,
    pinned: bool,
    view: Option<&mut View<DioxusNativeWindowRenderer>>,
) {
    let Some(view) = view else {
        return;
    };
    let gate = visibility.gate(pinned, view.is_visible);
    view.is_visible = gate.presents;
    tracing::debug!(
        target: "gui_pin",
        presents = gate.presents,
        "the window frame gate is set"
    );
    if gate.redraw {
        view.request_redraw();
        tracing::debug!(target: "gui_pin", "the shown window asks for a fresh frame");
    }
}

#[cfg(test)]
mod tests;
