//! PANEL BASE's rail state (`gui-component-architecture` design D1, D10; the
//! port of `CollapsedRail`, task 5.7 / add-tauri-gui-client row 6.6): the panel
//! collapsed to 72 px by the `z` toggle. The canvas's rail is the artwork with
//! the played fraction as a ring around it, the transport's play/pause and next,
//! the remaining time, and the control that expands the panel again.
//!
//! The expand control sends the `collapse` target, so its press runs the same
//! `z` toggle the expanded header's control runs — one core path for both
//! directions, as the toggle's own rule ("pressing `z` again restores the
//! previous state") requires. The rail paints nothing else of the artboard: the
//! queue and the footer belong to the expanded artboard, and the core keeps
//! their state while the rail is up (the `gui-client` spec: the window holds no
//! interaction state).
//!
//! Each of the rail's three controls sends its own act (design D8, task 10.4):
//! the control names the target it painted and the core runs the per-target
//! handling, so no point is resolved for it. The artwork reports no region
//! either: a press on it acts on nothing (the visual slot's chrome menu is a
//! surface the window does not present), so the rail reports nothing (task
//! 10.5).
//!
//! A pinned window's rail carries one more thing (user request 2026-12-14): the
//! window's global header hides at the rail width, so the rail turns into a
//! quick toggle bar — a vertical row of the header's controls, centred in the
//! rail's free space — and its Mute, Snapcast, Unpin, and Close presses work
//! the way the header's controls and the Speaker dropdown's mute row do.

use blitz_shell::{BlitzShellEvent, BlitzShellProxy};
use dioxus_native::prelude::*;

use super::style;

use crate::art::GuiArtRef;
use crate::bridge::frame::theme::GuiRole;
use crate::bridge::layout::{QueuePlaybackTargetId, RegionTarget, SpeakerTargetId};
use crate::gui_core::GuiSnapcastCommand;
use crate::window::app::snapcast_facts;
use crate::window::channel::{CoreLink, press_act};
use crate::window::components::art_image::ArtImage;
use crate::window::components::control::glyph::ControlGlyph;
use crate::window::components::control::icon_button::{IconButton, IconButtonLook, IconButtonTone};
use crate::window::components::progress_ring::{RingGeometry, ring_svg};
use crate::window::components::snapcast::CONNECT_TO_SNAPSERVER_LABEL;
use crate::window::launch::{RedockEvent, ShellCommand};
use crate::window::playhead::Playhead;
use crate::window::sections::Sections;
use crate::window::theme::role_var;
use crate::window::tokens::TypeRole;

/// The ring's geometry: the size and stroke the rail paints around the artwork.
/// Both are numbers the played arc's `stroke-dasharray` is computed from, so they
/// stay constants rather than look tokens.
const RING_SIZE_PX: f32 = 52.0;
const RING_STROKE_PX: f32 = 3.0;
const RING: RingGeometry = RingGeometry {
    size: RING_SIZE_PX,
    radius: (RING_SIZE_PX - RING_STROKE_PX) / 2.0,
    stroke: RING_STROKE_PX,
};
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
    /// Whether the window is pinned (user request 2026-12-14): a pinned
    /// window's rail also paints the quick toggles, because the global
    /// header hides at the rail width.
    #[props(default)]
    pub pinned: bool,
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
    let played = crate::window::input::f32_from_f64(progress);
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
    // The quick toggles the pinned rail paints (user request 2026-12-14):
    // the header is absent at the rail width, so the rail carries the
    // header's trailing controls as one vertical row. The Snapcast control is
    // the header's Connect-to-Snapserver toggle: its tone marks the toggle's
    // state, and Snapcast without a saved setup leaves it disabled.
    let snapcast = snapcast_facts(&sections);
    let snapcast_tone = if snapcast.play_here {
        IconButtonTone::Selected
    } else {
        IconButtonTone::Muted
    };
    // The rail's Mute control is the Speaker dropdown's mute row: it names the
    // action its press takes, so a muted owner's control says `Unmute`
    // (`gui-tooltips` spec: a stateful toggle follows the state). The fact is
    // the one the dropdown's mute row toggles.
    let muted = sections.speaker.cloned().muted;
    let mute_label = if muted { "Unmute" } else { "Mute" };
    // The shell the Pin and Close presses leave through (the header's own
    // path): a press outside a window sends nothing.
    let shell = use_hook(try_consume_context::<BlitzShellProxy>);
    let snapcast_link = link.clone();
    let snapcast_press = snapcast_link.filter(|_| snapcast.acts()).map(|link| {
        let on = !snapcast.play_here;
        Callback::new(move |()| {
            link.snapcast(GuiSnapcastCommand::PlayHere { on });
        })
    });
    let unpin_press = shell.clone().map(|shell| {
        Callback::new(move |()| {
            shell.send_event(BlitzShellEvent::embedder_event(RedockEvent::Unpin));
        })
    });
    let close_press = shell.map(|shell| {
        Callback::new(move |()| {
            shell.send_event(BlitzShellEvent::embedder_event(ShellCommand::CloseCurrent));
        })
    });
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
            // track circle in the progress-track role, the arc in the accent.
            div {
                class: "relative flex shrink-0 items-center justify-center",
                style: "width: {RING_SIZE_PX}px; height: {RING_SIZE_PX}px;",
                "data-target": "visualSlot",
                {ring_svg(RING, played, "var(--panel-ring-track)", "var(--panel-ring-arc)", "absolute inset-0 -rotate-90")}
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
                    link.clone(),
                    RegionTarget::QueuePlayback(QueuePlaybackTargetId::Next),
                ),
                attrs: vec![Attribute::new("data-target", "next", None, false)],
            }
            if show_remaining {
                // The remaining time: the same `-M:SS` the expanded
                // scrubber's right end paints, from the playhead's
                // prediction (design D5). The time is a number, so it paints
                // the small number role (design D1 of `gui-ui-refresh`). The
                // rail paints a literal `-` until the collapsed-states work
                // picks the canvas's U+2212 convention up.
                span {
                    class: "tabular-nums",
                    style: format!(
                        "{} color: {};",
                        TypeRole::SmallNumber.css(),
                        role_var(GuiRole::PlaybackMetaFg)
                    ),
                    "data-remaining": "",
                    "-{remaining}"
                }
            }
            // The quick toggle bar (user request 2026-12-14): the four controls
            // of the header a pinned window hides, in one vertical row centred
            // in the rail's free space. Each press leaves by the path its
            // header control takes, so no state of its own lives here.
            if props.pinned {
                div {
                    class: "flex min-h-0 flex-1 flex-col items-center justify-center gap-2",
                    "data-panel-quick-toggles": "",
                    IconButton {
                        glyph: ControlGlyph::Mute,
                        label: mute_label.to_owned(),
                        tooltip: mute_label.to_owned(),
                        look: IconButtonLook::RailToggle,
                        tone: IconButtonTone::Muted,
                        onpress: press_act(
                            link.clone(),
                            RegionTarget::Speaker(SpeakerTargetId::Mute),
                        ),
                        attrs: vec![Attribute::new("data-rail-mute", "", None, false)],
                    }
                    IconButton {
                        glyph: ControlGlyph::Snapcast,
                        label: CONNECT_TO_SNAPSERVER_LABEL.to_owned(),
                        tooltip: "Snapcast".to_owned(),
                        look: IconButtonLook::RailToggle,
                        tone: snapcast_tone,
                        disabled: !snapcast.acts(),
                        onpress: snapcast_press,
                        attrs: vec![Attribute::new("data-rail-snapcast", "", None, false)],
                    }
                    IconButton {
                        glyph: ControlGlyph::PinOff,
                        label: "Unpin".to_owned(),
                        tooltip: "Unpin".to_owned(),
                        look: IconButtonLook::RailToggle,
                        tone: IconButtonTone::Muted,
                        onpress: unpin_press,
                        attrs: vec![Attribute::new("data-rail-unpin", "", None, false)],
                    }
                    IconButton {
                        glyph: ControlGlyph::Close,
                        label: "Close".to_owned(),
                        tooltip: "Close".to_owned(),
                        look: IconButtonLook::RailToggle,
                        tone: IconButtonTone::Muted,
                        onpress: close_press,
                        attrs: vec![Attribute::new("data-rail-close", "", None, false)],
                    }
                }
            } else {
                span { class: "flex-1" }
            }
            // The expand control (user request 2026-12-08): the `z` toggle's
            // second direction, the same `collapse` target the footer band's
            // control reports. It paints at the exact location the expanded
            // footer's collapse control paints — the footer band's height
            // (`--bar-height`) at the rail's floor, at the column's inner
            // (left) edge with the band's own padding (`--bar-padding`) — so
            // the press target never moves between the two states.
            div {
                class: "flex w-full flex-none items-center justify-end",
                style: "height: var(--bar-height); padding: var(--bar-padding);",
                "data-panel-expand-band": "",
                IconButton {
                    glyph: ControlGlyph::ChevronsRight,
                    label: "Expand panel".to_owned(),
                    tooltip: "Expand panel".to_owned(),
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
