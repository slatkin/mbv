//! The Speaker dropdown's held state and its row rules (design D8 of
//! `local-audio-output`, design D9 of `output-priority`): the logical rows its
//! cursor moves through, the open toggle, and the key rules the router's
//! fall-through reaches.
//!
//! The row list is computed at use time from the local Owner's live
//! output-device state and the availability, so this module keeps no copy: a
//! sink that appears or leaves the list is visible on the next frame, and the
//! cursor clamps against what the frame paints.

use mbv_client_core::{AudioOutputAvailability, IDLE_VOLUME_MAX, LocalPlaybackTarget};
use mbv_ctrl::{ChoiceSource, OutputDevicesState};
use mbv_ui_msg::{Key, KeyEvent};

use super::overlay::{GuiOverlay, GuiSpeakerDropdown, OverlayKeyOutcome};
use crate::bridge::frame::speaker::{
    GuiSpeaker, GuiSpeakerRow, GuiSpeakerRowKind, GuiSpeakerRowMarks,
};
use crate::gui_core::GuiCore;

/// One step of the dropdown's Left and Right, in percentage points.
const VOLUME_STEP: i64 = 5;

/// One logical row of the Speaker dropdown, in the order the frame paints it:
/// the volume row, the mute row, then — while the device part is enabled —
/// the system default row and each live sink. The separator between the mute
/// and the device parts belongs to the paint and is never a row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SpeakerRow {
    Volume,
    Mute,
    /// The "System default" row, which chooses `None`.
    SystemDefault,
    /// A live sink of this machine, keyed by its stable `node.name`.
    Device(String),
}

/// The dropdown's logical rows for one state: the volume and mute rows, the
/// system default row, and each live sink. The device rows paint in every
/// availability — a disabled device part paints them dimmed and takes no press
/// — so the list always names this machine's devices; [`row_takes_cursor`]
/// decides which rows the cursor and Enter reach.
pub(super) fn speaker_rows(state: Option<&OutputDevicesState>) -> Vec<SpeakerRow> {
    let mut rows = vec![
        SpeakerRow::Volume,
        SpeakerRow::Mute,
        SpeakerRow::SystemDefault,
    ];
    if let Some(state) = state {
        rows.extend(
            state
                .sinks
                .iter()
                .map(|sink| SpeakerRow::Device(sink.name.clone())),
        );
    }
    rows
}

/// Whether the device part takes a press here: only while mbv's audio is local,
/// so a Cast receiver, an Emby Session, a remote Player owner, and an
/// unreachable `PipeWire` leave the device rows disabled (spec
/// `local-audio-output` "The device part is disabled when the audio is not
/// local" and "An unreachable `PipeWire` disables the device part").
pub(super) fn device_part_enabled(availability: &AudioOutputAvailability) -> bool {
    matches!(availability, AudioOutputAvailability::Local { .. })
}

/// Whether `row` takes the cursor: the volume and mute rows always, and the
/// device rows only while the device part is enabled, so a disabled row never
/// takes the cursor or an Enter.
fn row_takes_cursor(row: &SpeakerRow, device_part: bool) -> bool {
    device_part || matches!(row, SpeakerRow::Volume | SpeakerRow::Mute)
}

/// Move the cursor one row the dropdown paints, wrapping, and skipping every
/// row that takes no press. A cursor left on a row that no longer takes one —
/// the availability changed under an open dropdown — starts from its own place
/// or the next row after it.
fn move_speaker_cursor(cursor: &mut usize, down: bool, rows: &[SpeakerRow], device_part: bool) {
    let reachable: Vec<usize> = rows
        .iter()
        .enumerate()
        .filter(|(_, row)| row_takes_cursor(row, device_part))
        .map(|(index, _)| index)
        .collect();
    let count = reachable.len();
    if count == 0 {
        return;
    }
    let place = reachable
        .iter()
        .position(|index| *index == *cursor)
        .or_else(|| reachable.iter().position(|index| *index >= *cursor))
        .unwrap_or(0);
    let next = if down {
        (place + 1) % count
    } else {
        (place + count - 1) % count
    };
    *cursor = reachable[next];
}

/// The index of the checked row, where the dropdown opens with local audio:
/// the chosen sink's row while the state holds that sink, else the system
/// default row, which is checked while mbv has made no choice. `None` while no
/// state names a device and while the chosen sink has left the list, so the
/// cursor then opens on the volume row.
fn checked_row(state: Option<&OutputDevicesState>, rows: &[SpeakerRow]) -> Option<usize> {
    let state = state?;
    match state.chosen.as_ref() {
        Some(choice) => rows
            .iter()
            .position(|row| matches!(row, SpeakerRow::Device(sink) if *sink == choice.sink_name)),
        None => rows
            .iter()
            .position(|row| matches!(row, SpeakerRow::SystemDefault)),
    }
}

/// One logical row as the frame carries it: the row, its device description,
/// the marks the dropdown paints, and whether it takes a press (design D8 of
/// `local-audio-output`, design D9 of `output-priority`). The checked row is
/// the one mbv's streams use — the chosen sink's, or the system default row
/// while mbv has made no choice — and the system default mark names the sink
/// the streams follow with no choice. The output priority's mark rides the
/// checked device row only while the ranking chose it.
fn speaker_frame_row(
    row: SpeakerRow,
    state: Option<&OutputDevicesState>,
    device_part: bool,
) -> GuiSpeakerRow {
    let choice = state.and_then(|state| state.chosen.as_ref());
    let chosen = choice.map(|choice| choice.sink_name.as_str());
    match row {
        SpeakerRow::Volume => GuiSpeakerRow {
            row: GuiSpeakerRowKind::Volume,
            label: None,
            marks: GuiSpeakerRowMarks::default(),
            disabled: false,
        },
        SpeakerRow::Mute => GuiSpeakerRow {
            row: GuiSpeakerRowKind::Mute,
            label: None,
            marks: GuiSpeakerRowMarks::default(),
            disabled: false,
        },
        SpeakerRow::SystemDefault => GuiSpeakerRow {
            row: GuiSpeakerRowKind::SystemDefault,
            label: None,
            marks: GuiSpeakerRowMarks {
                checked: chosen.is_none(),
                system_default: false,
                // A `None` choice has no source, so "System default" never
                // carries the output priority's mark (design D9).
                auto: false,
            },
            disabled: !device_part,
        },
        SpeakerRow::Device(name) => {
            let default_sink = state.and_then(|state| state.default_sink.as_deref());
            // The description is the sink's own; a name the state no longer
            // lists paints as itself, so a row built from a stale list still
            // names a device instead of a blank line.
            let label = state
                .and_then(|state| {
                    state
                        .sinks
                        .iter()
                        .find(|sink| sink.name == name)
                        .map(|sink| sink.description.clone())
                })
                .unwrap_or_else(|| name.clone());
            let auto = choice.is_some_and(|choice| {
                choice.source == ChoiceSource::Priority && choice.sink_name == name
            });
            GuiSpeakerRow {
                row: GuiSpeakerRowKind::Device(name.clone()),
                label: Some(label),
                marks: GuiSpeakerRowMarks {
                    checked: chosen == Some(name.as_str()),
                    system_default: default_sink == Some(name.as_str()),
                    auto,
                },
                disabled: !device_part,
            }
        }
    }
}

impl GuiSpeakerDropdown {
    /// The Speaker dropdown's key rules (spec `local-audio-output` "Every
    /// Speaker control action has key and pointer paths"): unmodified Up and
    /// Down move the wrapping cursor over the rows that take a press, Left and
    /// Right step the volume by [`VOLUME_STEP`] percentage points through the
    /// clamped absolute intent, `m` toggles the shown Player owner's mute,
    /// Enter chooses a device row, Esc closes, and every other chord is
    /// dropped — the overlay owns the keyboard while it is open. The rows and
    /// the volume are read once before the borrow, so a sink that left the
    /// list since the last frame redirects neither the cursor nor Enter, and a
    /// disabled device row takes neither.
    pub(super) fn apply_key(
        &mut self,
        key: KeyEvent,
        rows: &[SpeakerRow],
        device_part: bool,
        volume: i64,
    ) -> OverlayKeyOutcome {
        self.cursor = self.cursor.min(rows.len().saturating_sub(1));
        match key.code {
            Key::Up if key.modifiers.is_empty() => {
                move_speaker_cursor(&mut self.cursor, false, rows, device_part);
                OverlayKeyOutcome::Consumed
            }
            Key::Down if key.modifiers.is_empty() => {
                move_speaker_cursor(&mut self.cursor, true, rows, device_part);
                OverlayKeyOutcome::Consumed
            }
            Key::Left if key.modifiers.is_empty() => {
                OverlayKeyOutcome::SetVolume(volume - VOLUME_STEP)
            }
            Key::Right if key.modifiers.is_empty() => {
                OverlayKeyOutcome::SetVolume(volume + VOLUME_STEP)
            }
            Key::Char('m') if key.modifiers.is_empty() => OverlayKeyOutcome::ToggleMute,
            Key::Enter if key.modifiers.is_empty() => {
                Self::choose_row(rows.get(self.cursor), device_part)
            }
            Key::Esc if key.modifiers.is_empty() => OverlayKeyOutcome::Dismiss,
            _ => OverlayKeyOutcome::Consumed,
        }
    }

    /// Enter's outcome for the row under the cursor: a device row or the
    /// system default row is a choice while the device part is enabled, and
    /// the volume and mute rows take no Enter. A cursor left on a device row
    /// that a changed availability disabled takes no Enter either, so the
    /// dropdown stays open instead of closing on a choice nothing applies.
    fn choose_row(row: Option<&SpeakerRow>, device_part: bool) -> OverlayKeyOutcome {
        match row {
            Some(SpeakerRow::SystemDefault | SpeakerRow::Device(_)) if !device_part => {
                OverlayKeyOutcome::Consumed
            }
            Some(SpeakerRow::SystemDefault) => OverlayKeyOutcome::ChooseDevice(None),
            Some(SpeakerRow::Device(name)) => OverlayKeyOutcome::ChooseDevice(Some(name.clone())),
            Some(SpeakerRow::Volume | SpeakerRow::Mute) | None => OverlayKeyOutcome::Consumed,
        }
    }
}

impl GuiCore {
    /// Toggle the Speaker dropdown (design D8 of `local-audio-output`): the
    /// Queue header bar's icon press opens it, and the same press or Esc
    /// closes it.
    /// No key opens it — the icon's pointer act is the opener. The cursor
    /// starts on the checked device row while the audio is local, and on the
    /// volume row otherwise.
    pub fn toggle_gui_speaker_dropdown(&mut self) {
        if matches!(self.gui.overlay, Some(GuiOverlay::SpeakerDropdown(_))) {
            self.gui.overlay = None;
            return;
        }
        let snapshot = self.app.audio_output_snapshot();
        let availability = self.app.audio_output_availability();
        let rows = speaker_rows(snapshot);
        let cursor = if device_part_enabled(&availability) {
            checked_row(snapshot, &rows).unwrap_or(0)
        } else {
            0
        };
        self.gui.overlay = Some(GuiOverlay::SpeakerDropdown(GuiSpeakerDropdown { cursor }));
    }

    /// The open Speaker dropdown as the frame carries it (design D8 of
    /// `local-audio-output`), or `None` while it is closed. One build reads the
    /// live output snapshot, the availability, and the shown Player owner's
    /// volume facts, so a sink that appears or leaves reaches the window on the
    /// next frame without a reopen, and the rows a press addresses are the rows
    /// the window paints.
    #[must_use]
    pub fn gui_speaker_frame(&self) -> Option<GuiSpeaker> {
        let Some(GuiOverlay::SpeakerDropdown(dropdown)) = &self.gui.overlay else {
            return None;
        };
        let snapshot = self.app.audio_output_snapshot();
        let availability = self.app.audio_output_availability();
        let device_part = device_part_enabled(&availability);
        let rows: Vec<GuiSpeakerRow> = speaker_rows(snapshot)
            .into_iter()
            .map(|row| speaker_frame_row(row, snapshot, device_part))
            .collect();
        let status = self.app.shown_playback_status();
        Some(GuiSpeaker {
            // The list is live, so a sink that left since the last frame can
            // leave the cursor past its end: it clamps against what is painted.
            cursor: dropdown.cursor.min(rows.len().saturating_sub(1)),
            volume: LocalPlaybackTarget::volume_level(self.app()),
            // The range end follows the value's source: the shown owner's
            // `volume_max` while it is active, the idle clamp the volume keys
            // use while it is not (the status default of 130 does not apply
            // to `ui_volume`). An active maximum stops at 255, because
            // `SetVolume` carries a `u8` and the intent clamps there: a longer
            // range would paint a value no drag could send.
            volume_max: if status.active {
                status.volume_max.min(i64::from(u8::MAX))
            } else {
                IDLE_VOLUME_MAX
            },
            muted: LocalPlaybackTarget::displayed_mute(self.app()),
            availability,
            rows,
        })
    }

    /// The device mbv's audio plays through on this machine (design D9 of
    /// `local-audio-output`), or `None` while the audio plays elsewhere or
    /// `PipeWire` is unreachable: the playback-target chooser's local-row
    /// subtitle, which takes no press of its own.
    pub(crate) fn gui_local_output_device(&self) -> Option<String> {
        match self.app.audio_output_availability() {
            AudioOutputAvailability::Local { current_device } => current_device,
            AudioOutputAvailability::Remote { .. } | AudioOutputAvailability::Unavailable => None,
        }
    }
}
