//! PANEL BASE's compact strip (`gui-component-architecture` design D1, D10; the
//! port of `CompactStrip`, task 5.7 / add-tauri-gui-client row 6.6): the state a
//! container shorter than 520 px paints. The canvas's strip is a 96×54 still, the
//! title, its meta line (the parent line and the next item), a thin progress
//! line, and the transport's play/pause and next.
//!
//! The strip is size-driven, so it paints no collapse or fold control: the `z`
//! key still collapses it to the rail through the core, and the rail's own
//! control brings the panel back. Both controls send the `QueuePlayback` target
//! ids, so a press runs the same core arms as the expanded header's controls.
//!
//! The strip has a second mount in the panel level (`super::LibraryPlaybackPanel`):
//! the Library column paints it while the Queue column is hidden, so the miniview
//! keeps its now-playing panel when a section press takes the Queue away
//! (`queue-playback-panel` *The Library playback panel renders exactly when the
//! queue column is hidden*). It paints this same strip, so the two panels carry
//! one content and one transport.
//!
//! A press on one of the strip's two transport controls sends its own act
//! (design D8, task 10.4): the control names the target it painted and the core
//! runs the per-target handling, so no point is resolved for it. The still
//! reports no region either: a press on the artwork acts on nothing (the visual
//! slot's chrome menu is a surface the window does not present), so the strip
//! reports nothing (task 10.5).

use dioxus_native::prelude::*;

use super::style;

use crate::art::GuiArtRef;
use crate::bridge::frame::theme::GuiRole;
use crate::bridge::layout::{QueuePlaybackTargetId, RegionTarget};
use crate::window::channel::{CoreLink, press_act};
use crate::window::components::art_image::ArtImage;
use crate::window::components::control::glyph::ControlGlyph;
use crate::window::components::control::icon_button::{IconButton, IconButtonLook, IconButtonTone};
use crate::window::playhead::Playhead;
use crate::window::sections::Sections;
use crate::window::theme::role_var;
use crate::window::truncate::{TextStyle, Truncate};

/// The props of the compact strip (the `CompactStrip` props, in order).
#[derive(Props, Debug, Clone, PartialEq)]
pub(super) struct CompactStripProps {
    /// The next item's title (`GuiQueueSummary.nextTitle`, review of this
    /// row's finding P2), `None` while no slot follows the playhead.
    #[props(default)]
    pub next: Option<String>,
    /// The artwork the window carries for the active item (design D10).
    #[props(default)]
    pub art: Option<GuiArtRef>,
}

/// The compact strip: the still at the leading edge, the title and meta
/// lines in the middle, and the transport at the trailing edge.
#[component]
pub(super) fn CompactStrip(props: CompactStripProps) -> Element {
    let sections = consume_context::<Sections>();
    let playhead = consume_context::<Playhead>();
    // The window's link, the edge a transport press leaves through (design
    // D8). A tree without one sends no act.
    let link = try_consume_context::<CoreLink>();

    let playback = sections.playback.cloned();
    // Whether the transport is paused: the anchor's fact (design D5). `true`
    // while no anchor holds — the idle transport paints a play control.
    let paused = playhead.anchor.cloned().is_none_or(|anchor| anchor.paused);
    // The played fraction of the thin progress line, clamped to `[0, 1]`:
    // the playhead's prediction (design D5).
    let progress = playhead.fraction.cloned();
    // The meta line: the parent line and the next item, whichever the frame
    // carries, joined as one truncating line.
    let meta = [
        playback.parent_line.clone(),
        props.next.as_ref().map(|next| format!("Next: {next}")),
    ]
    .into_iter()
    .flatten()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join(" · ");
    // The next control's glyph paints strong while it acts, and muted while it
    // does not; the play circle's glyph takes the accent while paused and the
    // focus accent while it plays.
    let next_tone = if playback.availability.next {
        IconButtonTone::Strong
    } else {
        IconButtonTone::Muted
    };
    let play_tone = if paused {
        IconButtonTone::Accent
    } else {
        IconButtonTone::Focus
    };
    let attrs = style::strip_attrs();

    rsx! {
        // The strip: one row across the column's top, the still at the
        // leading edge, the title and meta lines in the middle, and the
        // transport at the trailing edge. The thin progress line sits under
        // the meta line.
        div {
            style: style::panel_style(),
            ..attrs,
            div {
                style: style::still_style(),
                "data-target": "visualSlot",
                ArtImage {
                    art: props.art.clone(),
                    alt: String::new(),
                    class: "h-full w-full object-cover".to_owned(),
                    fallback: rsx! {
                        div {
                            class: "h-full w-full",
                            style: "background: var(--panel-art-fill);",
                        }
                    },
                }
            }
            div {
                class: "flex min-w-0 flex-1 flex-col",
                style: "gap: var(--panel-strip-line-gap);",
                Truncate {
                    text: playback.now_playing_title.clone().unwrap_or_default(),
                    class: String::new(),
                    css: format!(
                        "font-size: 15px; font-weight: 500; letter-spacing: 0.04em; color: {};",
                        role_var(GuiRole::PlaybackTitleFg)
                    ),
                    style: TextStyle::sans(15.0, 500.0).tracking(0.04),
                }
                if !meta.is_empty() {
                    Truncate {
                        text: meta,
                        class: "text-xs".to_owned(),
                        css: format!("color: {};", role_var(GuiRole::PlaybackContextFg)),
                        style: TextStyle::sans(12.0, 400.0),
                    }
                }
                // The thin progress line: the played fraction over the track.
                span {
                    style: style::progress_track_style(),
                    "data-progress": "",
                    span {
                        style: style::progress_fill_style(progress),
                    }
                }
            }
            IconButton {
                glyph: if paused {
                    ControlGlyph::Play
                } else {
                    ControlGlyph::Pause
                },
                label: (if paused { "Play" } else { "Pause" }).to_owned(),
                tooltip: (if paused { "Play" } else { "Pause" }).to_owned(),
                look: IconButtonLook::Rail,
                tone: play_tone,
                onpress: press_act(
                    link.clone(),
                    RegionTarget::QueuePlayback(QueuePlaybackTargetId::PlayPause),
                ),
                attrs: vec![Attribute::new("data-target", "playPause", None, false)],
            }
            IconButton {
                glyph: ControlGlyph::SkipForward,
                label: "Next".to_owned(),
                tooltip: "Next".to_owned(),
                look: IconButtonLook::RailNext,
                tone: next_tone,
                onpress: press_act(
                    link,
                    RegionTarget::QueuePlayback(QueuePlaybackTargetId::Next),
                ),
                attrs: vec![Attribute::new("data-target", "next", None, false)],
            }
        }
    }
}
