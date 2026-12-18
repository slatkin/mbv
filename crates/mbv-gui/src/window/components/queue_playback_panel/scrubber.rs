//! The scrubber seam (task 5.3, `gui-queue-panel-redesign` design D4): the
//! port of `QueuePlaybackPanel`'s scrubber block — one full-width seek row
//! holding the track, the played fill, and the thumb, with the time tip while
//! the pointer is on the row. The clocks are the transport row's
//! (`art_stage.rs`), so the row is the whole of this component.
//!
//! The scrubber paints the canvas geometry. Its hover state is its own (design
//! D8: "Every component takes pointer input through Dioxus handlers on its own
//! nodes"): a move over the row resolves the pointer against the bar the row
//! measured, and the track grows with the tip. A press on the row sends its
//! own seek act (design D8, task 10.5): the component derives the fraction from
//! the bar it measured, so the press no longer needs a region report. A drag is the window's one gesture
//! (`gui-component-architecture` design D9): a press on the row arms it and
//! captures the pointer on the row (`upgrade-dioxus-alpha4` design D4), motion
//! past the threshold starts it, and every admitted motion sends the seek act.
//! The bar's scrub rule is `admit_scrub`'s, moved here with the gesture: a drag
//! seeks only while the pointer is inside the bar's measured box, so a drag
//! off the bar stops seeking.

use std::time::Instant;

use dioxus_native::prelude::*;
use mbv_surfaces::HitRegion;
use mbv_surfaces::seekbar::{SEEKBAR_SCRUB_INTERVAL, seek_fraction};
use mbv_ui_msg::Position;

use crate::bridge::intent::{GuiPointerAct, GuiPointerGesture};
use crate::bridge::layout::{QueuePlaybackTargetId, RegionTarget};
use crate::window::channel::CoreLink;
use crate::window::components::gesture::{DragGesture, DragHandlers, DragPoint};
use crate::window::input::f32_from_f64;
use crate::window::layout::length_moved;
use crate::window::playhead::Playhead;
use crate::window::sections::Sections;
use crate::window::theme::{EfToken, ef_var};
use crate::window::time::format_duration_short;

#[cfg(test)]
mod tests;

/// The seek row's height at scale 1.0 (design D3, D4): the whole row is the
/// bar's painted area, so this is the bar's hit area.
pub(super) const SEEK_ROW_HEIGHT_PX: f32 = 14.0;

/// The track's height at scale 1.0, at rest and while the pointer is on the
/// row (design D4).
const TRACK_REST_PX: f32 = 4.0;
const TRACK_HOVER_PX: f32 = 6.0;

/// The thumb's diameter at scale 1.0, at rest and while the pointer is on the
/// row (design D4).
const THUMB_REST_PX: f32 = 14.0;
const THUMB_HOVER_PX: f32 = 16.0;

/// The rest track's grey: `--ef-grey2` at 28 % (design D4).
const TRACK_OPACITY: f32 = 0.28;

/// The thumb's ring width at scale 1.0 (design D4): `--ef-bg-dim` around the
/// green circle.
const THUMB_RING_PX: f32 = 2.0;

/// The distance the time tip sits above the row's top edge, in unscaled
/// pixels: a tip is not a row size (design D4).
const HOVER_TIP_OFFSET_PX: f64 = -22.0;

/// Admit one scrub of the painted `bar` for a drag from `origin` to `at`
/// (`mbv_surfaces::seekbar::scrub_fraction`'s rule, moved into the scrubber by
/// `gui-component-architecture` design D9): the bar must hold both the press
/// and the pointer, and one admitted scrub per [`SEEKBAR_SCRUB_INTERVAL`]
/// keeps a sweep from sending a seek per motion. `None` when the drag is not a
/// scrub of this bar or the interval is still running.
fn admit_scrub(
    bar: HitRegion,
    origin: DragPoint,
    at: DragPoint,
    last_scrub: Option<Instant>,
    now: Instant,
) -> Option<f64> {
    if !bar.contains(position(origin)) || !bar.contains(position(at)) {
        return None;
    }
    if last_scrub.is_some_and(|last| now.duration_since(last) < SEEKBAR_SCRUB_INTERVAL) {
        return None;
    }
    seek_fraction(bar, at.x)
}

/// The press's answer (task 13.35): the seek act it sends and whether it arms
/// the window's drag.
struct PressAnswer {
    /// The fraction along the bar the press names, or `None` when the bar does
    /// not hold the press: a press outside the bar's span seeks nothing, as a
    /// drag that anchored there is not a scrub of this bar.
    seek: Option<f64>,
    /// Whether the press arms the window's drag. An open overlay owns the press
    /// (the core dismisses it and consumes the seek), so that press arms no
    /// drag: a drag armed here would send its motions as seeks once the
    /// dismissal closed the overlay.
    arms_drag: bool,
}

/// Answer one press on the row (task 13.35): its column on the bar the row
/// measured is the seek it sends, and an open overlay leaves it no drag.
fn press_answer(bar: Option<HitRegion>, origin: DragPoint, overlay_open: bool) -> PressAnswer {
    let seek = bar
        .filter(|bar| bar.contains(position(origin)))
        .and_then(|bar| seek_fraction(bar, origin.x));
    PressAnswer {
        seek,
        arms_drag: !overlay_open,
    }
}

/// The drag's logical point as the neutral position the bar's rules read.
fn position(point: DragPoint) -> Position {
    Position {
        x: point.x,
        y: point.y,
    }
}

/// Arm the scrub drag at the press's `origin` (design D4): every admitted
/// motion sends the seek act through `link`, and the release and cancel leave
/// the bar as they are because each admitted motion has already sent its seek.
fn arm_scrub_drag(
    gesture: &mut DragGesture,
    bar: Signal<Option<HitRegion>>,
    origin: DragPoint,
    last_scrub: Signal<Option<Instant>>,
    link: CoreLink,
) {
    let on_move = Callback::new(move |at: DragPoint| {
        let Some(bar) = bar.cloned() else {
            return;
        };
        let mut last_scrub = last_scrub;
        let now = Instant::now();
        let admitted = admit_scrub(bar, origin, at, *last_scrub.peek(), now);
        let Some(fraction) = admitted else {
            return;
        };
        last_scrub.set(Some(now));
        link.pointer_act(GuiPointerAct {
            target: RegionTarget::QueuePlayback(QueuePlaybackTargetId::Seekbar),
            gesture: GuiPointerGesture::Seek(f32_from_f64(fraction)),
        });
    });
    // The release ends the drag and a cancel leaves it with no effect: every
    // admitted motion has already sent its seek, as the canvas drag's motions
    // did.
    let on_drop = Callback::new(|_: DragPoint| {});
    let on_cancel = Callback::new(|()| {});
    gesture.arm(origin, DragHandlers::new(on_move, on_drop, on_cancel));
}

/// Drive the captured drag's motion (design D4): the bar captured the pointer
/// on its press, so the motion is this row's wherever the pointer is. Returns
/// whether this row kept the motion, so the caller stops the window root from
/// driving it again.
fn drive_drag_move(
    gesture: Option<DragGesture>,
    drag_here: &mut Signal<bool>,
    activity_link: Option<&CoreLink>,
    at: DragPoint,
) -> bool {
    if !*drag_here.peek() {
        return false;
    }
    let Some(mut gesture) = gesture else {
        return false;
    };
    if !gesture.armed() {
        // The release landed and ended the drag without this row seeing it:
        // this row has none to drive.
        drag_here.set(false);
        return false;
    }
    gesture.pointer_move(at);
    if let Some(link) = activity_link {
        link.pointer_activity();
    }
    true
}

/// The scrubber's own signals: the bar the row measured, the clock of the last
/// admitted scrub, and the row's mounted handle the drag captures the pointer
/// through.
#[derive(Clone, Copy)]
struct ScrubSignals {
    bar: Signal<Option<HitRegion>>,
    last_scrub: Signal<Option<Instant>>,
    mounted: Signal<Option<Event<MountedData>>>,
}

/// Answer one press on the bar (design D4, D9): send its seek, then arm the
/// window's drag and capture the pointer on the row through `signals`' mounted
/// handle. A press with an overlay open sends its seek but arms no drag, and a
/// press that does not move stays a click.
fn press_scrub(
    event: &PointerEvent,
    gesture: Option<DragGesture>,
    link: Option<CoreLink>,
    sections: Option<&Sections>,
    signals: ScrubSignals,
    drag_here: &mut Signal<bool>,
) {
    if !matches!(
        event.data.trigger_button(),
        Some(dioxus_html::input_data::MouseButton::Primary)
    ) {
        return;
    }
    // A new press cancels a drag already under way (design D4): the capture
    // sends the press here, and this row's press arms the new drag.
    if let Some(mut gesture) = gesture
        && gesture.captured()
    {
        gesture.cancel();
    }
    let Some(link) = link else {
        return;
    };
    let point = event.data.client_coordinates();
    let origin = DragPoint::from_client(point.x, point.y);
    let overlay_open = sections.is_some_and(|sections| sections.overlay.peek().is_some());
    let answer = press_answer(signals.bar.cloned(), origin, overlay_open);
    if let Some(fraction) = answer.seek {
        link.pointer_act(GuiPointerAct {
            target: RegionTarget::QueuePlayback(QueuePlaybackTargetId::Seekbar),
            gesture: GuiPointerGesture::Seek(f32_from_f64(fraction)),
        });
    }
    if !answer.arms_drag {
        return;
    }
    let Some(mut gesture) = gesture else {
        return;
    };
    arm_scrub_drag(&mut gesture, signals.bar, origin, signals.last_scrub, link);
    // The bar has no child control that needs the click, so the capture starts
    // with the press (design D4): every motion and the release then reach this
    // row wherever the pointer goes.
    if let Some(mounted) = signals.mounted.cloned() {
        gesture.capture(mounted, event.pointer_id());
        drag_here.set(true);
    }
}

/// End the captured drag on the release: the row has none left to drive.
fn end_drag(gesture: Option<DragGesture>, drag_here: &mut Signal<bool>, at: DragPoint) {
    if !*drag_here.peek() {
        return;
    }
    drag_here.set(false);
    if let Some(mut gesture) = gesture {
        gesture.pointer_up(at);
    }
}

/// The time the pointer's `fraction` along the bar names, from the track
/// runtime the playhead holds: the same conversion the frame's hover section
/// ran (`bridge::frame::scrubber_hover`), so the tip's text is unchanged.
fn hover_time_label(runtime_ticks: i64, fraction: f64) -> String {
    let ticks = mbv_emby_model::seconds_to_ticks(
        fraction * mbv_emby_model::ticks_to_seconds(runtime_ticks),
    );
    format_duration_short(ticks / mbv_emby_model::TICKS_PER_SECOND)
}

/// The scrubber (`main` audits 9–12; `gui-queue-panel-redesign` design D4):
/// one full-width row, 14 px tall at scale 1.0, holding the track, the played
/// fill, and the thumb. A press on the row sends its own seek act, and the
/// drag reads the row's own measured bar.
///
/// Every length in the row multiplies by the control rows' `--player-scale`
/// (`gui-art-player-overlay` design D3): the rows shrink as one unit, so the
/// track, the thumb, and the tip keep their places inside the row at any
/// scale. The time tip above the row is not a row size and keeps its pixels.
///
/// The played fraction is the playhead's; the hover facts are the row's own.
#[component]
pub fn Scrubber() -> Element {
    let playhead = consume_context::<Playhead>();
    // The window's one drag gesture (design D9) and the link its seek act
    // leaves through. A tree without them — a headless test paints no drag —
    // arms nothing and keeps the row's press path alone.
    let gesture = try_consume_context::<DragGesture>();
    let link = try_consume_context::<CoreLink>();
    // The window's open overlay, read at press time: an open overlay owns the
    // press, so the press dismisses it and arms no drag.
    let sections = try_consume_context::<Sections>();
    // The row's painted region, measured on the row's own resize, and the
    // clock of the last admitted scrub: the drag resolves the pointer against
    // both.
    let mounted: Signal<Option<Event<MountedData>>> = use_signal(|| None);
    let bar: Signal<Option<HitRegion>> = use_signal(|| None);
    let last_scrub: Signal<Option<Instant>> = use_signal(|| None);
    // The row's own hover fraction (design D8): the pointer's place along the
    // bar the row measured. `None` while the pointer is away from the row.
    let hover: Signal<Option<f64>> = use_signal(|| None);
    // Whether the press under way captured the pointer on this row (design
    // D4): only the row that captured drives its own drag's motion, release,
    // and lost capture. The capture applies on the press, so the row's
    // handlers keep receiving the pointer wherever it goes.
    let mut drag_here: Signal<bool> = use_signal(|| false);
    let bar_resize = bar_resize(mounted, bar);

    // The played fraction of the row, clamped to `[0, 1]`: the playhead's
    // prediction (design D5 of `gui-art-player-overlay`).
    let progress_pct = playhead.fraction.cloned() * 100.0;
    let runtime_ticks = playhead.runtime.cloned();
    // The row's hover facts: the pointer's fraction and the time it names.
    // They drive the bar's hover chrome, so the track grows with the tip and
    // the state survives a drag (design D4).
    let hover_fraction = hover.cloned();
    let hovered = hover_fraction.is_some();
    let track_px = if hovered {
        TRACK_HOVER_PX
    } else {
        TRACK_REST_PX
    };
    let thumb_px = if hovered {
        THUMB_HOVER_PX
    } else {
        THUMB_REST_PX
    };
    // Every part of the bar centres on the row's middle line.
    let track_top_px = (SEEK_ROW_HEIGHT_PX - track_px) / 2.0;
    let thumb_top_px = (SEEK_ROW_HEIGHT_PX - thumb_px) / 2.0;
    let track_radius_px = track_px / 2.0;
    // The row answers the pointer by growing its track and showing its tip, so
    // the shared veil stays off it: `--hover-veil: transparent` is the one
    // exception the seekbar takes from the `box-shadow` rule.
    let row_style = format!(
        "height: calc({SEEK_ROW_HEIGHT_PX}px * var(--player-scale)); --hover-veil: transparent;"
    );
    // A move over the row resolves the pointer against the row's measured
    // bar: the tip follows the pointer and the track grows while it is on the
    // bar. A move the bar does not hold, and the pointer's leave, clear the
    // preview.
    let activity_link = link.clone();
    let on_pointermove = move |event: PointerEvent| {
        let mut hover = hover;
        let point = event.data.client_coordinates();
        let at = DragPoint::from_client(point.x, point.y);
        let fraction = bar
            .cloned()
            .filter(|bar| bar.contains(position(at)))
            .and_then(|bar| seek_fraction(bar, at.x));
        if hover.cloned() != fraction {
            hover.set(fraction);
        }
        // The captured drag's motion is this row's to drive (design D4): the
        // capture sends it here wherever the pointer is. The root reports the
        // pointer activity of every motion it forwards, so this row reports the
        // activity of the motion it keeps.
        if drive_drag_move(gesture, &mut drag_here, activity_link.as_ref(), at) {
            event.stop_propagation();
        }
    };
    let on_pointerleave = move |_: PointerEvent| {
        let mut hover = hover;
        if hover.cloned().is_some() {
            hover.set(None);
        }
    };
    // The row's press seeks to its column (the `gui-client` spec's "a press on
    // the bar SHALL seek", task 10.5): the component derives the fraction from
    // the bar it measured, so the press needs no region report. The same press
    // arms the window's drag (design D9): only the primary button drags, as the
    // Queue row's press rules. Motion past the threshold starts the drag, so a
    // press that does not move stays a click. A press with an overlay open
    // still sends its seek act — the core's gate dismisses the overlay and
    // consumes the seek — but arms no drag: the motions after the dismissal
    // would otherwise arrive as seeks the dismissal no longer covers.
    let on_pointerdown = move |event: PointerEvent| {
        let signals = ScrubSignals {
            bar,
            last_scrub,
            mounted,
        };
        press_scrub(
            &event,
            gesture,
            link.clone(),
            sections.as_ref(),
            signals,
            &mut drag_here,
        );
    };
    // The release ends the drag. The root reports the release's pointer
    // activity; this row ends the drag the capture delivered it.
    let on_pointerup = move |event: PointerEvent| {
        let point = event.data.client_coordinates();
        end_drag(
            gesture,
            &mut drag_here,
            DragPoint::from_client(point.x, point.y),
        );
    };
    // A capture the system takes away ends the drag with no effect (design D4):
    // the cancel path releases the capture when the store still holds one.
    let on_lost_pointer_capture = move |_: PointerEvent| {
        drag_here.set(false);
        if let Some(mut gesture) = gesture {
            gesture.cancel();
        }
    };
    let track_style = format!(
        "top: calc({track_top_px}px * var(--player-scale)); height: calc({track_px}px * var(--player-scale)); background: {}; opacity: {TRACK_OPACITY}; border-radius: calc({track_radius_px}px * var(--player-scale));",
        ef_var(EfToken::Grey2)
    );
    let played_style = format!(
        "top: calc({track_top_px}px * var(--player-scale)); height: calc({track_px}px * var(--player-scale)); background: {}; border-radius: calc({track_radius_px}px * var(--player-scale));",
        ef_var(EfToken::Green)
    );
    let thumb_style = format!(
        "top: calc({thumb_top_px}px * var(--player-scale)); width: calc({thumb_px}px * var(--player-scale)); height: calc({thumb_px}px * var(--player-scale)); background: {}; box-shadow: 0 0 0 calc({THUMB_RING_PX}px * var(--player-scale)) {};",
        ef_var(EfToken::Green),
        ef_var(EfToken::BgDim)
    );
    rsx! {
        div {
            class: "relative",
            role: "slider",
            tabindex: 0,
            "aria-label": "Seek",
            "aria-valuemin": "0",
            "aria-valuemax": "100",
            "aria-valuenow": "{progress_pct.round()}",
            style: "{row_style}",
            "data-target": "seekbar",
            onmounted: move |event: Event<MountedData>| {
                let mut mounted = mounted;
                mounted.set(Some(event));
            },
            onresize: bar_resize,
            onpointerdown: on_pointerdown,
            onpointermove: on_pointermove,
            onpointerup: on_pointerup,
            onpointerleave: on_pointerleave,
            onlostpointercapture: on_lost_pointer_capture,
            if let Some(fraction) = hover_fraction {
                // The time tip at the pointer's position. No frame and no
                // chapter name ride it (design D4).
                HoverPreview { fraction, time_label: hover_time_label(runtime_ticks, fraction) }
            }
            div {
                class: "absolute inset-x-0",
                "data-track": "",
                style: "{track_style}",
            }
            div {
                class: "absolute left-0",
                "data-played": "",
                style: "{played_style} width: {progress_pct}%;",
            }
            div {
                class: "absolute -translate-x-1/2 rounded-full",
                "data-thumb": "",
                style: "{thumb_style} left: {progress_pct}%;",
            }
        }
    }
}

/// Measure the row's painted bar (design D5, D9): a press and a drag resolve
/// the pointer against the bar, so the row's `onresize` handler re-reads its
/// box. The border box the event names is the bar's size; the box's origin is
/// the one fact a resize event does not carry, so the handler re-reads the
/// mounted handle's client rect for it (D5's position non-goal keeps that read
/// for the position). A size that moves by half a pixel or less writes nothing
/// (D5), and a row without a mounted handle stays unmeasured.
fn bar_resize(
    mounted: Signal<Option<Event<MountedData>>>,
    mut bar: Signal<Option<HitRegion>>,
) -> impl FnMut(Event<ResizeData>) + 'static {
    move |event: Event<ResizeData>| {
        let Ok(border) = event.data().get_border_box_size() else {
            return;
        };
        let width = f32_from_f64(border.width);
        let height = f32_from_f64(border.height);
        if let Some(held) = bar.cloned()
            && !length_moved(Some(held.width), width)
            && !length_moved(Some(held.height), height)
        {
            return;
        }
        let mounted = mounted.cloned();
        spawn(async move {
            let Some(event) = mounted else {
                return;
            };
            let Ok(rect) = event.get_client_rect().await else {
                return;
            };
            let measured = HitRegion::new(
                f32_from_f64(rect.origin.x),
                f32_from_f64(rect.origin.y),
                width,
                height,
            );
            if bar.cloned() != Some(measured) {
                bar.set(Some(measured));
            }
        });
    }
}

/// The hover preview's props: the hovered position's facts.
#[derive(Props, Clone, PartialEq)]
struct HoverPreviewProps {
    /// The pointer's fraction along the painted bar.
    fraction: f64,
    /// The time at the pointer's position, formatted by the TUI's shared
    /// duration formatter. The window paints the text verbatim.
    time_label: String,
}

impl std::fmt::Debug for HoverPreviewProps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HoverPreviewProps")
            .field("fraction", &self.fraction)
            .field("time_label", &self.time_label)
            .finish()
    }
}

/// The hover preview's block: the time label chip at the pointer's position
/// (design D4), on the menu fill, in tabular figures (change `gui-ui-refresh`
/// design D1), so the time the pointer names keeps one width as it moves.
#[component]
fn HoverPreview(props: HoverPreviewProps) -> Element {
    let hover_pct = props.fraction * 100.0;
    let offset = HOVER_TIP_OFFSET_PX;
    rsx! {
        div {
            class: "pointer-events-none absolute z-10 -translate-x-1/2",
            style: "left: {hover_pct}%; top: {offset}px;",
            div {
                class: "font-mono tabular-nums",
                style: format!(
                    "font-size: 11px; padding: 2px 6px; border-radius: 3px; background: {}; color: {};",
                    ef_var(EfToken::Bg2),
                    ef_var(EfToken::Fg)
                ),
                "{props.time_label}"
            }
        }
    }
}
