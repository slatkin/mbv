//! The panel options a Pin press opens the panel with (`gui-pin-window` design
//! D5, step 1). The document computes them from its own state at the press, so
//! the shell only executes them. A pin always targets the Queue view.

use mbv_config::PanelConfig;

use super::host::{PanelHost, PanelOptions};
use super::size_effect::{PinnedSizeSettings, queue_request};
use super::state::PinState;
use crate::bridge::frame::GuiPanelToggles;
use crate::gui_core::GuiPinCommand;
use crate::window::launch::RedockEvent;
use crate::window::resize::DraggedWidths;

/// The tween length, in milliseconds, when the pinned rule leaves it to the
/// host (a right dock, `pinned_tween` returns `None`): the panel's own default
/// (design D6).
pub const PANEL_DEFAULT_TWEEN_MS: u32 = 200;

/// The options a Pin press opens the panel with, or `None` for an Unpin, which
/// releases the panel and carries none. The width is the Queue view's, read
/// from the stored dragged width, so the panel opens at the width the user set.
#[must_use]
pub fn redock_options(
    pinned: bool,
    toggles: &GuiPanelToggles,
    dragged: &DraggedWidths,
    panel: &PanelConfig,
) -> Option<PanelOptions> {
    pinned.then(|| pin_options(toggles, dragged, panel))
}

/// The options a Pin opens the panel with: always present, because the Queue
/// view's size needs no host output.
fn pin_options(
    toggles: &GuiPanelToggles,
    dragged: &DraggedWidths,
    panel: &PanelConfig,
) -> PanelOptions {
    let settings = PinnedSizeSettings::from_panel(panel);
    let request = queue_request(toggles, dragged, settings);
    PanelOptions {
        edge: settings.edge,
        size_px: request.px,
        reserve: request.reserve,
        focus_ring: focus_ring(panel),
        gutters: settings.gutters,
        tween_ms: request.tween_ms.unwrap_or(PANEL_DEFAULT_TWEEN_MS),
    }
}

/// The re-dock a Pin or Unpin asks for: the same request a header press sends,
/// with the options computed from the state the press reads (design D5 step 1).
/// The header press and the Owner's `SetPinnedWindow` (design D13) both build it
/// here, so the options math has one owner.
#[must_use]
pub fn redock_event(
    pinned: bool,
    toggles: &GuiPanelToggles,
    dragged: &DraggedWidths,
) -> RedockEvent {
    if pinned {
        RedockEvent::Pin(pin_options(toggles, dragged, &toggles.config))
    } else {
        RedockEvent::Unpin
    }
}

/// Whether an Owner pin request (`SetPinnedWindow`, design D13) changes the
/// window. A request the window already satisfies does nothing: pin while pinned,
/// or unpin while unpinned.
#[must_use]
pub fn set_pin_changes(state: PinState, pinned: bool) -> bool {
    matches!(state, PinState::Unpinned) == pinned
}

/// The focus ring the `[panel]` accent draws, as `(red, green, blue, width_px)`,
/// or `None` while the accent is off.
fn focus_ring(panel: &PanelConfig) -> Option<(u8, u8, u8, u32)> {
    if !panel.accent {
        return None;
    }
    let [red, green, blue] = panel.accent_color.0;
    Some((red, green, blue, u32::from(panel.accent_width.get())))
}

/// Runs the panel-host call a re-dock event asks for (`gui-pin-window` design
/// D5, step 2). A Pin opens the panel with the options the document computed at
/// the press; an Unpin releases it. The shell executes the call; it computes no
/// options itself. An accepted call answers `Pinned` with the state it set; a
/// refusal answers `Refused` with the host's reason. The caller leaves the window
/// and the pin state as they were on a refusal.
pub fn apply_pin_request(
    host: &dyn PanelHost,
    redock: &RedockEvent,
) -> Result<GuiPinCommand, GuiPinCommand> {
    let result = match redock {
        RedockEvent::Pin(options) => host.open_panel(options),
        RedockEvent::Unpin => host.release_panel(),
    };
    match result {
        Ok(()) => Ok(GuiPinCommand::Pinned(redock.pinned())),
        Err(error) => Err(GuiPinCommand::Refused {
            reason: error.reason().to_owned(),
        }),
    }
}
