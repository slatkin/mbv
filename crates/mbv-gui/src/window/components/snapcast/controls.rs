//! The Snapcast screen's row controls (`add-snapcast-service` tasks 7.5, 7.7):
//! what one control press on one row sends, the stream pick a group row opens,
//! the row menu the window has open, the Snapclients the user marked, and the
//! row whose name the user edits.
//!
//! The rows ride LIST BASE, so a row painter builds its controls from the data
//! the screen hands the level, and every control reports through the one press
//! path below. A painted control and a test therefore press the same path, and
//! the volume slider's pointer map is pure, so neither needs a layout to press
//! it. The row menu's commands take the same path: a move, a latency, a
//! deletion, and a stream control each leave through [`press_snapcast_row`],
//! and the latency's typed text maps to its milliseconds in a pure function.
//! The rename's Enter and Esc take the same path too: the open draft's text is
//! what Enter sends, and Esc sends nothing.

use dioxus_native::prelude::*;

use mbv_client_core::{SnapcastMoveTarget, StreamControlCommand};

use crate::bridge::frame::list::GuiRowKey;
use crate::gui_core::GuiSnapcastCommand;
use crate::window::list_states::RenameDraft;

/// The latency range the row menu's slider covers, in milliseconds.
pub(crate) const LATENCY_MIN_MS: i64 = 0;
pub(crate) const LATENCY_MAX_MS: i64 = 500;

/// The digits a latency value draft keeps: the value field takes digits only,
/// at most this many.
const LATENCY_DIGITS: usize = 5;

/// The volume track's width where the pane has the room, in logical pixels:
/// the mockup's 220 px, and the slider's own default before any measurement.
pub(crate) const VOLUME_TRACK_PX: f32 = 220.0;

/// The least track a narrow pane leaves, in logical pixels.
pub(crate) const MIN_TRACK_PX: f32 = 80.0;

/// The track width a pane of `pane` logical pixels leaves its rows: the
/// mockup's 220 px where there is room, and the space about 250 px of name,
/// latency, mute, percent, gaps, and padding leave otherwise.
#[must_use]
pub(crate) fn track_width(pane: f32) -> f32 {
    (pane - 250.0).clamp(MIN_TRACK_PX, VOLUME_TRACK_PX)
}

/// The row one press names: a group, a Snapclient, or a stream, by its
/// Snapserver id, never by a row position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SnapcastTarget {
    /// One group row.
    Group(String),
    /// One Snapclient row, under its group.
    Client(String),
    /// One stream row.
    Stream(String),
}

/// One control's press on a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SnapcastPress<'a> {
    /// Flip the row's mute.
    Mute,
    /// Set the row's volume to a percent.
    Volume(i64),
    /// Move the group to the stream. A Snapclient row offers none.
    Stream(&'a str),
    /// Move the row's Snapclient into a group, or into a group of its own.
    MoveTo(Option<&'a str>),
    /// Set the row's Snapclient latency to a millisecond value.
    SetLatency(i64),
    /// Send one play control to the stream. A stream row sends only the
    /// controls its properties allow.
    StreamControl(StreamControlCommand),
}

/// The row menu the window has open: the row it names and the client point the
/// press opened it at. The window owns the open row menu (design D8 of
/// `add-snapcast-service`), as it owns the stream pick.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct RowMenu {
    /// The row whose menu is open, by its stable key.
    pub(crate) key: GuiRowKey,
    /// The press's client x, in logical pixels.
    pub(crate) x: f32,
    /// The press's client y, in logical pixels.
    pub(crate) y: f32,
}

/// The stream pick one group row opened: the group, the client point the
/// press opened it at, and the row the keyboard cursor rests on.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct StreamPicker {
    /// The group whose stream the pick changes.
    pub(crate) group_id: String,
    /// The press's client x, in logical pixels.
    pub(crate) x: f32,
    /// The press's client y, in logical pixels.
    pub(crate) y: f32,
    /// The stream the pick's cursor rests on, by its index in the Snapserver's
    /// stream order: the arrow keys move it and Enter picks it.
    pub(crate) selected: usize,
}

/// The screen's row controls: where a control's command goes, and the one open
/// stream pick.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SnapcastControls {
    /// Send one command to the core.
    pub(crate) command: Callback<GuiSnapcastCommand>,
    /// The group whose stream pick is open, `None` while none is.
    pub(crate) picker: Signal<Option<StreamPicker>>,
    /// The row menu the window has open, `None` while none is.
    pub(crate) row_menu: Signal<Option<RowMenu>>,
    /// The open latency value's text while the user drags or types it, `None`
    /// while the value field paints the Snapserver's value.
    pub(crate) latency_draft: Signal<Option<String>>,
    /// The Snapclients the user marked, by their Snapserver ids in mark order:
    /// a marked row paints the marked fill, and a move or a drag takes every
    /// one of them. The mark key that writes it is task 7.8's.
    pub(crate) marked: Signal<Vec<String>>,
    /// The row whose name the user edits and the text typed so far, `None`
    /// while no rename is open: the draft is the window's, as the pick and the
    /// row menu are.
    pub(crate) rename: Signal<Option<RenameDraft>>,
    /// The volume track's width in logical pixels. The pane narrows with the
    /// window, so the screen writes the width its rows have room for and the
    /// slider maps a pointer over it; the window has no usable fixed width
    /// below the mockup's 220 px.
    pub(crate) track: Signal<f32>,
    /// Whether the pane is narrow enough to drop a row's secondary cells (the
    /// latency) and the header's. The screen writes it from the pane's width.
    pub(crate) narrow: Signal<bool>,
}

impl SnapcastControls {
    /// The screen's controls over one command route: the empty picker, no open
    /// row menu or latency draft, no marked Snapclient, and no open rename.
    /// The window builds them once, in its root, so a key the window router
    /// routes and a press on a painted row write the same facts.
    #[must_use]
    pub(crate) fn new(command: Callback<GuiSnapcastCommand>) -> Self {
        Self {
            command,
            picker: Signal::new(None),
            row_menu: Signal::new(None),
            latency_draft: Signal::new(None),
            marked: Signal::new(Vec::new()),
            rename: Signal::new(None),
            track: Signal::new(VOLUME_TRACK_PX),
            narrow: Signal::new(false),
        }
    }

    /// Close the open stream pick and the open row menu, and clear the open
    /// latency draft with the menu. A press outside the two cards runs this —
    /// the section's own press handler closes them inside the section, and the
    /// window root's press handler closes them anywhere else in the window
    /// (the sidebar, another Settings card), so the cards never outlive the
    /// press that lands outside them. A press inside a card stops the root's
    /// handler, so it keeps its card open.
    pub(crate) fn close_open_cards(&self) {
        let mut picker = self.picker;
        if picker.peek().is_some() {
            picker.set(None);
        }
        let mut row_menu = self.row_menu;
        if row_menu.peek().is_some() {
            row_menu.set(None);
            let mut latency_draft = self.latency_draft;
            latency_draft.set(None);
        }
    }
}

/// Run one control press on one row: the command the press sends.
pub(crate) fn press_snapcast_row(
    controls: &SnapcastControls,
    target: &SnapcastTarget,
    press: SnapcastPress<'_>,
) {
    if let Some(command) = press_command(controls, target, press) {
        controls.command.call(command);
    }
}

/// The command one press sends, `None` for a control the row does not offer.
fn press_command(
    controls: &SnapcastControls,
    target: &SnapcastTarget,
    press: SnapcastPress<'_>,
) -> Option<GuiSnapcastCommand> {
    match (target, press) {
        (SnapcastTarget::Group(group_id), SnapcastPress::Mute) => {
            Some(GuiSnapcastCommand::ToggleGroupMute {
                group_id: group_id.clone(),
            })
        }
        (SnapcastTarget::Group(group_id), SnapcastPress::Volume(percent)) => {
            Some(GuiSnapcastCommand::SetGroupVolume {
                group_id: group_id.clone(),
                percent,
            })
        }
        (SnapcastTarget::Group(group_id), SnapcastPress::Stream(stream_id)) => {
            Some(GuiSnapcastCommand::SetGroupStream {
                group_id: group_id.clone(),
                stream_id: stream_id.to_owned(),
            })
        }
        (SnapcastTarget::Client(id), SnapcastPress::Mute) => {
            Some(GuiSnapcastCommand::ToggleClientMute { id: id.clone() })
        }
        (SnapcastTarget::Client(id), SnapcastPress::Volume(percent)) => {
            Some(GuiSnapcastCommand::SetClientVolume {
                id: id.clone(),
                percent,
            })
        }
        (SnapcastTarget::Client(id), SnapcastPress::SetLatency(ms)) => {
            Some(GuiSnapcastCommand::SetLatency { id: id.clone(), ms })
        }
        (SnapcastTarget::Client(id), SnapcastPress::MoveTo(target)) => {
            Some(GuiSnapcastCommand::MoveClients {
                ids: move_ids(controls, id),
                target: move_target(target),
            })
        }
        (SnapcastTarget::Stream(stream_id), SnapcastPress::StreamControl(command)) => {
            Some(GuiSnapcastCommand::StreamControl {
                stream_id: stream_id.clone(),
                command,
            })
        }
        (SnapcastTarget::Client(_), SnapcastPress::Stream(_) | SnapcastPress::StreamControl(_))
        | (
            SnapcastTarget::Group(_),
            SnapcastPress::StreamControl(_)
            | SnapcastPress::SetLatency(_)
            | SnapcastPress::MoveTo(_),
        )
        | (
            SnapcastTarget::Stream(_),
            SnapcastPress::Mute
            | SnapcastPress::Volume(_)
            | SnapcastPress::Stream(_)
            | SnapcastPress::SetLatency(_)
            | SnapcastPress::MoveTo(_),
        ) => None,
    }
}

/// The Snapclients a move carries (spec `gui-snapcast-screen` *Snapclients move
/// between groups*): every marked one while the moved row is marked, else the
/// moved row alone.
fn move_ids(controls: &SnapcastControls, id: &str) -> Vec<String> {
    let marked = controls.marked.peek();
    if marked.iter().any(|marked| marked == id) {
        marked.clone()
    } else {
        vec![id.to_owned()]
    }
}

/// The group a move names: one group, or a group of the Snapclient's own.
fn move_target(target: Option<&str>) -> SnapcastMoveTarget {
    match target {
        Some(group_id) => SnapcastMoveTarget::Group(group_id.to_owned()),
        None => SnapcastMoveTarget::OwnGroup,
    }
}

/// The digits a latency value draft keeps: digits only, at most five.
pub(crate) fn latency_draft(text: &str) -> String {
    text.chars()
        .filter(char::is_ascii_digit)
        .take(LATENCY_DIGITS)
        .collect()
}

/// The milliseconds a typed latency names, `None` while it names none.
pub(crate) fn latency_ms(text: &str) -> Option<i64> {
    let digits = latency_draft(text);
    if digits.is_empty() {
        return None;
    }
    digits.parse().ok()
}

/// The value the latency slider paints: the value held inside the range, so a
/// typed value past its end paints at the end.
pub(crate) fn latency_slider_ms(value: i64) -> i64 {
    value.clamp(LATENCY_MIN_MS, LATENCY_MAX_MS)
}

/// Send the latency a typed value names, `false` while it names none. The
/// value field's Enter runs this, and the menu stays open.
pub(crate) fn commit_latency(
    controls: &SnapcastControls,
    target: &SnapcastTarget,
    text: &str,
) -> bool {
    let Some(ms) = latency_ms(text) else {
        return false;
    };
    press_snapcast_row(controls, target, SnapcastPress::SetLatency(ms));
    true
}

/// Send the name the open rename draft holds, and close the draft: `false`
/// while no draft is open or it names no name. The row's field's Enter runs
/// this, and Esc runs [`cancel_rename`], which sends nothing.
pub(crate) fn commit_rename(controls: &SnapcastControls, target: &SnapcastTarget) -> bool {
    let draft = controls.rename.peek().clone();
    cancel_rename(controls);
    let Some(draft) = draft else {
        return false;
    };
    let Some(command) = rename_command(target, draft.draft.trim()) else {
        return false;
    };
    controls.command.call(command);
    true
}

/// Close the open rename draft and send nothing: Esc runs this.
pub(crate) fn cancel_rename(controls: &SnapcastControls) {
    let mut rename = controls.rename;
    rename.set(None);
}

/// The command a rename sends, `None` while the name is blank or the row keeps
/// no name of its own.
fn rename_command(target: &SnapcastTarget, name: &str) -> Option<GuiSnapcastCommand> {
    if name.is_empty() {
        return None;
    }
    match target {
        SnapcastTarget::Group(group_id) => Some(GuiSnapcastCommand::RenameGroup {
            group_id: group_id.clone(),
            name: name.to_owned(),
        }),
        SnapcastTarget::Client(id) => Some(GuiSnapcastCommand::RenameClient {
            id: id.clone(),
            name: name.to_owned(),
        }),
        SnapcastTarget::Stream(_) => None,
    }
}

/// The word a stream control's press and its accessible name use.
pub(crate) fn stream_control_label(command: StreamControlCommand) -> &'static str {
    match command {
        StreamControlCommand::Play => "play",
        StreamControlCommand::Pause => "pause",
        StreamControlCommand::Next => "next",
        StreamControlCommand::Previous => "previous",
    }
}
