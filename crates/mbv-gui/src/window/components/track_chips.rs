//! The track chips row (task 5.4, the port of `TrackChips`; design
//! D4a): the video stream's resolved label as a label-only chip (the D4a
//! ruling gives the video chip no popover, so it is not a button), and the
//! audio and subtitle chips, each a button whose press opens the core's
//! track popover. The chips carry no data while the local player is
//! inactive — the chips' source is the local player's stream — so the row
//! paints nothing then, as the status-indicator cluster does.
//!
//! The popover paints from the frame's `trackPopover` overlay — the same
//! projection the chips read, so its rows and the chips cannot disagree —
//! anchored below the chip it belongs to and right-aligned (design DR8),
//! the chosen choice filled and checked and the core's cursor row
//! highlighted. The dialog paints the Menus artboard's chrome (B.4). Its
//! stacking class is the above-panel tier (`z-30`): the stage's top layer
//! sits outside the media box's clip, so a popover that reaches past the
//! artwork's bottom edge paints over the panel's own content and the queue
//! rows below it (`gui-art-player-overlay` D1). The full-window dialogs
//! mount later at the root and so still paint over it. The
//! window holds no open, cursor, or hover state; Esc and a press elsewhere
//! close the popover through the core's key and pointer paths. The subtitle
//! popover's Off row comes first in the frame's choice order; the window
//! paints the order it is given. There is no subtitle-offset control and no
//! video popover (the D4a rulings).
//!
//! The audio chip sends `audioChip` and the subtitle chip `subtitleChip`; the
//! video chip is label-only (the D4a ruling) and sends no act. Each press sends
//! its own `GuiPointerAct` naming the target it painted (design D8, task 10.4):
//! a chip sends its chip target, and a popover row sends its
//! `trackPopoverChoice` index through MENU's own press. The core runs the
//! per-target handling, so no point is resolved against a hit map and the row
//! reports no region: a closed popover cannot leave a stale region swallowing
//! presses on the surfaces beneath it.

use dioxus_native::prelude::*;

use crate::bridge::frame::overlay::{GuiOverlayFrame, GuiTrackChipKind, GuiTrackPopoverChoice};
use crate::bridge::frame::playback::{GuiTrackChip, GuiTrackChips};
use crate::bridge::intent::{GuiPointerAct, GuiPointerGesture};
use crate::bridge::layout::{QueuePlaybackTargetId, RegionTarget};
use crate::window::channel::CoreLink;
use crate::window::components::control::glyph::ControlGlyph;
use crate::window::components::control::pill::{Pill, PillKind, PillTone};
use crate::window::components::popup::menu::entry::{MenuEntry, MenuFlag, MenuTrail};
use crate::window::components::popup::menu::{Menu, MenuLook};

/// The props the `QueuePlaybackPanel` call site passes.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct TrackChipsProps {
    /// The track chips the playback section carries, `None` while the local
    /// player is inactive.
    #[props(default)]
    pub chips: Option<GuiTrackChips>,
    /// The open menu or popover (design D4): the track popover paints
    /// above its chip while it is the open overlay. `None` while none is
    /// open.
    #[props(default)]
    pub overlay: Option<GuiOverlayFrame>,
}

/// The open track popover, or `None` while another overlay (or none) is up.
/// Its `chip` fact picks the chip it anchors to.
type OpenPopover = Option<(GuiTrackChipKind, usize, Vec<GuiTrackPopoverChoice>)>;

/// The open track popover the frame's overlay section carries.
fn open_popover(overlay: Option<&GuiOverlayFrame>) -> OpenPopover {
    match overlay {
        Some(GuiOverlayFrame::TrackPopover {
            chip,
            cursor,
            choices,
        }) => Some((*chip, *cursor, choices.clone())),
        _ => None,
    }
}

/// The press a chip sends (design D8, task 10.4): the chip names the target it
/// painted and the core toggles the popover the target opens. A tree with no
/// link — a headless test paints none — sends nothing.
fn press_act(link: Option<CoreLink>, target: RegionTarget) -> Option<Callback<()>> {
    let link = link?;
    Some(Callback::new(move |()| {
        link.pointer_act(GuiPointerAct {
            target,
            gesture: GuiPointerGesture::Press,
        });
    }))
}

/// The press a popover row sends (design D8, task 10.4): MENU hands the row's
/// own index, which is its `trackPopoverChoice` target, so the core resolves
/// the painted index against the choice list the window shows.
fn row_press(link: Option<CoreLink>) -> Option<Callback<usize>> {
    let link = link?;
    Some(Callback::new(move |index: usize| {
        link.pointer_act(GuiPointerAct {
            target: RegionTarget::QueuePlayback(QueuePlaybackTargetId::TrackPopoverChoice(index)),
            gesture: GuiPointerGesture::Press,
        });
    }))
}

/// The label a chip paints: the chosen choice's label; `Off` while the
/// subtitle chip has no chosen choice (the popover's Off row is then the
/// chosen one), the kind's name while the audio chip's choice is
/// unresolved.
fn chip_label(chip: &GuiTrackChip, kind: GuiTrackChipKind) -> String {
    let chosen = chip
        .chosen
        .and_then(|id| chip.choices.iter().find(|choice| choice.id == id));
    match chosen {
        Some(choice) => choice.label.clone(),
        None => match kind {
            GuiTrackChipKind::Subtitles => "Off".to_owned(),
            GuiTrackChipKind::Audio => "Audio".to_owned(),
        },
    }
}

/// The audio chip's pill text: the chosen track's language code (`EN`), or the
/// choice's label while the track names no language. The popover keeps the
/// full labels (`English AAC Stereo`).
fn audio_chip_text(chips: &GuiTrackChips) -> String {
    if chips.audio_lang_code.is_empty() {
        chip_label(&chips.audio, GuiTrackChipKind::Audio)
    } else {
        chips.audio_lang_code.clone()
    }
}

/// The track chips row, centred under the transport as the canvas draws it:
/// video label, audio chip, subtitle chip — one chip-height row in the
/// chips' mono face with tabular figures (the spec's chips type rule).
/// Each chip and each popover row sends its own press act (design D8), so the
/// row reports no region.
#[component]
pub fn TrackChips(props: TrackChipsProps) -> Element {
    // The window's link, the edge a chip's press leaves through (design D8).
    // A tree without one sends no act.
    let link = try_consume_context::<CoreLink>();

    let popover = open_popover(props.overlay.as_ref());

    // The chips carry no data while the local player is inactive: the row
    // paints nothing then, as the status-indicator cluster does.
    let Some(chips) = props.chips.as_ref() else {
        return rsx! {};
    };
    // An audio-only item paints its codec label alone, as the TUI's cluster
    // does: track switching and subtitles mean nothing for an audio file, so
    // no button paints and no chip region reports.
    if let Some(codec) = chips.audio_only_codec.as_ref() {
        return rsx! {
            div {
                class: "flex items-center justify-center font-mono text-xs tabular-nums",
                Pill {
                    label: codec.clone(),
                    kind: PillKind::Chip,
                    tone: PillTone::Resolution,
                    glyph: Some(ControlGlyph::AudioLines),
                    attrs: vec![Attribute::new("data-chip", "codec", None, false)],
                }
            }
        };
    }
    let audio_press = press_act(
        link.clone(),
        RegionTarget::QueuePlayback(QueuePlaybackTargetId::AudioChip),
    );
    let subtitle_press = press_act(
        link.clone(),
        RegionTarget::QueuePlayback(QueuePlaybackTargetId::SubtitleChip),
    );
    let audio_open = popover
        .as_ref()
        .is_some_and(|(chip, _, _)| *chip == GuiTrackChipKind::Audio);
    let subtitles_open = popover
        .as_ref()
        .is_some_and(|(chip, _, _)| *chip == GuiTrackChipKind::Subtitles);

    rsx! {
        div {
            class: "flex items-center justify-center font-mono text-xs tabular-nums",
            style: "gap: calc(var(--mbv-cell-col) * 2);",
            if let Some(video) = chips.video.as_ref() {
                // The video chip: the resolved stream label only — the D4a
                // ruling gives it no popover, so it is a label, not a button.
                Pill {
                    label: video.clone(),
                    kind: PillKind::Chip,
                    tone: PillTone::Resolution,
                    glyph: Some(ControlGlyph::MonitorPlay),
                    attrs: vec![Attribute::new("data-chip", "video", None, false)],
                }
            }
            div {
                class: "relative",
                Pill {
                    label: audio_chip_text(chips),
                    kind: PillKind::Chip,
                    tone: PillTone::Audio,
                    glyph: Some(ControlGlyph::AudioLines),
                    press: audio_press,
                    attrs: vec![
                        Attribute::new("data-chip", "audio", None, false),
                        Attribute::new("aria-expanded", audio_open.to_string(), None, false),
                    ],
                }
                if audio_open {
                    if let Some((kind, cursor, choices)) = popover.clone() {
                        {
                            rsx! {
                                { track_popover(kind, cursor, &choices, link.clone()) }
                            }
                        }
                    }
                }
            }
            div {
                class: "relative",
                Pill {
                    label: chip_label(&chips.subtitles, GuiTrackChipKind::Subtitles),
                    kind: PillKind::Chip,
                    tone: PillTone::Subtitles,
                    glyph: Some(ControlGlyph::ClosedCaption),
                    press: subtitle_press,
                    attrs: vec![
                        Attribute::new("data-chip", "subtitles", None, false),
                        Attribute::new("aria-expanded", subtitles_open.to_string(), None, false),
                    ],
                }
                if subtitles_open {
                    if let Some((kind, cursor, choices)) = popover.clone() {
                        {
                            rsx! {
                                { track_popover(kind, cursor, &choices, link) }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The track popover (the Menus artboard): the core's live choice list in MENU's
/// popover look below the chip, right-aligned, the chosen choice filled and
/// checked at the row's trailing edge, and the cursor row's text highlighted.
/// Each row's press sends its own `trackPopoverChoice` index through MENU's
/// select callback (design D8). The look's above-panel stacking tier
/// (`gui-art-player-overlay` D1) hangs the card past the artwork and paints it
/// over the panel's content and the queue rows, never under them.
fn track_popover(
    kind: GuiTrackChipKind,
    cursor: usize,
    choices: &[GuiTrackPopoverChoice],
    link: Option<CoreLink>,
) -> Element {
    let dialog_label = match kind {
        GuiTrackChipKind::Audio => "Audio",
        GuiTrackChipKind::Subtitles => "Subtitles",
    };
    let entries = choices
        .iter()
        .enumerate()
        .map(|(index, choice)| {
            let mut flags = vec![MenuFlag::Truncate];
            if choice.chosen {
                flags.push(MenuFlag::Chosen);
            }
            if index == cursor {
                flags.push(MenuFlag::Current);
            }
            MenuEntry {
                label: choice.label.clone(),
                tag: choice.forced.then(|| "forced".to_owned()),
                trails: if choice.chosen {
                    vec![MenuTrail::Check]
                } else {
                    Vec::new()
                },
                flags,
                ..MenuEntry::default()
            }
        })
        .collect();
    rsx! {
        Menu {
            look: MenuLook::Popover,
            label: Some(dialog_label.to_owned()),
            entries,
            on_select: row_press(link),
        }
    }
}
