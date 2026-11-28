//! The two inputs the remaining key suites share (`gui-tech-debt-
//! simplification` design D10, task 4.7; `gui-component-architecture` task
//! 6.4c): the window's list state, and a core link no scenario of an old
//! destination route sends through. The per-destination suites that used the
//! full harness went with their destinations' painters, so the harness holds
//! this one helper.

use std::sync::mpsc;

use crate::window::channel::CoreLink;
use crate::window::list_states::ListStates;

/// The two inputs the LIBRARY LIST key map reads beside the pointer: the
/// window's list state, and a core link no scenario of the old routes sends
/// through (the pointer marks no list a level paints, so that map answers
/// nothing). The link carries a channel of its own, so the destination's
/// recording link receives only the commands its own route sends.
pub(crate) fn neutral_list_inputs() -> (ListStates, CoreLink) {
    let (tx, _rx) = mpsc::channel();
    (ListStates::new(), CoreLink::new(tx))
}
