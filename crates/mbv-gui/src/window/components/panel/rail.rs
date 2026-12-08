//! PANEL BASE's rail state (`gui-component-architecture` design D1, D10; the
//! port of `CollapsedRail`, task 5.7 / add-tauri-gui-client row 6.6): the panel
//! collapsed to 72 px by the `z` toggle. The canvas's rail is the artwork with
//! the played fraction as a ring around it, the transport's play/pause and next,
//! the remaining time, and the control that expands the panel again.
//!
//! The expand control sends the `collapse` target, so its press runs the same
//! `z` toggle the expanded header's control runs — one core path for both
//! directions, as the toggle's own rule ("pressing `z` again restores the
//! previous state") requires. The rail paints nothing else: the queue and the
//! footer belong to the expanded artboard, and the core keeps their state while
//! the rail is up (the `gui-client` spec: the window holds no interaction
//! state).
//!
//! Each of the rail's three controls sends its own act (design D8, task 10.4):
//! the control names the target it painted and the core runs the per-target
//! handling, so no point is resolved for it. The artwork reports no region
//! either: a press on it acts on nothing (the visual slot's chrome menu is a
//! surface the window does not present), so the rail reports nothing (task
//! 10.5).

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

/// The ring's geometry: the size and stroke the rail paints around the artwork.
/// Both are numbers the played arc's `stroke-dasharray` is computed from, so they
/// stay constants rather than look tokens.
const RING_SIZE_PX: f32 = 52.0;
const RING_STROKE_PX: f32 = 3.0;
const RING_RADIUS_PX: f32 = (RING_SIZE_PX - RING_STROKE_PX) / 2.0;
const RING_CIRCUMFERENCE_PX: f32 = 2.0 * std::f32::consts::PI * RING_RADIUS_PX;
const ART_SIZE_PX: f32 = RING_SIZE_PX - 2.0 * RING_STROKE_PX - 4.0;

/// The props of the collapsed rail (the `CollapsedRail` props).
#[derive(Props, Debug, Clone, PartialEq)]
pub(super) struct CollapsedRailProps {
    /// The artwork the window carries for the active item (design D10):
    /// the playback section arms it on a change and `Panel` keeps it, so
    /// the rail paints the same art the expanded artboard showed. `None`
    /// while the window has carried none.
    #[props(default)]
    pub art: Option<GuiArtRef>,
}

/// The collapsed rail: the ring and transport centred, the remaining time
/// under them, and the expand control at the bottom.
#[component]
pub(super) fn CollapsedRail(props: CollapsedRailProps) -> Element {
    let sections = consume_context::<Sections>();
    let playhead = consume_context::<Playhead>();
    // The window's link, the edge a control's press leaves through (design
    // D8). A tree without one sends no act.
    let link = try_consume_context::<CoreLink>();

    let playback = sections.playback.cloned();
    // Whether the transport is paused: the anchor's fact (design D5). `true`
    // while no anchor holds — the idle transport paints a play control.
    let paused = playhead.anchor.cloned().is_none_or(|anchor| anchor.paused);
    // The played fraction the ring paints, clamped to `[0, 1]`: the
    // playhead's prediction (design D5).
    let progress = playhead.fraction.cloned();
    // The played arc's length in ring pixels.
    let played_arc = crate::window::input::f32_from_f64(progress) * RING_CIRCUMFERENCE_PX;
    let ring_centre = RING_SIZE_PX / 2.0;
    // The remaining time paints only while the runtime is known (the
    // the former client `$runtimeTicks > 0`).
    let show_remaining = playhead.runtime.cloned() > 0;
    let remaining = playhead.remaining.cloned();
    // The next control's glyph paints strong while it acts, and muted while it
    // does not.
    let next_tone = if playback.availability.next {
        IconButtonTone::Strong
    } else {
        IconButtonTone::Muted
    };
    // The play circle's glyph takes the accent while the transport is paused,
    // and the focus accent while it plays.
    let play_tone = if paused {
        IconButtonTone::Accent
    } else {
        IconButtonTone::Focus
    };
    let attrs = style::rail_attrs();

    rsx! {
        // The rail: the 72 px rail at the right window edge (design D1 of
        // `gui-swap-queue-and-library-sides`), the ring and the transport
        // centred, the remaining time under them, and the expand control at
        // the bottom.
        div {
            style: style::rail_style(),
            ..attrs,
            // The artwork with the played fraction as a ring around it: the
            // track circle in the progress-track role, the arc in the
            // accent. Each circle names `currentColor` and carries its role in
            // its own computed `color`: Blitz serialises the inline svg to usvg
            // for painting, and usvg cannot parse a `var()` in a `stroke`
            // attribute (it drops the stroke), while the serialiser resolves
            // `currentColor` per element.
            div {
                class: "relative flex shrink-0 items-center justify-center",
                style: "width: {RING_SIZE_PX}px; height: {RING_SIZE_PX}px;",
                "data-target": "visualSlot",
                svg {
                    class: "absolute inset-0 -rotate-90",
                    view_box: "0 0 {RING_SIZE_PX} {RING_SIZE_PX}",
                    width: "{RING_SIZE_PX}",
                    height: "{RING_SIZE_PX}",
                    "aria-hidden": "true",
                    circle {
                        cx: "{ring_centre}",
                        cy: "{ring_centre}",
                        r: "{RING_RADIUS_PX}",
                        fill: "none",
                        stroke: "currentColor",
                        style: "color: var(--panel-ring-track);",
                        "stroke-width": "{RING_STROKE_PX}",
                    }
                    circle {
                        cx: "{ring_centre}",
                        cy: "{ring_centre}",
                        r: "{RING_RADIUS_PX}",
                        fill: "none",
                        stroke: "currentColor",
                        style: "color: var(--panel-ring-arc);",
                        "stroke-width": "{RING_STROKE_PX}",
                        "stroke-linecap": "round",
                        "stroke-dasharray": "{played_arc} {RING_CIRCUMFERENCE_PX}",
                    }
                }
                ArtImage {
                    art: props.art.clone(),
                    alt: String::new(),
                    class: "rounded-full object-cover".to_owned(),
                    style: format!("width: {ART_SIZE_PX}px; height: {ART_SIZE_PX}px"),
                    fallback: rsx! {
                        div {
                            class: "rounded-full",
                            style: "width: {ART_SIZE_PX}px; height: {ART_SIZE_PX}px; background: var(--panel-art-fill);",
                        }
                    },
                }
            }
            // The transport's play/pause and next, the rail's two controls
            // (the spec's rail list).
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
                    link.clone(),
                    RegionTarget::QueuePlayback(QueuePlaybackTargetId::Next),
                ),
                attrs: vec![Attribute::new("data-target", "next", None, false)],
            }
            if show_remaining {
                // The remaining time: the same `-M:SS` the expanded
                // scrubber's right end paints, from the playhead's
                // prediction (design D5). The rail paints a literal `-`
                // until the collapsed-states work picks the canvas's U+2212
                // convention up.
                span {
                    class: "font-mono text-xs tabular-nums",
                    style: "color: {role_var(GuiRole::PlaybackMetaFg)};",
                    "data-remaining": "",
                    "-{remaining}"
                }
            }
            span { class: "flex-1" }
            // The expand control (user request 2026-12-08): the `z` toggle's
            // second direction, the same `collapse` target the footer band's
            // control reports. It paints at the exact location the expanded
            // footer's collapse control paints — the footer band's height
            // (`--bar-height`) at the rail's floor, at the column's inner
            // (left) edge with the band's own padding (`--bar-padding`) — so
            // the press target never moves between the two states.
            div {
                class: "flex w-full flex-none items-center",
                style: "height: var(--bar-height); padding: var(--bar-padding);",
                "data-panel-expand-band": "",
                IconButton {
                    glyph: ControlGlyph::ChevronLeft,
                    label: "Expand panel".to_owned(),
                    title: Some("Expand panel (z)".to_owned()),
                    look: IconButtonLook::Chevron,
                    tone: IconButtonTone::Muted,
                    onpress: press_act(
                        link,
                        RegionTarget::QueuePlayback(QueuePlaybackTargetId::Collapse),
                    ),
                    attrs: vec![Attribute::new("data-target", "collapse", None, false)],
                }
            }
        }
    }
}
