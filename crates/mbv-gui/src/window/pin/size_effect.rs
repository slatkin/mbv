//! The root effect that keeps the pinned window's width on the host (design D6).
//! The pure request and the send-on-change rule live here, so the host sees
//! one `set_size` per change; the hook only reads the signals and calls them.

use std::rc::Rc;

use dioxus_native::prelude::*;
use mbv_config::{PanelConfig, PanelSide};
use num_traits::ToPrimitive;

use super::host::{Edge, Gutters, PanelError, PanelHost, PinAvailability, Reserve};
use super::state::{
    PinState, PinnedView, full_view_width, pinned_reserve, pinned_tween, queue_view_width,
};
use crate::bridge::frame::GuiPanelToggles;
use crate::window::resize::{DraggedWidths, PanelWidthsStore};
use crate::window::sections::Sections;

/// The `[panel]` settings a pinned size depends on. The effect derives them
/// from the live `[panel]` section on every run. Starting pinned and saving
/// the pin belong to row 8.1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PinnedSizeSettings {
    pub edge: Edge,
    pub reserve: bool,
    pub gutters: Gutters,
}

impl PinnedSizeSettings {
    /// The settings a `[panel]` section carries.
    #[must_use]
    pub fn from_panel(panel: &PanelConfig) -> Self {
        Self {
            edge: match panel.side {
                PanelSide::Left => Edge::Left,
                PanelSide::Right => Edge::Right,
            },
            reserve: panel.reserve,
            gutters: Gutters {
                top: panel.gutter_top,
                bottom: panel.gutter_bottom,
                left: panel.gutter_left,
                right: panel.gutter_right,
            },
        }
    }
}

/// One `set_size` call: the width, the reserve, and the tween (design D6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SizeRequest {
    pub px: u32,
    pub reserve: Reserve,
    pub tween_ms: Option<u32>,
}

/// The `set_size` a pinned window makes for `state`, or `None` while the
/// window is unpinned. The Queue view takes the collapse toggle into account;
/// the Full view takes the saved width and the host output.
#[must_use]
pub fn size_request(
    state: PinState,
    toggles: &GuiPanelToggles,
    dragged: &DraggedWidths,
    saved_full: Option<f32>,
    output: Option<(u32, u32)>,
    settings: PinnedSizeSettings,
) -> Option<SizeRequest> {
    let PinState::Pinned { view } = state else {
        return None;
    };
    let width = match view {
        PinnedView::Queue => queue_view_width(toggles, dragged),
        PinnedView::Full => full_view_width(saved_full, dragged, output, settings.gutters),
    };
    Some(SizeRequest {
        px: width.round().max(0.0).to_u32().unwrap_or(u32::MAX),
        reserve: pinned_reserve(view, settings.reserve),
        tween_ms: pinned_tween(settings.edge),
    })
}

/// Sends `request` to `host` when it differs from the last request sent, and
/// records it in `sent`. `None` (unpinned) clears the record, so the next pin
/// sends its width again. A refused call leaves the record unchanged, so the
/// next sync tries again.
pub fn sync_size(
    host: &dyn PanelHost,
    sent: &mut Option<SizeRequest>,
    request: Option<SizeRequest>,
) -> Result<(), PanelError> {
    let Some(request) = request else {
        *sent = None;
        return Ok(());
    };
    if *sent == Some(request) {
        return Ok(());
    }
    host.set_size(request.px, request.reserve, request.tween_ms)?;
    *sent = Some(request);
    Ok(())
}

/// The root effect (design D6): it watches the pin state, the collapse toggle,
/// and the dragged widths, and sends one `set_size` when the computed width
/// changes. Without a panel host in context (the launch provides
/// `PinAvailability` to every window), the effect does nothing.
pub fn use_pinned_size(pin: Signal<PinState>, sections: &Sections, widths: &PanelWidthsStore) {
    let availability = use_hook(try_consume_context::<Rc<PinAvailability>>);
    let sections = sections.clone();
    let widths = widths.clone();
    let mut sent = use_signal(|| None::<SizeRequest>);
    use_effect(move || {
        let Some(availability) = availability.as_deref() else {
            return;
        };
        let PinAvailability::Available(host) = availability else {
            return;
        };
        let panel = sections.panel.cloned();
        let request = size_request(
            pin.cloned(),
            &panel,
            &widths.dragged(),
            widths.full_view(),
            host.output_size(),
            PinnedSizeSettings::from_panel(&panel.config),
        );
        let mut last = *sent.peek();
        if let Err(error) = sync_size(&**host, &mut last, request) {
            tracing::warn!(
                target: "gui_pin",
                reason = error.reason(),
                "the panel host refused set_size"
            );
        }
        sent.set(last);
    });
}
