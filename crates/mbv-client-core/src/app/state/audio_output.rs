//! The Speaker control's availability (design D7 of `local-audio-output`):
//! one value the core computes from the playback-target state it already
//! owns, so the header text and the tooltip read one fact.
//!
//! The device part is enabled only for local playback of the local Owner. A
//! Cast receiver, an Emby Session, and a directly controlled remote Player
//! owner name where the audio plays instead, and an unreachable `PipeWire`
//! disables the device part for the rest of the session.

use crate::app::App;
use mbv_audio_output::AudioOutputSnapshot;

/// What the Speaker control can do with output devices (design D7 of
/// `local-audio-output`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AudioOutputAvailability {
    /// The audio plays on this machine through the local Owner: the device
    /// part lists this machine's sinks and moves mbv's streams to one.
    Local {
        /// The current output device's description: the chosen sink's while
        /// the worker snapshot holds a choice, otherwise the system default
        /// sink's. `None` until a snapshot names one.
        current_device: Option<String>,
    },
    /// The audio plays elsewhere: the device part is disabled and the header
    /// names where it plays.
    Remote {
        /// Where the audio plays: the Cast receiver's or the Emby Session's
        /// name (its disconnected suffix included), or the remote Player
        /// owner's route, device, or connected-endpoint label.
        where_label: String,
    },
    /// `PipeWire` on this machine is not reachable, so the device part stays
    /// disabled for the rest of the session; the volume part works.
    Unavailable,
}

impl App {
    /// The live `PipeWire` output snapshot the Speaker dropdown's device rows
    /// read (design D8 of `local-audio-output`): the sinks of this machine,
    /// the system default sink, and mbv's own choice. A Client holds no copy,
    /// so a sink that appears or disappears is visible on the next frame and
    /// its cursor clamps at use time. `None` until the worker publishes one.
    #[must_use]
    pub fn audio_output_snapshot(&self) -> Option<&AudioOutputSnapshot> {
        self.audio_output_snapshot.as_ref()
    }

    /// The Speaker control's availability (design D7 of `local-audio-output`).
    /// The playback target decides first, so a remote target still names where
    /// the audio plays while this machine's `PipeWire` is unreachable.
    #[must_use]
    pub fn audio_output_availability(&self) -> AudioOutputAvailability {
        if self.playback_target_is_remote() {
            return AudioOutputAvailability::Remote {
                where_label: self.playback_host_label_and_remote().0,
            };
        }
        if self.audio_output_failed {
            return AudioOutputAvailability::Unavailable;
        }
        AudioOutputAvailability::Local {
            current_device: self.current_output_device(),
        }
    }

    /// Whether the audio plays somewhere other than the local Owner's own
    /// output: a Cast receiver, an Emby Session, or a directly controlled
    /// remote Player owner. The remote Player owner is the held peer queue,
    /// which is what a connection to another machine's Owner leaves; a direct
    /// session against this machine's Stay-alive Owner keeps the audio here.
    fn playback_target_is_remote(&self) -> bool {
        self.output_is_cast() || self.output_is_emby_session() || self.has_remote_queue()
    }

    /// The current output device's description (design D7): the chosen sink's
    /// while the worker snapshot holds a choice, otherwise the system default
    /// sink's. `None` while no snapshot names one, and while the named sink is
    /// absent from the snapshot's device list.
    fn current_output_device(&self) -> Option<String> {
        let snapshot = self.audio_output_snapshot.as_ref()?;
        snapshot
            .chosen
            .as_deref()
            .and_then(|name| sink_description(snapshot, name))
            .or_else(|| {
                snapshot
                    .default_sink
                    .as_deref()
                    .and_then(|name| sink_description(snapshot, name))
            })
            .map(str::to_string)
    }
}

/// The description of the sink `name` names, or `None` when the snapshot's
/// device list does not hold it (a sink that just disappeared).
fn sink_description<'a>(snapshot: &'a AudioOutputSnapshot, name: &str) -> Option<&'a str> {
    snapshot
        .sinks
        .iter()
        .find(|sink| sink.name == name)
        .map(|sink| sink.description.as_str())
}

#[cfg(test)]
mod tests;
