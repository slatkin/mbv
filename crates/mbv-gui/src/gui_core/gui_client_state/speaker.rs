//! The Speaker dropdown's held state and its row rules (design D8 of
//! `local-audio-output`): the logical rows its cursor moves through, the open
//! toggle, and the key rules the router's fall-through reaches.
//!
//! The row list is computed at use time from the live output snapshot and the
//! availability, so this module keeps no copy: a sink that appears or leaves
//! the list is visible on the next frame, and the cursor clamps against what
//! the frame paints.

use mbv_audio_output::AudioOutputSnapshot;
use mbv_client_core::{AudioOutputAvailability, LocalPlaybackTarget};
use mbv_ui_msg::{Key, KeyEvent};

use super::overlay::{GuiOverlay, GuiSpeakerDropdown, OverlayKeyOutcome, move_overlay_cursor};
use crate::bridge::frame::speaker::{GuiSpeaker, GuiSpeakerRow, GuiSpeakerRowKind};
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

/// The dropdown's logical rows for one availability and snapshot: the volume
/// and mute rows always, and the system default row and each live sink only
/// while the device part is enabled, so a disabled device row never takes the
/// cursor.
pub(super) fn speaker_rows(
    availability: &AudioOutputAvailability,
    snapshot: Option<&AudioOutputSnapshot>,
) -> Vec<SpeakerRow> {
    let mut rows = vec![SpeakerRow::Volume, SpeakerRow::Mute];
    if !matches!(availability, AudioOutputAvailability::Local { .. }) {
        return rows;
    }
    rows.push(SpeakerRow::SystemDefault);
    if let Some(snapshot) = snapshot {
        rows.extend(
            snapshot
                .sinks
                .iter()
                .map(|sink| SpeakerRow::Device(sink.name.clone())),
        );
    }
    rows
}

/// The index of the checked row, where the dropdown opens with local audio:
/// the chosen sink's row while the snapshot holds that sink, else the system
/// default row, which is checked while mbv has made no choice. `None` while no
/// snapshot names a device and while the chosen sink has left the list, so the
/// cursor then opens on the volume row.
fn checked_row(snapshot: Option<&AudioOutputSnapshot>, rows: &[SpeakerRow]) -> Option<usize> {
    let snapshot = snapshot?;
    match snapshot.chosen.as_deref() {
        Some(name) => rows
            .iter()
            .position(|row| matches!(row, SpeakerRow::Device(sink) if sink == name)),
        None => rows
            .iter()
            .position(|row| matches!(row, SpeakerRow::SystemDefault)),
    }
}

/// One logical row as the frame carries it: the row, its device description,
/// and the two marks the dropdown paints (design D8 of `local-audio-output`).
/// The checked row is the one mbv's streams use — the chosen sink's, or the
/// system default row while mbv has made no choice — and the system default
/// mark names the sink the streams follow with no choice.
fn speaker_frame_row(row: SpeakerRow, snapshot: Option<&AudioOutputSnapshot>) -> GuiSpeakerRow {
    let chosen = snapshot.and_then(|snapshot| snapshot.chosen.as_deref());
    match row {
        SpeakerRow::Volume => GuiSpeakerRow {
            row: GuiSpeakerRowKind::Volume,
            label: None,
            checked: false,
            system_default: false,
        },
        SpeakerRow::Mute => GuiSpeakerRow {
            row: GuiSpeakerRowKind::Mute,
            label: None,
            checked: false,
            system_default: false,
        },
        SpeakerRow::SystemDefault => GuiSpeakerRow {
            row: GuiSpeakerRowKind::SystemDefault,
            label: None,
            checked: chosen.is_none(),
            system_default: false,
        },
        SpeakerRow::Device(name) => {
            let default_sink = snapshot.and_then(|snapshot| snapshot.default_sink.as_deref());
            // The description is the sink's own; a name the snapshot no longer
            // lists paints as itself, so a row built from a stale list still
            // names a device instead of a blank line.
            let label = snapshot
                .and_then(|snapshot| {
                    snapshot
                        .sinks
                        .iter()
                        .find(|sink| sink.name == name)
                        .map(|sink| sink.description.clone())
                })
                .unwrap_or_else(|| name.clone());
            GuiSpeakerRow {
                row: GuiSpeakerRowKind::Device(name.clone()),
                label: Some(label),
                checked: chosen == Some(name.as_str()),
                system_default: default_sink == Some(name.as_str()),
            }
        }
    }
}

impl GuiSpeakerDropdown {
    /// The Speaker dropdown's key rules (spec `local-audio-output` "Every
    /// Speaker control action has key and pointer paths"): unmodified Up and
    /// Down move the wrapping cursor over the focusable logical rows, Left and
    /// Right step the volume by [`VOLUME_STEP`] percentage points through the
    /// clamped absolute intent, `m` toggles the shown Player owner's mute,
    /// Enter chooses a device row, Esc closes, and every other chord is
    /// dropped — the overlay owns the keyboard while it is open. The rows and
    /// the volume are read once before the borrow, so a sink that left the
    /// list since the last frame redirects neither the cursor nor Enter.
    pub(super) fn apply_key(
        &mut self,
        key: KeyEvent,
        rows: &[SpeakerRow],
        volume: i64,
    ) -> OverlayKeyOutcome {
        self.cursor = self.cursor.min(rows.len().saturating_sub(1));
        match key.code {
            Key::Up if key.modifiers.is_empty() => {
                move_overlay_cursor(&mut self.cursor, false, rows.len());
                OverlayKeyOutcome::Consumed
            }
            Key::Down if key.modifiers.is_empty() => {
                move_overlay_cursor(&mut self.cursor, true, rows.len());
                OverlayKeyOutcome::Consumed
            }
            Key::Left if key.modifiers.is_empty() => {
                OverlayKeyOutcome::SetVolume(volume - VOLUME_STEP)
            }
            Key::Right if key.modifiers.is_empty() => {
                OverlayKeyOutcome::SetVolume(volume + VOLUME_STEP)
            }
            Key::Char('m') if key.modifiers.is_empty() => OverlayKeyOutcome::ToggleMute,
            Key::Enter if key.modifiers.is_empty() => Self::choose_row(rows.get(self.cursor)),
            Key::Esc if key.modifiers.is_empty() => OverlayKeyOutcome::Dismiss,
            _ => OverlayKeyOutcome::Consumed,
        }
    }

    /// Enter's outcome for the row under the cursor: a device row or the
    /// system default row is a choice, and the volume and mute rows take no
    /// Enter.
    fn choose_row(row: Option<&SpeakerRow>) -> OverlayKeyOutcome {
        match row {
            Some(SpeakerRow::SystemDefault) => OverlayKeyOutcome::ChooseDevice(None),
            Some(SpeakerRow::Device(name)) => OverlayKeyOutcome::ChooseDevice(Some(name.clone())),
            Some(SpeakerRow::Volume | SpeakerRow::Mute) | None => OverlayKeyOutcome::Consumed,
        }
    }
}

impl GuiCore {
    /// Toggle the Speaker dropdown (design D8 of `local-audio-output`): the
    /// status row's icon press opens it, and the same press or Esc closes it.
    /// No key opens it — the icon's pointer act is the opener. The cursor
    /// starts on the checked device row while the audio is local, and on the
    /// volume row otherwise.
    pub fn toggle_gui_speaker_dropdown(&mut self) {
        if matches!(self.gui.overlay, Some(GuiOverlay::SpeakerDropdown(_))) {
            self.gui.overlay = None;
            return;
        }
        let snapshot = self.app.audio_output_snapshot();
        let rows = speaker_rows(&self.app.audio_output_availability(), snapshot);
        let cursor = checked_row(snapshot, &rows).unwrap_or(0);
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
        let rows: Vec<GuiSpeakerRow> = speaker_rows(&availability, snapshot)
            .into_iter()
            .map(|row| speaker_frame_row(row, snapshot))
            .collect();
        Some(GuiSpeaker {
            // The list is live, so a sink that left since the last frame can
            // leave the cursor past its end: it clamps against what is painted.
            cursor: dropdown.cursor.min(rows.len().saturating_sub(1)),
            volume: LocalPlaybackTarget::displayed_volume(self.app()),
            volume_max: self.app.shown_playback_status().volume_max,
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
