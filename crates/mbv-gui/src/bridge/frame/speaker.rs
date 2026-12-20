//! The Speaker dropdown's frame part (design D8 and D9 of
//! `local-audio-output`): the cursor over its logical rows, the shown Player
//! owner's volume facts, the device part's availability, and each row with the
//! marks the window paints.
//!
//! The rows are the core's live list, built on every frame from the output
//! snapshot and the availability, so a sink that appears or leaves is visible
//! without a reopen. The separator between the volume and the device parts is
//! the window's: it is no row and takes no cursor.
//!
//! The device rows paint in every availability: a row the core disables paints
//! dimmed and takes no press, so the list never hides the devices of the
//! machine the user reads it from.

use mbv_client_core::AudioOutputAvailability;

/// The Speaker control's own facts while its dropdown is closed (design D8 of
/// `local-audio-output`): what the device part can do here, where the audio
/// plays while it is not local, and whether the shown owner is muted. The
/// control's tooltip and its dropdown's heading read it, and the open dropdown
/// carries the same values on [`GuiSpeaker`](super::speaker::GuiSpeaker).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiSpeakerControl {
    /// What the device part can do here, and where the audio plays otherwise.
    pub availability: AudioOutputAvailability,
    /// Whether the shown Player owner is muted: the fact the mute row's toggle
    /// reads when the dropdown is open, so the rail's Mute control can name the
    /// action its press takes (design D5 of `gui-tooltips`) while the dropdown is
    /// closed.
    pub muted: bool,
}

/// The open Speaker dropdown, as the window paints it (design D8 of
/// `local-audio-output`). The overlay frame carries it only while the dropdown
/// is open, so the variant's presence is the open fact.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiSpeaker {
    /// The cursor's index in [`Self::rows`], clamped to the live list.
    pub cursor: usize,
    /// The shown Player owner's volume: the level the volume row paints and
    /// steps from. The mute never zeroes it — the mute row carries the mute.
    pub volume: i64,
    /// The shown Player owner's maximum volume, clamped at 255: the volume
    /// row's range end, so it names only values a drag can send. `SetVolume`
    /// carries a `u8`, and the intent clamps an owner's larger maximum there,
    /// so the frame reports the same limit the intent applies.
    pub volume_max: i64,
    /// Whether the shown Player owner is muted: the mute row's toggle state.
    pub muted: bool,
    /// What the device part can do here, and — while the audio plays elsewhere
    /// — where it plays instead. The header and the control's tooltip read it.
    pub availability: AudioOutputAvailability,
    /// The dropdown's logical rows in paint order: the volume row, the mute
    /// row, the system default row, and each live sink of this machine. A row
    /// of a disabled device part paints too, carrying
    /// [`disabled`](GuiSpeakerRow::disabled), so the window shows this
    /// machine's devices and takes no press on them. The volume and mute rows
    /// always take their keys and presses: the shown Player owner's volume
    /// works for every attach.
    pub rows: Vec<GuiSpeakerRow>,
}

/// One logical row of the Speaker dropdown, with the marks it paints.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuiSpeakerRow {
    /// What the row is, and so what a press or Enter on it sends.
    pub row: GuiSpeakerRowKind,
    /// The description a device row paints. `None` for the rows whose label
    /// the window owns: the volume, mute, and "System default" rows.
    pub label: Option<String>,
    /// The marks this row paints.
    pub marks: GuiSpeakerRowMarks,
    /// Whether the row takes no press: the device part is disabled while
    /// mbv's audio is not local, and while `PipeWire` is unreachable. The row
    /// still paints, so the list names this machine's devices.
    pub disabled: bool,
}

/// The marks one Speaker dropdown row paints.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GuiSpeakerRowMarks {
    /// Whether this row is the device mbv's audio streams use: the chosen
    /// sink's row, or the "System default" row while mbv has made no choice.
    pub checked: bool,
    /// Whether this row is the system default sink: the second mark a device
    /// row paints, so the sink the streams follow with no choice is visible.
    pub system_default: bool,
    /// Whether the Output priority chose this device: the mark the checked
    /// device row carries while the ranking, not the user, moved mbv's streams
    /// to it. "System default" never carries it, because a `None` choice has no
    /// source (`output-priority` design D9).
    pub auto: bool,
}

/// What one Speaker dropdown row is (design D8 of `local-audio-output`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuiSpeakerRowKind {
    /// The volume row: Left and Right step it, and its range paints 0 through
    /// [`GuiSpeaker::volume_max`].
    Volume,
    /// The mute row: a press toggles the shown Player owner's mute.
    Mute,
    /// The "System default" row: a press removes mbv's device choice.
    SystemDefault,
    /// A live sink of this machine: the stable `node.name` a press sends, never
    /// its position in the list.
    Device(String),
}
