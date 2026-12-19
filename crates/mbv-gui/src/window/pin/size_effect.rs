//! The root effect that keeps the pinned window's width on the host (design D6).
//! The pure request and the send-on-change rule live here, so the host sees
//! one `set_size` per change; the hook only reads the signals and calls them.

use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use dioxus_native::prelude::*;
use mbv_config::{PanelConfig, PanelSide};

use super::host::{Edge, Gutters, PanelError, PanelHost, PinAvailability, Reserve};
use super::state::{
    PinState, PinnedView, full_view_width, pinned_reserve, pinned_tween, queue_view_width,
};
use crate::bridge::frame::GuiPanelToggles;
use crate::window::clock::{Clock, FiredTimers, TimerId};
use crate::window::resize::{DraggedWidths, PanelWidthsStore, width_px};
use crate::window::sections::Sections;

/// The `[panel]` settings a pinned size depends on. The effect derives them
/// from the live `[panel]` section on every run.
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

/// The `set_size` a pinned window makes for its `view`. The Queue view takes
/// the collapse toggle into account; the Full view takes the saved width and
/// the host output.
#[must_use]
pub fn size_request(
    view: PinnedView,
    toggles: &GuiPanelToggles,
    dragged: &DraggedWidths,
    saved_full: Option<f32>,
    output: Option<(u32, u32)>,
    settings: PinnedSizeSettings,
) -> SizeRequest {
    let width = match view {
        PinnedView::Queue => queue_view_width(toggles, dragged),
        PinnedView::Full => full_view_width(saved_full, dragged, output, settings.gutters),
    };
    request_at(width, view, settings)
}

/// The Queue view's `set_size`, which a Pin press opens the panel with (design
/// D5). The Queue view needs no host output, so the request is always present.
#[must_use]
pub fn queue_request(
    toggles: &GuiPanelToggles,
    dragged: &DraggedWidths,
    settings: PinnedSizeSettings,
) -> SizeRequest {
    request_at(
        queue_view_width(toggles, dragged),
        PinnedView::Queue,
        settings,
    )
}

fn request_at(width: f32, view: PinnedView, settings: PinnedSizeSettings) -> SizeRequest {
    SizeRequest {
        px: width_px(width),
        reserve: pinned_reserve(view, settings.reserve),
        tween_ms: pinned_tween(settings.edge),
    }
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

/// How long after an unknown output size the one re-check waits. The panel
/// learns the output from the compositor, which can answer after `open_panel`
/// returns, so the re-check reads it again once the answer has had time to land.
const OUTPUT_RECHECK: Duration = Duration::from_millis(500);

/// The one-shot output re-check of the pinned size (design D6). An unknown size
/// under the Full view arms one timer per pin; the timer's landing re-runs the
/// effect, which reads the size again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecheckState {
    /// No timer is armed, and the next unknown size may arm one.
    Idle,
    /// A timer is armed and has not landed yet.
    Armed(TimerId),
    /// The timer landed. It stays spent until the pin ends, so a size that never
    /// comes costs one timer, not a loop.
    Spent,
}

/// Whether an unknown output size arms the re-check now: only from `Idle`, so
/// one pin arms at most one timer.
#[must_use]
pub fn recheck_arms(state: RecheckState, unknown: bool) -> bool {
    state == RecheckState::Idle && unknown
}

/// The root effect (design D6): it watches the pin state, the collapse toggle,
/// and the dragged widths, and sends one `set_size` when the computed width
/// changes. Without a panel host in context (the launch provides
/// `PinAvailability` to every window), the effect does nothing.
pub fn use_pinned_size(pin: Signal<PinState>, sections: &Sections, widths: &PanelWidthsStore) {
    let availability = use_hook(try_consume_context::<Rc<PinAvailability>>);
    let clock = use_hook(consume_context::<Arc<dyn Clock>>);
    let mut fired = use_hook(consume_context::<FiredTimers>);
    let sections = sections.clone();
    let widths = widths.clone();
    let mut sent = use_signal(|| None::<SizeRequest>);
    let mut recheck = use_signal(|| RecheckState::Idle);
    use_effect(move || {
        let Some(availability) = availability.as_deref() else {
            return;
        };
        let PinAvailability::Available(host) = availability else {
            return;
        };
        let pin_state = pin.cloned();
        let panel = sections.panel.read();
        let output = host.output_size();
        let request = match pin_state {
            PinState::Pinned { view, .. } => Some(size_request(
                view,
                &panel,
                &widths.dragged(),
                widths.full_view(),
                output,
                PinnedSizeSettings::from_panel(&panel.config),
            )),
            PinState::Unpinned => None,
        };
        let mut last = *sent.peek();
        if let Err(error) = sync_size(&**host, &mut last, request) {
            tracing::warn!(
                target: "gui_pin",
                reason = error.reason(),
                "the panel host refused set_size"
            );
        }
        sent.set(last);
        let pinned = matches!(pin_state, PinState::Pinned { .. });
        let unknown = matches!(
            pin_state,
            PinState::Pinned {
                view: PinnedView::Full,
                ..
            }
        ) && output.is_none();
        let next = settle_recheck(*recheck.peek(), pinned, unknown, &mut fired, &*clock);
        recheck.set(next);
    });
}

/// Settles the one-shot output re-check after one effect run (design D6). The
/// armed timer's landing is consumed here, through the surface's own id, so the
/// router cannot grow. The state returns to `Idle` once the pin ends.
fn settle_recheck(
    state: RecheckState,
    pinned: bool,
    unknown: bool,
    fired: &mut FiredTimers,
    clock: &dyn Clock,
) -> RecheckState {
    match state {
        RecheckState::Idle if recheck_arms(state, unknown) => {
            RecheckState::Armed(clock.after(OUTPUT_RECHECK))
        }
        RecheckState::Armed(timer) if fired.take(timer) => RecheckState::Spent,
        RecheckState::Spent if !pinned => RecheckState::Idle,
        other => other,
    }
}

#[cfg(test)]
mod tests;
