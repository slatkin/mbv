//! The player stage and its overlay layers (`gui-art-player-overlay` design
//! D1, D6, D8; `gui-queue-panel-redesign` design D2, D3): the stage wrapper,
//! the clipped media box, the top layer with the track chips and the episode
//! badge, and the bottom layer with its scrim and the control rows.
//!
//! The stage is the visual slot: a `relative` wrapper with no clip. The media
//! box is the stage's clipped sibling, so a chip popover that hangs past the
//! artwork is never cut. The top and bottom layers are absolute siblings over
//! the media box; a press on a control reaches that control's own handler, so
//! it never reaches the stage beneath (design D8). The stage reports no region:
//! the panel keeps its mounted event for the control row's scale alone, and
//! hands every handler down as a prop.
//!
//! The control rows are one component ([`ControlRow`]) because two
//! arrangements paint them: the stage's bottom layer, and the no-image column
//! the panel paints for `Placeholder` and `None` artwork, where no stage
//! exists (design D6, D7). [`ChipsAndBadge`] is shared the same way: the top
//! layer holds it, and the no-image column paints it as its own line.
//!
//! The sizes are the canvas's pixels times the measured `--player-scale`
//! (design D3): the panel holds the scale in a window signal and the bottom
//! layer carries it, so the rows and everything inside them shrink as one
//! unit while the no-image column paints it at full size.
//!
//! The auto-hide control is not here: the player panel's right-click menu
//! carries it (gui-player-overlay-menu), so the bottom layer paints the two
//! rows of the design and the stage's height limit names those rows alone.

use dioxus_native::prelude::*;

use crate::art::GuiArtRef;
use crate::bridge::frame::overlay::GuiOverlayFrame;
use crate::bridge::frame::playback::{GuiTrackChips, GuiTransportAvailability};
use crate::window::components::art_image::ArtImage;
use crate::window::components::control::glyph::ControlGlyph;
use crate::window::components::control::icon_button::{IconButton, IconButtonLook, IconButtonTone};
use crate::window::components::control::text_button::{TextButton, TextButtonKind};
use crate::window::components::track_chips::TrackChips;
use crate::window::playhead::Playhead;
use crate::window::theme::{EfToken, ef_var};
use crate::window::time::minus;
use crate::window::tokens::TypeRole;
use crate::window::video_route::{STAGE_BOX_ID, VideoRoute, VideoStage};

use super::scrubber::{SEEK_ROW_HEIGHT_PX, Scrubber};
use super::video_stage::video_frame;

/// The transport row's height at scale 1.0 (design D3): the play/pause
/// circle's 44 px, the row's tallest control.
const TRANSPORT_ROW_HEIGHT_PX: f32 = 44.0;

/// The bottom layer's top pad at scale 1.0 (design D3): the room the seek
/// row's hover time tip paints in, above the bar and over the artwork.
const BOTTOM_PAD_TOP_PX: f32 = 18.0;

/// The gap between the seek row and the transport row at scale 1.0.
const BOTTOM_ROW_GAP_PX: f32 = 16.0;

/// The bottom layer's bottom pad at scale 1.0.
const BOTTOM_PAD_BOTTOM_PX: f32 = 12.0;

/// The bottom layer's side pad at scale 1.0: the seek row and the transport
/// row share one inset, so the bar and the play control start on one edge.
const BOTTOM_SIDE_PAD_PX: f32 = 16.0;

/// The bottom layer's full height at scale 1.0 (design D3): the top pad, the
/// 14 px seek row, the gap, the 44 px transport row, and the bottom pad —
/// the 104 px the canvas names. The scale's one-third share is measured
/// against this height, and every pad scales with the rows, so the layer
/// takes no more than one third of the stage at every height.
pub(super) const BOTTOM_FULL_HEIGHT_PX: f32 = BOTTOM_PAD_TOP_PX
    + SEEK_ROW_HEIGHT_PX
    + BOTTOM_ROW_GAP_PX
    + TRANSPORT_ROW_HEIGHT_PX
    + BOTTOM_PAD_BOTTOM_PX;

/// The control row's scale for a stage `stage_height` px tall (design D3):
/// the row takes at most a third of the stage and never grows past its full
/// size. There is no floor, so the one-third limit holds at every height.
pub(super) fn player_scale(stage_height: f32) -> f32 {
    (stage_height / 3.0 / BOTTOM_FULL_HEIGHT_PX).min(1.0)
}

/// The handlers the control row carries: the panel builds each transport
/// control's press and hands the same set to the stage and to the no-image
/// column (design D1, D8), so one set covers both arrangements. A block that
/// paints no control row passes the default set, whose handlers send and
/// record nothing.
///
/// Every control reports no region: its press sends a `GuiPointerAct` naming
/// the target it painted (design D8, task 10.5), so the core resolves no point
/// for it and the hit map would dispatch the same press a second time.
#[derive(Clone, Copy, Default, PartialEq)]
pub struct ControlRowHandles {
    /// A press on the play/pause button.
    pub play_pause: Option<Callback<()>>,
    /// A press on the Stop button.
    pub stop: Option<Callback<()>>,
    /// A press on the previous button.
    pub previous: Option<Callback<()>>,
    /// A press on the back-10 s button.
    pub seek_back: Option<Callback<()>>,
    /// A press on the forward-30 s button.
    pub seek_forward: Option<Callback<()>>,
    /// A press on the next button.
    pub next: Option<Callback<()>>,
}

/// The stage's props: the artwork, the two overlay layers' facts, and the
/// handles the panel reports.
#[derive(Props, Clone, PartialEq)]
pub struct ArtStageProps {
    /// The artwork the media box paints: `Image` or `Loading` only, because
    /// the panel paints the no-image column for the other states (design D6).
    pub art: GuiArtRef,
    /// The season-and-episode badge, `None` for every kind but an Emby
    /// episode with an ordinal known.
    pub episode_badge: Option<String>,
    /// The track chips the top layer paints, `None` while the local player is
    /// inactive.
    pub chips: Option<GuiTrackChips>,
    /// The open overlay the chips read, `None` while none is open.
    pub overlay: Option<GuiOverlayFrame>,
    /// Whether the transport is paused: the playhead anchor's fact (design
    /// D5).
    pub paused: bool,
    /// Which transport controls are actionable.
    pub availability: GuiTransportAvailability,
    /// Whether the core-owned auto-hide preference is on (design D5).
    pub auto_hide: bool,
    /// Whether the window's video route has video: the media box paints the
    /// route's frame in place of the still, and the stage marks `data-video` so
    /// its layers keep out of the frame's way (design D11, D12).
    pub video: bool,
    /// The control row's scale (design D3): the measured stage height's
    /// one-third share of the rows' full height, never above 1.0.
    pub scale: f32,
    /// The stage's resize event: the panel measures its height for the control
    /// row's scale from it. The stage reports no region.
    pub stage_resize: EventHandler<Event<ResizeData>>,
    /// The control row's handlers.
    pub rows: ControlRowHandles,
}

impl std::fmt::Debug for ArtStageProps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ArtStageProps")
            .field("art", &self.art)
            .field("episode_badge", &self.episode_badge)
            .field("paused", &self.paused)
            .field("availability", &self.availability)
            .field("auto_hide", &self.auto_hide)
            .field("video", &self.video)
            .field("scale", &self.scale)
            .finish_non_exhaustive()
    }
}

/// The stage: the visual slot's `relative` wrapper with no clip, holding the
/// clipped media box and the two absolute overlay layers. The top layer paints
/// the chips and the badge at all times; the bottom layer paints the scrim
/// and the control row.
#[component]
pub fn ArtStage(props: ArtStageProps) -> Element {
    let scale = format!("{:.4}", props.scale);
    let stage_resize = props.stage_resize;
    // The media box's content (design D6, D11): the route's video frame while
    // the route has video, the image, or the empty 16:9 box a loading
    // reference reserves at the panel's width.
    let media = if props.video {
        rsx! {
            VideoFrame {}
        }
    } else if matches!(props.art, GuiArtRef::Image { .. }) {
        rsx! {
            ArtImage {
                art: Some(props.art.clone()),
                alt: String::new(),
                class: "block".to_owned(),
                style: "width: 100%; height: auto;".to_owned(),
                uncapped: true,
            }
        }
    } else {
        rsx! {
            div { style: "width: 100%; aspect-ratio: 16 / 9;" }
        }
    };
    rsx! {
        div {
            class: "stage relative w-full max-w-full",
            style: format!("background: {};", ef_var(EfToken::Player)),
            "data-target": "visualSlot",
            // Each attribute is present only while its fact holds and absent
            // otherwise, never `"false"`: the stylesheet's selectors test
            // presence (design D2).
            "data-auto-hide": props.auto_hide.then_some(""),
            "data-playing": (!props.paused).then_some(""),
            "data-video": props.video.then_some(""),
            onresize: move |event: Event<ResizeData>| stage_resize.call(event),
            // The clip belongs to the media box, never to the stage: the
            // overlay layers and the chip popovers paint past its edges
            // (design D1).
            div { class: "overflow-hidden w-full", {media} }
            // The top layer anchors the chips and the badge. It is a sibling
            // of the clipped media box, so a chip's popover hangs past the
            // artwork's bottom edge and, at its own above-panel stacking
            // class, paints over the panel's content and the queue rows. Its
            // `top` hook is the stylesheet's, as the bottom layer's `bottom`
            // is (design D12).
            div {
                class: "top absolute inset-x-0 top-0",
                style: "padding: 10px 12px;",
                ChipsAndBadge {
                    chips: props.chips.clone(),
                    overlay: props.overlay.clone(),
                    episode_badge: props.episode_badge.clone(),
                }
            }
            div {
                class: "bottom absolute inset-x-0 bottom-0",
                style: "background: rgb(0 0 0 / 0.6); --player-scale: {scale};",
                ControlRow {
                    paused: props.paused,
                    availability: props.availability,
                    rows: props.rows,
                }
            }
        }
    }
}

/// The media box's video frame (design D11): the route's video as the stage's
/// widget, over the element the widget owns.
///
/// This component is the widget's lifetime. A run that has video mounts it and
/// the run that follows mounts a new one, so each mount is a widget that reports
/// its stage mounted and each unmount reports it gone. The window's route comes
/// from the root scope (design D8); a tree with no route paints the box the
/// loading reference reserves, so the column's height never collapses.
///
/// The `object` carries a fixed `id`, which is how the redraw finds the box's
/// rectangle in the document before it presents (design D11).
#[component]
fn VideoFrame() -> Element {
    let route = try_consume_context::<VideoRoute>();
    // The box's height comes from the video's aspect ratio through CSS: Blitz
    // lays an `<object>` out as an ordinary block, never as a replaced element,
    // so the widget's own `intrinsic_sizes` is never asked and a box with no
    // CSS height has none, and a box with no size is never painted.
    let ratio = try_consume_context::<VideoStage>()
        .and_then(|stage| stage.get())
        .unwrap_or(16.0 / 9.0);
    let frame = use_hook(move || route.map(video_frame));
    match frame {
        Some(frame) => rsx! {
            object {
                id: "{STAGE_BOX_ID}",
                "data": frame,
                style: format!("width: 100%; aspect-ratio: {ratio};"),
            }
        },
        None => rsx! {
            div { style: "width: 100%; aspect-ratio: 16 / 9;" }
        },
    }
}

/// The chips-and-badge line's props.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct ChipsAndBadgeProps {
    /// The track chips, `None` while the local player is inactive.
    pub chips: Option<GuiTrackChips>,
    /// The open overlay the chips read.
    pub overlay: Option<GuiOverlayFrame>,
    /// The season-and-episode badge, `None` while the item names none.
    pub episode_badge: Option<String>,
}

/// The chips-and-badge line: the track chips at the left and the episode badge
/// at the right. The stage's top layer and the panel's no-image column paint
/// the same line (design D6).
#[component]
pub fn ChipsAndBadge(props: ChipsAndBadgeProps) -> Element {
    rsx! {
        div {
            class: "flex w-full items-start justify-between",
            style: "gap: 8px;",
            div {
                class: "min-w-0",
                TrackChips { chips: props.chips.clone(), overlay: props.overlay.clone() }
            }
            if let Some(badge) = props.episode_badge.as_ref() {
                // The art badge is a label (design D7 of `gui-ui-refresh`), so
                // it paints the label role: the mono face in caps with the
                // role's tracking, on the column's solid dim fill. Its value
                // keeps its data-type hue.
                span {
                    class: "shrink-0",
                    style: format!(
                        "{} padding: 3px 6px; border-radius: 4px; background: {}; color: var(--canvas-type-count);",
                        TypeRole::Label.css(),
                        ef_var(EfToken::BgDim)
                    ),
                    "{badge}"
                }
            }
        }
    }
}

/// The glyph tone a transport control's availability gives it: its acting
/// role while it acts, the muted role while it does not.
fn availability_tone(available: bool, acting: IconButtonTone) -> IconButtonTone {
    if available {
        acting
    } else {
        IconButtonTone::Muted
    }
}

/// The control row's props.
#[derive(Props, Clone, PartialEq)]
pub struct ControlRowProps {
    /// Whether the transport is paused.
    pub paused: bool,
    /// Which transport controls are actionable.
    pub availability: GuiTransportAvailability,
    /// The row's handlers.
    pub rows: ControlRowHandles,
}

impl std::fmt::Debug for ControlRowProps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ControlRowProps")
            .field("paused", &self.paused)
            .field("availability", &self.availability)
            .finish_non_exhaustive()
    }
}

/// The player controls (design D3): the seek row, then the transport row.
/// The seek row is the [`Scrubber`] alone, full width; the transport row
/// carries play/pause, previous, back 10 s, forward 30 s, and next at its
/// left and the elapsed and `−remaining` clocks at its right. The stage's
/// bottom layer paints the rows over the artwork at the measured
/// `--player-scale`, and the no-image column paints them under its chips
/// line at full size (design D3, D6). The stopped state paints them alone
/// (design D7); the scrubber then paints its empty track, because the
/// playhead predicts no progress.
#[component]
pub fn ControlRow(props: ControlRowProps) -> Element {
    let playhead = consume_context::<Playhead>();
    // The transport's glyphs paint in their acting role while their control
    // acts, and muted while it does not: the primary role for the track
    // controls, the red role for Stop (design D5: the same
    // `availability.stop` flag).
    let previous_tone = availability_tone(props.availability.previous, IconButtonTone::Primary);
    let next_tone = availability_tone(props.availability.next, IconButtonTone::Primary);
    let stop_tone = availability_tone(props.availability.stop, IconButtonTone::Danger);
    // The clocks are the playhead's prediction (design D5 of
    // `gui-art-player-overlay`); the remaining label dims slightly (0.85) to
    // stay secondary, as it did on the scrubber's clock line.
    let elapsed = playhead.elapsed.cloned();
    let remaining = playhead.remaining.cloned();
    // The two rows share the layer's insets, and the gap takes the pad the
    // canvas gives the space between the bar and the transport.
    let column_style = format!(
        "padding: calc({BOTTOM_PAD_TOP_PX}px * var(--player-scale)) calc({BOTTOM_SIDE_PAD_PX}px * var(--player-scale)) calc({BOTTOM_PAD_BOTTOM_PX}px * var(--player-scale)); gap: calc({BOTTOM_ROW_GAP_PX}px * var(--player-scale));"
    );
    let transport_style =
        format!("height: calc({TRANSPORT_ROW_HEIGHT_PX}px * var(--player-scale));");
    // The transport controls sit together at the row's left, tight under the
    // bar; the clocks take the row's trailing edge.
    let transport = rsx! {
        div {
            class: "flex items-center",
            style: "gap: calc(4px * var(--player-scale));",
            IconButton {
                glyph: ControlGlyph::SkipBack,
                label: "Previous".to_owned(),
                tooltip: "Previous".to_owned(),
                look: IconButtonLook::Toolbar,
                tone: previous_tone,
                onpress: props.rows.previous,
                attrs: vec![Attribute::new("data-target", "previous", None, false)],
            }
            TextButton {
                label: "−10".to_owned(),
                kind: TextButtonKind::Toolbar,
                onpress: props.rows.seek_back,
                attrs: vec![
                    Attribute::new("data-target", "seekBack", None, false),
                    Attribute::new("aria-label", "Back 10 seconds", None, false),
                ],
            }
            TextButton {
                label: "+30".to_owned(),
                kind: TextButtonKind::Toolbar,
                onpress: props.rows.seek_forward,
                attrs: vec![
                    Attribute::new("data-target", "seekForward", None, false),
                    Attribute::new("aria-label", "Forward 30 seconds", None, false),
                ],
            }
            IconButton {
                glyph: ControlGlyph::SkipForward,
                label: "Next".to_owned(),
                tooltip: "Next".to_owned(),
                look: IconButtonLook::Toolbar,
                tone: next_tone,
                onpress: props.rows.next,
                attrs: vec![Attribute::new("data-target", "next", None, false)],
            }
        }
    };
    rsx! {
        div {
            class: "flex flex-col",
            style: "{column_style}",
            Scrubber {}
            div {
                class: "flex items-center",
                style: "{transport_style} gap: calc(8px * var(--player-scale));",
                IconButton {
                    glyph: ControlGlyph::Stop,
                    label: "Stop".to_owned(),
                    tooltip: "Stop".to_owned(),
                    look: IconButtonLook::Toolbar,
                    tone: stop_tone,
                    onpress: props.rows.stop,
                    attrs: vec![Attribute::new("data-target", "stop", None, false)],
                }
                IconButton {
                    glyph: if props.paused {
                        ControlGlyph::Play
                    } else {
                        ControlGlyph::Pause
                    },
                    label: (if props.paused { "Play" } else { "Pause" }).to_owned(),
                    // The toggle names what a press does now, so its tooltip
                    // follows the state the icon paints (design D5 of
                    // `gui-tooltips`).
                    tooltip: (if props.paused { "Play" } else { "Pause" }).to_owned(),
                    look: IconButtonLook::Play,
                    tone: IconButtonTone::OnAccent,
                    onpress: props.rows.play_pause,
                    attrs: vec![Attribute::new("data-target", "playPause", None, false)],
                }
                {transport}
                // The clocks are numbers (design D7 of `gui-ui-refresh`), so
                // they paint the small number role at the role's size times the
                // measured `--player-scale`, like every other length of the row.
                div {
                    class: "flex min-w-0 flex-1 items-center justify-end tabular-nums",
                    style: format!(
                        "{} gap: calc(12px * var(--player-scale)); font-size: calc(var(--type-small-number-size) * var(--player-scale));",
                        TypeRole::SmallNumber.css()
                    ),
                    "data-clocks": "",
                    span {
                        style: format!("color: {};", ef_var(EfToken::Fg)),
                        "{elapsed}"
                    }
                    span {
                        style: format!("color: {}; opacity: 0.85;", ef_var(EfToken::Fg)),
                        "{minus(&remaining)}"
                    }
                }
            }
        }
    }
}
