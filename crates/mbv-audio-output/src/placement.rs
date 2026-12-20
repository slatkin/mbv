//! The metadata writes that place mbv's streams on an output device.
//!
//! `target.object` on a stream node names the sink the stream plays to. The value is the sink's
//! `object.serial` as a `Spa:Id`; no value clears the key, and the stream follows the system
//! default again. `WirePlumber` relinks the stream on either write, while it plays.
//!
//! The decision of which writes to make is a plain function over owned data, so a test
//! exercises every write without a `PipeWire` daemon. The session choice is held by the sink's
//! `node.name`, which survives a reconnect; the serial is resolved on each write.

use pipewire as pw;

use crate::OutputChoice;

/// The metadata key that names a stream's output target.
pub(crate) const TARGET_OBJECT_KEY: &str = "target.object";
/// The metadata value type of `target.object`: the sink's `object.serial` as a SPA id.
pub(crate) const TARGET_OBJECT_TYPE: &str = "Spa:Id";

/// One write to the `default` Metadata object; the subject is a stream node global id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum MetadataWrite {
    /// Put the stream on the sink that carries this `object.serial`.
    Place { subject: u32, serial: String },
    /// Clear the key, so the stream follows the system default again.
    Clear { subject: u32 },
}

/// What the held choice resolves to at this instant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Resolved<'a> {
    /// No choice: the system default.
    Default,
    /// The chosen sink, at its current `object.serial`.
    Sink(&'a str),
    /// The chosen sink cannot be placed on now: it is not listed, or it has no serial.
    Unlisted,
}

/// The session choice, held by sink `node.name` with its source, and the streams it wrote a key
/// on.
///
/// The written set is what a removed sink must clear: the worker never clears a key it did not
/// write.
#[derive(Debug, Default)]
pub(crate) struct Placement {
    chosen: Option<OutputChoice>,
    written: Vec<u32>,
}

impl Placement {
    /// The chosen sink's `node.name`, or `None` for the system default.
    pub(crate) fn chosen(&self) -> Option<&str> {
        self.chosen.as_ref().map(|choice| choice.sink_name.as_str())
    }

    /// The held choice and its source, or `None` for the system default.
    pub(crate) fn choice(&self) -> Option<&OutputChoice> {
        self.chosen.as_ref()
    }

    /// Hold `choice`.
    ///
    /// `None` is no choice, so it carries no source either. The ledger starts again from what the
    /// new choice writes: a placement write overwrites the key, and the system default clears it,
    /// so no key of the previous choice stays behind.
    pub(crate) fn hold(&mut self, choice: Option<OutputChoice>) {
        self.chosen = choice;
        self.written.clear();
    }

    /// Drop the choice and return the streams it wrote a key on, for clearing.
    pub(crate) fn release(&mut self) -> Vec<u32> {
        self.chosen = None;
        std::mem::take(&mut self.written)
    }

    /// Note that `streams` carry a key from the held choice now.
    pub(crate) fn mark_written(&mut self, streams: &[u32]) {
        for stream in streams {
            if !self.written.contains(stream) {
                self.written.push(*stream);
            }
        }
    }

    /// Drop the written streams that are not in `kept` and return them, so their keys get cleared.
    ///
    /// A stream that stops matching the placement keeps no key from it.
    pub(crate) fn take_unmatched(&mut self, kept: &[u32]) -> Vec<u32> {
        let (dropped, remaining): (Vec<u32>, Vec<u32>) = std::mem::take(&mut self.written)
            .into_iter()
            .partition(|stream| !kept.contains(stream));
        self.written = remaining;
        dropped
    }

    /// Whether a key from the held choice is on `stream` already.
    pub(crate) fn is_written(&self, stream: u32) -> bool {
        self.written.contains(&stream)
    }

    /// Forget one stream that left the graph.
    pub(crate) fn forget_stream(&mut self, stream: u32) {
        self.written.retain(|written| *written != stream);
    }
}

/// The writes that carry the choice to `streams`, for a choice that applies to all of them.
///
/// `Resolved::Default` clears every key: the streams follow the system default again.
/// `Resolved::Unlisted` writes nothing: a sink the worker cannot address moves no audio.
pub(crate) fn place_writes(resolved: Resolved<'_>, streams: &[u32]) -> Vec<MetadataWrite> {
    match resolved {
        Resolved::Default => clear_writes(streams),
        Resolved::Sink(serial) => streams
            .iter()
            .map(|subject| MetadataWrite::Place {
                subject: *subject,
                serial: serial.to_string(),
            })
            .collect(),
        Resolved::Unlisted => Vec::new(),
    }
}

/// The writes that carry the choice to a stream that appears later.
///
/// A stream that appears under the system default needs no write: the key it would clear is not
/// on it. A chosen sink that is not listed now also writes nothing.
pub(crate) fn join_writes(resolved: Resolved<'_>, streams: &[u32]) -> Vec<MetadataWrite> {
    match resolved {
        Resolved::Sink(serial) => place_writes(Resolved::Sink(serial), streams),
        Resolved::Default | Resolved::Unlisted => Vec::new(),
    }
}

/// The writes that clear the key on every stream in `streams`.
pub(crate) fn clear_writes(streams: &[u32]) -> Vec<MetadataWrite> {
    streams
        .iter()
        .map(|subject| MetadataWrite::Clear { subject: *subject })
        .collect()
}

/// Apply one write through the `default` Metadata object.
pub(crate) fn write_target_object(metadata: &pw::metadata::Metadata, write: &MetadataWrite) {
    match write {
        MetadataWrite::Place { subject, serial } => metadata.set_property(
            *subject,
            TARGET_OBJECT_KEY,
            Some(TARGET_OBJECT_TYPE),
            Some(serial),
        ),
        MetadataWrite::Clear { subject } => {
            metadata.set_property(*subject, TARGET_OBJECT_KEY, None, None);
        }
    }
}

#[cfg(test)]
mod tests;
