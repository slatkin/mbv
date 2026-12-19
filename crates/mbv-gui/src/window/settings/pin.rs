//! The pinned Panel-setting context the Settings screen reads (`gui-pin-window`
//! design D9, row 7.3). While the window is pinned, a Panel step asks the pure
//! helper in `window::pin::panel_settings` what to save. This adapter supplies
//! the live inputs that helper takes: the pin state, the `[panel]` config the
//! window's sections carry, and the panel host.

use std::rc::Rc;

use dioxus_native::prelude::*;
use mbv_ui_model::settings::SettingKey;

use crate::window::pin::host::PinAvailability;
use crate::window::pin::panel_settings::{PanelSettingOutcome, pinned_panel_setting};
use crate::window::pin::state::PinState;
use crate::window::sections::Sections;

/// The live inputs a pinned Panel step reads. A clone shares the signals and
/// the host, so the Settings store and the window hold one set of facts.
#[derive(Clone)]
pub struct PinnedSettings {
    pin: Signal<PinState>,
    sections: Sections,
    host: Option<Rc<PinAvailability>>,
}

impl std::fmt::Debug for PinnedSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PinnedSettings")
            .field("pin", &self.pin.peek().clone())
            .finish_non_exhaustive()
    }
}

impl PinnedSettings {
    /// The adapter over the window's pin state, its sections, and the panel
    /// host context the launch provides (`None` when no context is provided).
    #[must_use]
    pub fn new(
        pin: Signal<PinState>,
        sections: Sections,
        host: Option<Rc<PinAvailability>>,
    ) -> Self {
        Self {
            pin,
            sections,
            host,
        }
    }

    /// Intercept one Panel step (design D9). Returns `None` when the window is
    /// unpinned, no panel host is available, or the step does not reach the
    /// pinned helper; the caller then sends its ordinary step. The `[panel]`
    /// config is read live from the sections, so the step starts from the
    /// config the window last received.
    #[must_use]
    pub fn step(&self, key: SettingKey, delta: i32) -> Option<PanelSettingOutcome> {
        let PinState::Pinned { view, .. } = *self.pin.peek() else {
            return None;
        };
        let Some(PinAvailability::Available(host)) = self.host.as_deref() else {
            return None;
        };
        let config = self.sections.panel.peek().config.clone();
        pinned_panel_setting(key, &config, delta, view, &**host)
    }
}
