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
//! A press on one of the strip's two transport controls sends its own act
//! (design D8, task 10.4): the control names the target it painted and the core
//! runs the per-target handling, so no point is resolved for it. The still keeps
//! its region report, because a press on the artwork would act on nothing (the
//! visual slot's chrome menu is a surface the window does not present).

use dioxus_native::prelude::*;

use super::style;

use crate::art::GuiArtRef;
use crate::bridge::frame::theme::GuiRole;
use crate::bridge::intent::{GuiPointerAct, GuiPointerGesture};
use crate::bridge::layout::{QueuePlaybackTargetId, RegionTarget};
use crate::window::channel::CoreLink;
use crate::window::components::art_image::ArtImage;
use crate::window::components::control::glyph::ControlGlyph;
use crate::window::components::control::icon_button::{IconButton, IconButtonLook, IconButtonTone};
use crate::window::layout::region_set::use_region_set;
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

/// The press one strip control sends (design D8, task 10.4): the control names
/// the target it painted and the core runs the per-target handling the hit map
/// reaches today. A tree with no link — a headless test paints none — sends
/// nothing. The rail shares this helper, because the two compact states paint
/// the same transport controls.
pub(super) fn press_act(link: Option<CoreLink>, target: RegionTarget) -> Option<Callback<()>> {
    let link = link?;
    Some(Callback::new(move |()| {
        link.pointer_act(GuiPointerAct {
            target,
            gesture: GuiPointerGesture::Press,
        });
    }))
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

    // Each paint that moved a region reports (design D1): the region set's one
    // effect watches the playback band and the layout epoch. The transport
    // controls report no region — their press sends its own act (design D8) —
    // so the still's slot is the strip's one region.
    let watch_playback = sections.playback;
    let region_set = use_region_set(0, move || {
        let _playback = watch_playback.cloned();
    });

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
                onmounted: region_set.mark(RegionTarget::QueuePlayback(
                    QueuePlaybackTargetId::VisualSlot,
                )),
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
                    class: "font-semibold".to_owned(),
                    css: format!("color: {};", role_var(GuiRole::PlaybackTitleFg)),
                    style: TextStyle::sans(16.0, 600.0),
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
                title: Some((if paused { "Play" } else { "Pause" }).to_owned()),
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
                title: Some("Next".to_owned()),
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
