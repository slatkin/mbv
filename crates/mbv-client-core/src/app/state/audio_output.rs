//! The Speaker control's state and availability (design D7 of
//! `local-audio-output`, design D8 and D9 of `output-priority`): one state the
//! local Owner sends, and one value the core computes from the playback-target
//! state it already owns, so the header text and the tooltip read one fact.
//!
//! The device part is enabled only for local playback of the local Owner, and
//! only while that Owner advertised `output-devices` and reaches `PipeWire`. A
//! Cast receiver, an Emby Session, and a directly controlled remote Player
//! owner name where the audio plays instead.

use crate::app::App;
use mbv_ctrl::{OutputDevicesState, PipewireReach};

/// What the Speaker control can do with output devices (design D7 of
/// `local-audio-output`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AudioOutputAvailability {
    /// The audio plays on this machine through the local Owner: the device
    /// part lists this machine's sinks and moves mbv's streams to one.
    Local {
        /// The current output device's description: the chosen sink's while
        /// the local Owner's state holds a choice, otherwise the system default
        /// sink's. `None` until a state names one.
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
    /// The device part stays disabled: the local Owner did not advertise
    /// `output-devices` (design D9), or it reports `PipeWire` as unreachable.
    /// The volume part works.
    Unavailable,
}

impl App {
    /// The newest output-device state the local Owner sent (design D8 of
    /// `output-priority`): the sinks of this machine, the system default sink,
    /// the held choice and its source, and the paired Bluetooth devices. A
    /// Client holds no copy of its own, so a sink that appears or disappears is
    /// visible on the next frame and the dropdown's cursor clamps at use time.
    /// `None` until the local Owner sends one.
    #[must_use]
    pub fn audio_output_snapshot(&self) -> Option<&OutputDevicesState> {
        self.audio_output_state.as_ref()
    }

    /// The Speaker control's availability (design D7 of `local-audio-output`,
    /// design D9 of `output-priority`). The playback target decides first, so a
    /// remote target still names where the audio plays while this machine's
    /// `PipeWire` is unreachable.
    #[must_use]
    pub fn audio_output_availability(&self) -> AudioOutputAvailability {
        if self.playback_target_is_remote() {
            return AudioOutputAvailability::Remote {
                where_label: self.playback_host_label_and_remote().0,
            };
        }
        if !self.local_owner_sends_output_devices() {
            return AudioOutputAvailability::Unavailable;
        }
        if self
            .audio_output_state
            .as_ref()
            .is_some_and(|state| state.pipewire == PipewireReach::Unreachable)
        {
            return AudioOutputAvailability::Unavailable;
        }
        AudioOutputAvailability::Local {
            current_device: self.current_output_device(),
        }
    }

    /// Whether the local Owner advertised `output-devices`, which is the claim
    /// that makes it send this machine's sinks and take the Output priority
    /// commands (design D6 and D9).
    pub(in crate::app) fn local_owner_sends_output_devices(&self) -> bool {
        self.local_owner_link()
            .is_some_and(|owner| owner.remote().supports(mbv_ctrl::CTRL_CAP_OUTPUT_DEVICES))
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
    /// while the local Owner's state holds a choice, otherwise the system
    /// default sink's. `None` while no state names one, and while the named
    /// sink is absent from that state's sink list.
    fn current_output_device(&self) -> Option<String> {
        let state = self.audio_output_state.as_ref()?;
        state
            .chosen
            .as_ref()
            .map(|choice| choice.sink_name.as_str())
            .and_then(|name| sink_description(state, name))
            .or_else(|| {
                state
                    .default_sink
                    .as_deref()
                    .and_then(|name| sink_description(state, name))
            })
            .map(str::to_string)
    }
}

/// The description of the sink `name` names, or `None` when the state's sink
/// list does not hold it (a sink that just disappeared).
fn sink_description<'a>(state: &'a OutputDevicesState, name: &str) -> Option<&'a str> {
    state
        .sinks
        .iter()
        .find(|sink| sink.name == name)
        .map(|sink| sink.description.as_str())
}

#[cfg(test)]
mod tests;
