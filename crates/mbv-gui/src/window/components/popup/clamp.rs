//! Viewport clamping for anchored `MENU` cards: keeps every dropdown, chooser,
//! popover, and row menu inside the visible window bounds, including on narrow
//! pinned windows and `HiDPI` displays.
//!
//! Each open card measures its own laid-out client rectangle after mount and
//! resize against the root's logical [`ViewportSize`], then applies a layout
//! margin shift so both painting and Blitz hit-testing stay aligned.

use dioxus_native::prelude::*;

use crate::window::components::popup::PopupPlacement;
use crate::window::input::f32_from_f64;
use crate::window::layout::{ViewportSize, length_moved};

/// Minimum distance in CSS pixels an anchored menu keeps from each window edge.
pub(super) const EDGE_MARGIN_PX: f32 = 8.0;

/// Layout-space shift in CSS pixels that keeps an anchored menu card inside the
/// window viewport.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct PopupShift {
    /// Horizontal shift in CSS pixels (negative moves left, positive moves right).
    pub dx: f32,
    /// Vertical shift in CSS pixels (negative moves up, positive moves down).
    pub dy: f32,
}

/// Shift needed so `[start, start + size]` stays inside
/// `[margin, limit - margin]`. When the box is wider or taller than the
/// available span, its leading edge aligns to `margin`.
#[must_use]
pub(super) fn clamp_delta(start: f32, size: f32, limit: f32, margin: f32) -> f32 {
    if limit <= 0.0 || size <= 0.0 {
        return 0.0;
    }
    let max_start = (limit - margin - size).max(margin);
    start.clamp(margin, max_start) - start
}

/// Measure an open menu card's laid-out rectangle against the window's logical
/// [`ViewportSize`] and return the shift and DOM callbacks that keep it inside
/// the visible window.
pub(super) fn use_viewport_clamp(
    open: bool,
    placement: &PopupPlacement,
) -> (
    Signal<PopupShift>,
    Callback<Event<MountedData>>,
    Callback<Event<ResizeData>>,
) {
    let viewport_size = use_hook(try_consume_context::<ViewportSize>);
    let mut mounted: Signal<Option<Event<MountedData>>> = use_signal(|| None);
    let mut measured_size: Signal<Option<(f32, f32)>> = use_signal(|| None);
    let mut shift: Signal<PopupShift> = use_signal(PopupShift::default);

    let on_mounted = use_callback(move |event: Event<MountedData>| {
        mounted.set(Some(event));
    });
    let on_resize = use_callback(move |event: Event<ResizeData>| {
        let Ok(border) = event.data().get_border_box_size() else {
            return;
        };
        let width = f32_from_f64(border.width);
        let height = f32_from_f64(border.height);
        let prev = *measured_size.peek();
        let changed = prev.is_none_or(|(prev_w, prev_h)| {
            length_moved(Some(prev_w), width) || length_moved(Some(prev_h), height)
        });
        if changed {
            measured_size.set(Some((width, height)));
        }
    });

    let placement_key = placement.clone();
    use_effect(use_reactive(
        &(open, placement_key),
        move |(open, _placement)| {
            if !open {
                if mounted.peek().is_some() {
                    mounted.set(None);
                }
                if measured_size.peek().is_some() {
                    measured_size.set(None);
                }
                if *shift.peek() != PopupShift::default() {
                    shift.set(PopupShift::default());
                }
                return;
            }
            let Some(viewport) = viewport_size
                .as_ref()
                .and_then(ViewportSize::signal)
                .map(|signal| signal.cloned())
            else {
                return;
            };
            let Some(event) = mounted.cloned() else {
                return;
            };
            // Subscribing to the card's border-box size re-runs measurement
            // after the first layout pass and whenever the card grows or
            // shrinks (for example, live rows arriving while open).
            let _ = measured_size.cloned();
            spawn(async move {
                let Ok(rect) = event.get_client_rect().await else {
                    return;
                };
                let width = f32_from_f64(rect.width());
                let height = f32_from_f64(rect.height());
                if width <= 0.0 || height <= 0.0 {
                    return;
                }
                let current = *shift.peek();
                let base_x = f32_from_f64(rect.min_x()) - current.dx;
                let base_y = f32_from_f64(rect.min_y()) - current.dy;
                let next = PopupShift {
                    dx: clamp_delta(base_x, width, viewport.width, EDGE_MARGIN_PX),
                    dy: clamp_delta(base_y, height, viewport.height, EDGE_MARGIN_PX),
                };
                if (next.dx - current.dx).abs() > 0.5 || (next.dy - current.dy).abs() > 0.5 {
                    shift.set(next);
                }
            });
        },
    ));

    (shift, on_mounted, on_resize)
}

#[cfg(test)]
mod tests;
