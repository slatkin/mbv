//! The popup's inside press (`gui-component-architecture` design D1, D8): a card
//! that closes on an outside press stops the press on itself, so the surface
//! that owns the close never reads a press on the card as an outside one, and
//! runs the consumer's own inside press. A card whose presses reach the core's
//! pointer path passes no inside press and installs no stop.

use dioxus_native::prelude::*;

/// The press a card takes: stop it at the card, then run the consumer's own act
/// when it names one.
pub(in crate::window::components::popup) fn inside_press(
    event: &PointerEvent,
    on_press: Option<Callback<()>>,
) {
    event.stop_propagation();
    if let Some(on_press) = on_press {
        on_press.call(());
    }
}

#[cfg(test)]
mod tests;
