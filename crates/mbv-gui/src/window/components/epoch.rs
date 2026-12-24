//! The monotonic epoch a surface watches (`expand-global-search-services`
//! design D5): the core and the window each bump a `u64` to ask one surface for
//! a one-shot action, and the effect that watches it runs once per bump, not
//! once per pass. Each site starts from its own value — a fixed zero, an id the
//! root stored, or the epoch the mount saw — so the rule takes the caller's
//! signal as the baseline it compares against.

use dioxus_native::prelude::*;

/// Note the epoch `seen` and answer whether it is a bump past the last one
/// noted: a bump writes it and answers `true`, so the caller runs its action
/// once, and an equal or older value answers `false` and leaves the stored one.
#[must_use]
pub fn note_epoch(last: &mut Signal<u64>, seen: u64) -> bool {
    if seen <= *last.peek() {
        return false;
    }
    last.set(seen);
    true
}
