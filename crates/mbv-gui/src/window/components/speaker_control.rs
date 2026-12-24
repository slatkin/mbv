//! The Speaker control of the Queue footer (design D8 of `local-audio-output`,
//! moved to the Queue footer's leading edge on user request 2026-12-23): the
//! volume and mute of the shown Player owner, and the move of mbv's own audio
//! streams to another output device of this machine.
//!
//! The control paints as an icon-only dropdown trigger (`PillKind::Trigger`
//! with the Speaker glyph and trailing chevron), sharing the same dropdown box
//! style as the Queue header's playback-target and Queue chooser dropdowns. It
//! leads the Queue footer bar, before the inline video toggle. Its tooltip
//! names the control; an unreachable `PipeWire` paints as unavailable. The
//! facts come from the `speaker` section while the dropdown is closed and from
//! the open dropdown's own frame while it is up, so the two cannot disagree.
//!
//! The dropdown hangs above its control, left-aligned, because the footer sits
//! at the column's floor and the room a card needs is above it, in MENU's
//! chooser look. Its rows are the frame's live list:
//! the volume range row, the mute row, a paint-only separator, the "System
//! default" row, and one row per sink of this machine with the checked,
//! system-default, and Output priority marks. Each row sends its own
//! `GuiPointerAct` — a device row its sink's stable `node.name`, never a
//! position — and the core resolves it against the live state. A row the core
//! disables paints dimmed and takes no press. The window holds no open,
//! cursor, or hover state: the core holds the open fact, the cursor, and the
//! key rules.

use dioxus_native::prelude::*;
use mbv_client_core::AudioOutputAvailability;

use crate::bridge::frame::overlay::GuiOverlayFrame;
use crate::bridge::frame::speaker::{GuiSpeaker, GuiSpeakerRowKind};
use crate::bridge::layout::{RegionTarget, SpeakerTargetId};
use crate::window::channel::{CoreLink, slide_act};
use crate::window::components::control::glyph::ControlGlyph;
use crate::window::components::control::pill::{Pill, PillKind, PillTone};
use crate::window::components::popup::PopupPlacement;
use crate::window::components::popup::menu::entry::{MenuEntry, MenuFlag, MenuMark, MenuTrail};
use crate::window::components::popup::menu::{Menu, MenuLook, MenuRange};
use crate::window::sections::Sections;

/// The card's bottom edge: one gap above the control it is anchored to. The
/// Queue footer sits at the column's floor, so the card always opens upward
/// over the queue rows.
const CARD_ABOVE: &str = "calc(100% + 4px)";

/// The control's accessible name, its tooltip, and its card's heading stem.
const CONTROL_LABEL: &str = "Audio output";

/// The dropdown's heading: what its device part can do here, and where the
/// audio plays while it is not local (spec "The device part is disabled when
/// the audio is not local").
fn speaker_heading(availability: &AudioOutputAvailability) -> String {
    match availability {
        AudioOutputAvailability::Local {
            current_device: Some(device),
        } => format!("Audio output: {device}"),
        AudioOutputAvailability::Local {
            current_device: None,
        } => "Audio output on this machine".to_owned(),
        AudioOutputAvailability::Remote { where_label } => format!("Audio plays on {where_label}"),
        AudioOutputAvailability::Unavailable => "Audio output unavailable".to_owned(),
    }
}

/// The volume row's range: the shown Player owner's volume over its own
/// maximum, in percent. The row's slider is its one control — the value paints
/// as text beside the label — and a slide sends the absolute volume the row
/// names, through the clamped intent the plain volume keys reach.
fn volume_range(speaker: &GuiSpeaker, link: Option<CoreLink>) -> MenuRange {
    let max = speaker.volume_max.max(0);
    let value = speaker.volume.clamp(0, max);
    let on_slide = slide_act(link, RegionTarget::Speaker(SpeakerTargetId::Volume))
        .unwrap_or_else(|| Callback::new(|_value: i64| {}));
    MenuRange {
        label: "Volume".to_owned(),
        value,
        min: 0,
        max,
        text: value.to_string(),
        unit: "%".to_owned(),
        on_slide,
        on_input: None,
        on_commit: None,
        on_cancel: None,
    }
}

/// The dropdown's rows as MENU data: the mute row, "System default", then one
/// row per sink, each carrying its own act. The volume row is the card's range,
/// so it names no entry and takes no cursor; a row the core disables carries no
/// act and paints dimmed, so its press neither acts nor dismisses the card.
fn dropdown_entries(speaker: &GuiSpeaker) -> Vec<MenuEntry> {
    let mut entries = Vec::new();
    for (index, row) in speaker.rows.iter().enumerate() {
        let mut flags = Vec::new();
        if index == speaker.cursor {
            flags.push(MenuFlag::Current);
        }
        if row.disabled {
            flags.push(MenuFlag::Disabled);
        }
        let (label, key, mark, trails, target) = match &row.row {
            GuiSpeakerRowKind::Volume => continue,
            GuiSpeakerRowKind::Mute => (
                "Mute".to_owned(),
                Some("mute".to_owned()),
                Some(MenuMark::Checkbox(speaker.muted)),
                Vec::new(),
                Some(SpeakerTargetId::Mute),
            ),
            GuiSpeakerRowKind::SystemDefault => {
                // The device part's first row sits under the divider that
                // separates it from the volume and mute rows.
                flags.push(MenuFlag::SeparatorBefore);
                (
                    "System default".to_owned(),
                    Some("default".to_owned()),
                    Some(MenuMark::Check(row.marks.checked)),
                    Vec::new(),
                    Some(SpeakerTargetId::SystemDefault),
                )
            }
            GuiSpeakerRowKind::Device(name) => {
                // The Output priority's mark rides beside the system default
                // sink's while the ranking, not the user, chose this device
                // (`output-priority` design D9).
                let mut trails = Vec::new();
                if row.marks.auto {
                    trails.push(MenuTrail::Auto);
                }
                if row.marks.system_default {
                    trails.push(MenuTrail::Default);
                }
                (
                    row.label.clone().unwrap_or_else(|| name.clone()),
                    Some(name.clone()),
                    Some(MenuMark::Check(row.marks.checked)),
                    trails,
                    Some(SpeakerTargetId::Device(name.clone())),
                )
            }
        };
        entries.push(MenuEntry {
            label,
            key,
            mark,
            trails,
            flags,
            target: target.filter(|_| !row.disabled).map(RegionTarget::Speaker),
            ..MenuEntry::default()
        });
    }
    entries
}

/// The Speaker control: the Queue footer's icon-only dropdown trigger and,
/// while the core holds it open, its dropdown above the trigger.
#[component]
pub fn SpeakerControl() -> Element {
    let sections = consume_context::<Sections>();
    // The window's link: a headless test's tree has none, so no press leaves it.
    let link = try_consume_context::<CoreLink>();

    let speaker = match sections.overlay.cloned() {
        Some(GuiOverlayFrame::SpeakerDropdown(speaker)) => Some(speaker),
        _ => None,
    };
    // The closed dropdown's facts ride their own section; the open one carries
    // the availability on its frame, built in the same tick.
    let availability = speaker.as_ref().map_or_else(
        || sections.speaker.cloned().availability,
        |speaker| speaker.availability.clone(),
    );
    let open = speaker.is_some();
    let chevron = if open {
        ControlGlyph::ChevronUp
    } else {
        ControlGlyph::ChevronDown
    };
    rsx! {
        div {
            style: "position: relative; display: flex; align-items: center; flex: none;",
            "data-speaker-anchor": "",
            Pill {
                label: String::new(),
                kind: PillKind::Trigger,
                tone: PillTone::Neutral,
                glyph: Some(ControlGlyph::Speaker),
                trail: Some(chevron),
                target: Some(RegionTarget::Speaker(SpeakerTargetId::Control)),
                attrs: vec![
                    Attribute::new("data-speaker-control", "", None, false),
                    Attribute::new("aria-label", CONTROL_LABEL, None, false),
                    // The control's short action label, which the shared tooltip
                    // framework paints (design D5 of `gui-tooltips`): the device
                    // the card names, never a second name for the control.
                    Attribute::new("data-tooltip", CONTROL_LABEL, None, false),
                    Attribute::new("aria-expanded", open.to_string(), None, false),
                    Attribute::new("data-availability", availability_token(&availability), None, false),
                ],
            }
            if let Some(speaker) = speaker.as_ref() {
                {speaker_dropdown(speaker, link)}
            }
        }
    }
}

/// The availability's paint name: the fact a test reads on the control and on
/// its card, so the two cannot disagree about which form painted.
fn availability_token(availability: &AudioOutputAvailability) -> &'static str {
    match availability {
        AudioOutputAvailability::Local { .. } => "local",
        AudioOutputAvailability::Remote { .. } => "remote",
        AudioOutputAvailability::Unavailable => "unavailable",
    }
}

/// The open dropdown: MENU's card above the control, with the heading, the
/// volume range row, and the mute and device rows.
fn speaker_dropdown(speaker: &GuiSpeaker, link: Option<CoreLink>) -> Element {
    let heading = speaker_heading(&speaker.availability);
    let range = volume_range(speaker, link);
    let entries = dropdown_entries(speaker);
    rsx! {
        Menu {
            look: MenuLook::Chooser,
            // The card's leading edge is the control's, because the control
            // leads the Queue footer, and it opens upward. `[data-popup]`
            // consumes all four edges, so the placement names each one: `bottom`
            // is the gap above the anchor, `top` resets to `auto` so the
            // chooser look's `--popup-top` does not pin the card's top edge,
            // `left` is `0`, and `right` is `auto`.
            placement: PopupPlacement {
                top: Some("auto".to_owned()),
                bottom: Some(CARD_ABOVE.to_owned()),
                left: Some("0".to_owned()),
                right: Some("auto".to_owned()),
                ..PopupPlacement::default()
            },
            label: Some(CONTROL_LABEL.to_owned()),
            heading: Some(heading),
            range: Some(range),
            entries,
            // The card owns no act of its own, and it must still stop a press
            // at itself: the window root closes the open overlay on every press
            // it receives, so a press on the volume value's field or on the
            // card's padding would dismiss the dropdown. MENU installs the stop
            // only for the card that passes an inside press.
            on_press: Some(Callback::new(|()| {})),
            attrs: vec![
                Attribute::new("data-speaker-menu", "", None, false),
                Attribute::new(
                    "data-availability",
                    availability_token(&speaker.availability),
                    None,
                    false,
                ),
            ],
        }
    }
}

#[cfg(test)]
mod tests;
