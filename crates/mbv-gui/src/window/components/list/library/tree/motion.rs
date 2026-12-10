//! TREE's open and close motion (change `tree-accordion-animated-toggles`): the
//! one shot that retires the marks a write leaves on the rows it moves.
//!
//! The animation itself is CSS: the row's `li` carries `data-row-motion`, and the
//! stylesheet's keyframes run one span — enter grows the row from no height and
//! fades it in, leave shrinks it and fades it out. Stylo starts a keyframe when
//! the node mounts, and there is no `animationend` event to wait for, so the mark
//! is retired by a one-shot timer from the window's [`Clock`], the route
//! [`art_image`](crate::window::components::art_image) takes for its retry: no
//! per-frame Rust runs.
//!
//! The timer starts when the rows the record moves first paint, not at the write:
//! an open asks the core for the node's children, and a load that lands after the
//! span would otherwise animate nothing. A record a new write replaced has its
//! timer cancelled here, and the record a fired timer names is cleared, so the
//! tree rebuilds the rows without marks.

use std::sync::Arc;
use std::time::Duration;

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{GuiListId, GuiRowKey};
use crate::window::clock::{Clock, FiredTimers, TimerId};
use crate::window::components::list::ListRow;
use crate::window::list_states::{ListStates, TreeMotion};

use super::TreeExtra;

/// The span one row's open or close animation takes, in milliseconds: the
/// stylesheet's `tree-row-enter` and `tree-row-leave` run for the same span, so
/// the timer retires a record's marks as its last frame lands.
pub(super) const MOTION_MS: u64 = 150;

/// Whether any painted row moves this render: the fact that arms the retire
/// timer, and that makes the shell paint the rows a moving row slides below the
/// window.
pub(super) fn moving(rows: &[ListRow<GuiRowKey, TreeExtra>]) -> bool {
    rows.iter().any(|row| row.motion.moves())
}

/// Clear the record whose timer fired (change `tree-accordion-animated-toggles`),
/// and report whether it did: the tree then rebuilds its rows without marks.
pub(super) fn retire(states: &ListStates, id: &GuiListId, fired: &mut FiredTimers) -> bool {
    let Some(timer) = states.state(id).motion.and_then(|held| held.timer) else {
        return false;
    };
    if !fired.take(timer) {
        return false;
    }
    states.set_motion(id, None);
    true
}

/// The timer the view holds after one render (change
/// `tree-accordion-animated-toggles`): a record that no longer names it replaced
/// it, so the timer is cancelled and the view holds nothing, which is what stops
/// the running animation's retire from landing on the new record.
pub(super) fn armed_after(
    armed: Option<TimerId>,
    motion: Option<&TreeMotion>,
    clock: &dyn Clock,
) -> Option<TimerId> {
    let replaced = armed.is_some_and(|timer| motion.and_then(|held| held.timer) != Some(timer));
    if !replaced {
        return armed;
    }
    if let Some(timer) = armed {
        clock.cancel(timer);
    }
    None
}

/// Arm and retire the record one open or close writes (change
/// `tree-accordion-animated-toggles`): the timer starts when the rows the record
/// moves first paint, a record a new write replaced has its timer cancelled, and
/// a fired timer clears the record. A close that paints no row to shrink — a
/// node whose children are not loaded, or a key the filter already hid — ends at
/// once.
pub(super) fn use_tree_motion(states: &ListStates, id: &GuiListId, moves: bool) {
    let clock = consume_context::<Arc<dyn Clock>>();
    let mut fired = consume_context::<FiredTimers>();
    // The timer this view armed. A write replaces the record, and the id the old
    // record held goes with it, so the view is the only holder that can cancel
    // the timer an interrupted animation left behind.
    let mut armed: Signal<Option<TimerId>> = use_hook(|| Signal::new(None));
    let states = states.clone();
    let id = id.clone();
    let clock_armed = Arc::clone(&clock);
    use_effect(move || {
        let motion = states.state(&id).motion;
        let held = armed_after(armed.cloned(), motion.as_ref(), &*clock_armed);
        if armed.cloned() != held {
            armed.set(held);
        }
        if retire(&states, &id, &mut fired) {
            return;
        }
        let Some(motion) = motion else {
            return;
        };
        if motion.timer.is_some() {
            return;
        }
        if moves {
            let timer = clock_armed.after(Duration::from_millis(MOTION_MS));
            armed.set(Some(timer));
            states.update(&id, |state| {
                if let Some(held) = state.motion.as_mut() {
                    held.timer = Some(timer);
                }
            });
        } else if motion.grow.is_empty() {
            states.set_motion(&id, None);
        }
    });
    // No retire timer outlives the tree.
    use_drop(move || {
        if let Some(timer) = armed.cloned() {
            clock.cancel(timer);
        }
    });
}
