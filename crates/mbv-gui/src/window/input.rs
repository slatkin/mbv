//! The input layer (D8 of `replace-tauri-with-blitz`): the port of
//! `lib/bridge/input.ts`. Forwards Dioxus events to the core thread's
//! commands and interprets nothing. Every keydown first meets the key router
//! the window content installs — the Library panel's steps, which run before
//! the forward and take the keys they handle — and then, unless the router
//! took the key, goes to the core with its default action prevented. A router
//! lets an open text field take the key as [`KeyOutcome::Text`]: the core
//! receives no key and the field's own default types it. A pointer event
//! names no key and no point: a press the window root receives goes to the
//! core as an outside press, and every other pointer event goes as pointer
//! activity, which the core reads as the prefix-mode disarm.

use dioxus_native::prelude::*;
use tracing::debug;

use crate::bridge::keys::{DomKey, DomModifiers, KeyTarget, neutral_key};
use crate::window::channel::CoreLink;
use crate::window::components::list::viewport::ListMove;

/// What the key router did with one keydown (D8): `Core` forwards the key to
/// the core's keyboard router with the panel its pointer named; `Handled`
/// means the window content took it, so the core receives no key and no
/// default runs; `Text` means an open text field takes it, so the core
/// receives no key and the field's own default types it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyOutcome {
    /// The core's keyboard router answers the key, for the panel the pointer
    /// resolved (design D2 of `gui-pointer-target-interaction`).
    Core(KeyTarget),
    /// The window content took the key.
    Handled,
    /// An open text field takes the key.
    Text,
}

/// Whether a key carries no modifier.
#[must_use]
pub(crate) fn bare(key: &DomKey) -> bool {
    !key.modifiers.ctrl_key && !key.meta_key && !key.modifiers.alt_key && !key.modifiers.shift_key
}

/// The list movement a key names (design D3, D7): the six keys every list
/// scrolls by.
#[must_use]
pub(crate) fn list_move(key: &str) -> Option<ListMove> {
    match key {
        "ArrowUp" => Some(ListMove::Up),
        "ArrowDown" => Some(ListMove::Down),
        "PageUp" => Some(ListMove::PageUp),
        "PageDown" => Some(ListMove::PageDown),
        "Home" => Some(ListMove::Home),
        "End" => Some(ListMove::End),
        _ => None,
    }
}

/// The step a slider's arrow key names, `None` for every other key: a native
/// range control moves one step per arrow press, so a focused volume or latency
/// slider moves by one unit and needs no key of the screen's own.
pub(crate) fn slider_key_step(key: &str) -> Option<i64> {
    match key {
        "ArrowRight" | "ArrowUp" => Some(1),
        "ArrowLeft" | "ArrowDown" => Some(-1),
        _ => None,
    }
}

/// The value a pointer at `x` names on a slider track `width` logical pixels
/// wide: the fraction of the track mapped over `min..=max`, rounded, and held
/// inside the range. Every slider maps a press and a drag's moves through it,
/// so a pointer never leaves the range and no slider needs a layout. A
/// slider's thumb paints at the same fraction of the track, so what the thumb
/// shows is what a press there reports.
pub(crate) fn slider_value_at(x: f64, width: f32, min: i64, max: i64) -> i64 {
    let fraction = (x / f64::from(width)).clamp(0.0, 1.0);
    let span = max.saturating_sub(min);
    let span = u32::try_from(span).unwrap_or(u32::MAX);
    let offset = mbv_emby_model::saturating_i64_from_f64((fraction * f64::from(span)).round());
    min.saturating_add(offset)
}

/// Whether a pointer event's press is the primary button's, the only press a
/// slider or scrollbar acts on: every press-driven surface in the window
/// takes its press from the trigger button, as the controls do.
pub(crate) fn primary_pointer(event: &PointerEvent) -> bool {
    matches!(
        event.data.trigger_button(),
        Some(dioxus_html::input_data::MouseButton::Primary)
    )
}

/// Capture the pointer on the element that saw the press (design D4): the
/// element then receives the drag's moves and the release wherever the
/// pointer goes, so a drag that leaves its control keeps reporting to it and
/// never drives a control under the pointer instead (PR 1091 review,
/// 2026-12-03). A failed capture is logged at debug; the drag still works
/// while the pointer stays on the element.
pub(crate) fn capture_pointer(mounted: Signal<Option<Event<MountedData>>>, pointer_id: i32) {
    let Some(mounted) = mounted.cloned() else {
        return;
    };
    let pending = mounted.set_pointer_capture(pointer_id);
    spawn(async move {
        if let Err(error) = pending.await {
            debug!(?error, "the element could not capture the pointer");
        }
    });
}

/// The handler the forwarder runs before it sends a keydown (D8). The window
/// content installs one; its answer decides whether the core ever sees the
/// key. The route runs on the window's main thread only, and the Dioxus
/// signals the Library steps read are single-threaded storage (D15), so the
/// route carries no thread bound.
pub type KeyRoute = dyn Fn(&DomKey) -> KeyOutcome;

/// The router that takes nothing: every key goes to the core, with no Queue
/// target.
#[must_use]
pub fn forward_every_key(_key: &DomKey) -> KeyOutcome {
    KeyOutcome::Core(KeyTarget::None)
}

/// The DOM `KeyboardEvent` fields the key path carries (D8): the same fields
/// the `key` command carried from the window, now built from the Dioxus
/// event data in process. [`DomKey`] is the existing struct in
/// `bridge/keys.rs`, which stays the translation's input.
#[must_use]
pub fn dom_key(event: &KeyboardData) -> DomKey {
    let modifiers = event.modifiers();
    DomKey {
        key: event.key().to_string(),
        code: event.code().to_string(),
        meta_key: modifiers.contains(Modifiers::META),
        repeat: event.is_auto_repeating(),
        modifiers: DomModifiers {
            shift_key: modifiers.contains(Modifiers::SHIFT),
            ctrl_key: modifiers.contains(Modifiers::CONTROL),
            alt_key: modifiers.contains(Modifiers::ALT),
        },
    }
}

/// The keydown forward (D8): every keydown meets `route` first, and only a
/// key the router leaves to the core goes to the core with its default action
/// prevented — no default such as Tab's focus move runs. The window content's
/// own key handlers call `stop_propagation` before the root sees them, as the
/// the former client handlers did.
pub fn on_keydown(event: &KeyboardEvent, route: &KeyRoute, link: &CoreLink) {
    let key = dom_key(&event.data);
    match route(&key) {
        KeyOutcome::Core(target) => {
            event.prevent_default();
            link.key(neutral_key(key), target);
        }
        KeyOutcome::Handled => {
            // The window content took the key: no default runs for it either.
            event.prevent_default();
        }
        // `Text`: the field's own default runs, and the core gets no key.
        KeyOutcome::Text => {}
    }
}

/// The context-menu default (D8): the window's own menu does not run — the
/// job the earlier client's `preventContextMenu` did. The right press itself
/// reaches the core as the act of the control it landed on, so the handler
/// only prevents the default. The handler takes any event type: Dioxus maps
/// `contextmenu` to the mouse event, and only the default matters.
pub fn on_contextmenu<T: 'static>(event: &Event<T>) {
    event.prevent_default();
}

/// The DOM's `clientX`/`clientY` are `f64` at the Dioxus layer; the measured
/// rects (D9) and the natural-size caps (D7) narrow their reads through it.
/// A coordinate that is not finite, or that lies outside `f32`'s range, reads
/// as the neutral 0.0 — the same rounding the earlier wire decoding did.
pub(crate) fn f32_from_f64(value: f64) -> f32 {
    // The checked cast alone is not enough: num-traits' f64→f32 answer is
    // `Some(value as f32)` for every value, so a non-finite or out-of-range
    // value would round-trip NaN or infinity through. The range bound is the
    // widened `f32::MAX`, exact in f64.
    if value.is_finite() && value.abs() <= f64::from(f32::MAX) {
        num_traits::cast(value).unwrap_or(0.0)
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests;
