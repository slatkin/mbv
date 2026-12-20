//! The Output priority rule: what the ranking asks for when an event changes the device list.
//!
//! The rule answers four events (design D2): a ranked sink is added, the chosen sink is removed,
//! a `SetPriority` arrives, and the first registry roundtrip completes. The registry state holds
//! the ranking, the choice, and the applied flag, and this module alone decides, so a test
//! exercises every verdict without a `PipeWire` daemon.

use std::borrow::Borrow;

use mbv_config::PriorityDevice;

use crate::OutputDevice;
use crate::priority::{matches, pick};

/// What the rule asks the registry state to do.
#[derive(Debug)]
pub(crate) enum Verdict {
    /// The ranking asks for the sink that is already chosen: write nothing.
    Unchanged,
    /// The ranking asks for this sink, held with `ChoiceSource::Priority`.
    Ranked(String),
    /// The ranking asks for the system default: clear the keys, and hold no source.
    Default,
}

/// Whether the ranking names `sink`, so its arrival is an event the rule answers.
pub(crate) fn is_ranked(ranking: &[PriorityDevice], sink: &OutputDevice) -> bool {
    ranking.iter().any(|entry| matches(entry, sink))
}

/// The rule's verdict over `sinks`, while `choice` holds.
///
/// A verdict that names the current choice writes nothing. A ranking whose devices are absent
/// asks for the system default, and a state with no choice has no key to clear.
#[must_use]
pub(crate) fn verdict<S: Borrow<OutputDevice>>(
    ranking: &[PriorityDevice],
    sinks: &[S],
    choice: Option<&str>,
) -> Verdict {
    match pick(ranking, sinks) {
        Some(picked) if choice == Some(picked) => Verdict::Unchanged,
        Some(picked) => Verdict::Ranked(picked.to_string()),
        None if choice.is_none() => Verdict::Unchanged,
        None => Verdict::Default,
    }
}
