//! The shared play look (gui-played-row-marks design D1): the one derivation
//! and the one mark painter every row that carries a play state uses — the
//! flat row, the tree row, the Workspace table, and the queue. [`RowPlay`]
//! maps a row's carried state to `Unplayed` or `Played`, and its look methods
//! hand the painters the title tone and weight and the secondary tone, so no
//! painter restates a value. Every text tone is the foreground token.
//! [`PlayMark`] paints the mark itself: every row of a list that carries a
//! play state keeps the same width for it, so no row moves when its state
//! changes. [`PlayCluster`] paints the one trailing cluster — the mark, then
//! the trailing content — that carries a row's hover swap (design D3), so the
//! cluster's mechanics have one owner.
//!
//! A row that paints its own progress run carries no play mark (user request
//! 2026-11-26): the thumb's resume run on a flat Library row and the resume run
//! on a Workspace row already say the item is in progress. [`RowPlay::mark_of_row`]
//! and [`RowPlay::mark_of_queue`] own that rule, so no painter restates it. A
//! nested tree row paints no progress run, so it keeps its play mark. The one
//! slot that paints a circle of its own is the Workspace row's: it carries the
//! queue row's ring at the slot's size, so an in-progress video keeps the mark
//! the other lists paint (user direction 2026-12-07).
//!
//! A shared leaf part of its own, because the queue and the Workspace table
//! use the same rule the Library and Playlists rows use.

use dioxus_native::prelude::*;

use crate::bridge::frame::list::GuiHomeRowStateFrame;
use crate::bridge::frame::queue::GuiSemanticState;
use crate::window::components::progress_ring::{RingGeometry, ring_svg};
use crate::window::icons::PlayingBars;
use crate::window::theme::{EfToken, canvas_var, ef_var};

/// Whether a row paints the played state: a played episode without a resume
/// position (the shared row state the Home rows carry). The two helpers below
/// are the derivation's own reads; the old `window/library/episode.rs` named
/// them, and they move here because the row host, the flat row, and the old
/// Workspace table all read them beside this module's own (task 7.3).
#[must_use]
pub fn is_played_episode(state: &GuiHomeRowStateFrame) -> bool {
    matches!(state, GuiHomeRowStateFrame::Played)
}

/// The resume percent an active episode row paints, or `None`.
#[must_use]
pub fn episode_progress(state: &GuiHomeRowStateFrame) -> Option<u8> {
    match state {
        GuiHomeRowStateFrame::Active { progress } => *progress,
        _ => None,
    }
}

/// The mark slot's width and height in logical pixels (design D1): the size of
/// the shared mark box, so the trailing text never moves when the state changes.
pub const PLAY_MARK_SLOT_PX: f32 = 18.0;

/// The unplayed mark's green dot, in logical pixels, centred in the mark box.
pub const PLAY_DOT_PX: f32 = 12.0;

/// The playing bars mark's size in CSS pixels: matches [`PLAY_MARK_SLOT_PX`].
pub const PLAYING_BARS_PX: u16 = 12;

/// The animated playing bars mark, twelve pixels in the accent colour. Every
/// list painter paints the now-playing icon through this helper so one size
/// and colour serve them all.
pub fn playing_bars() -> Element {
    rsx! {
        PlayingBars {
            size: PLAYING_BARS_PX,
            color: canvas_var("accent"),
        }
    }
}

/// The gap between the mark and the trailing text in the trailing cluster, in
/// logical pixels (design D3).
pub const PLAY_MARK_GAP_PX: f32 = 6.0;

/// The progress circle's box in logical pixels (user direction 2026-12-07): 12
/// px, which the circle keeps inside the 18 px mark slot.
const PROGRESS_RING_PX: f32 = 12.0;

/// The progress circle's geometry in logical pixels (user direction
/// 2026-12-07): the box above, a 4.5 px radius so the circle fills it, and the
/// queue row's ring stroke, so the two circles read as one mark.
const PROGRESS_RING: RingGeometry = RingGeometry {
    size: PROGRESS_RING_PX,
    radius: 4.5,
    stroke: 2.5,
};

/// An unplayed row's title weight (design D1).
pub const UNPLAYED_TITLE_WEIGHT: f32 = 600.0;

/// A played row's title weight (design D1).
pub const PLAYED_TITLE_WEIGHT: f32 = 400.0;

/// The one played-state derivation (design D1): a row is unplayed or played,
/// and its carried state decides which. Every painter that carries a play
/// state derives through this type and never restates the rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowPlay {
    /// The row is not played through.
    Unplayed,
    /// The row is played through.
    Played,
}

impl RowPlay {
    /// The derivation a Library row's carried state maps to (design D1): the
    /// played test stays `is_played_episode`, so the rule is still one
    /// function.
    #[must_use]
    pub fn of_row(state: &GuiHomeRowStateFrame) -> Self {
        if is_played_episode(state) {
            Self::Played
        } else {
            Self::Unplayed
        }
    }

    /// The mark a Library row paints (user request 2026-11-26): none while the
    /// row paints its own resume run, which carries the fact, and the state's
    /// own mark otherwise. The row's look still derives from [`Self::of_row`],
    /// so such a row keeps the unplayed look. A nested tree row paints no
    /// resume run, so it keeps the mark [`Self::of_row`] gives it.
    #[must_use]
    pub fn mark_of_row(state: &GuiHomeRowStateFrame) -> Option<Self> {
        match episode_progress(state) {
            Some(_) => None,
            None => Some(Self::of_row(state)),
        }
    }

    /// The mark a queue row paints (user request 2026-11-26): none while the
    /// row shows its progress ring, because the ring carries the in-progress
    /// fact. The row's look still derives from [`Self::of_queue`], so an
    /// in-progress row keeps the unplayed look.
    #[must_use]
    pub fn mark_of_queue(state: &GuiSemanticState) -> Option<Self> {
        match state {
            GuiSemanticState::Active { progress: Some(_) } => None,
            _ => Self::of_queue(state),
        }
    }

    /// The derivation a queue row's carried state maps to (design D1):
    /// `None` on the now-playing row, whose green look carries no mark.
    #[must_use]
    pub fn of_queue(state: &GuiSemanticState) -> Option<Self> {
        match state {
            GuiSemanticState::Played => Some(Self::Played),
            GuiSemanticState::Ordinary | GuiSemanticState::Active { .. } => Some(Self::Unplayed),
            GuiSemanticState::NowPlaying { .. } => None,
        }
    }

    /// The title's tone (design D1): the foreground token, played or not. The
    /// weight tells the two apart.
    #[must_use]
    pub const fn title_tone(self) -> &'static str {
        ef_var(EfToken::Fg)
    }

    /// The title's weight (design D1).
    #[must_use]
    pub const fn title_weight(self) -> f32 {
        match self {
            Self::Unplayed => UNPLAYED_TITLE_WEIGHT,
            Self::Played => PLAYED_TITLE_WEIGHT,
        }
    }

    /// The subtitle's tone (design D1): the foreground token, played or not.
    #[must_use]
    pub const fn secondary_tone(self) -> &'static str {
        ef_var(EfToken::Fg)
    }

    /// The `data-play-mark` value the slot carries (design D1).
    #[must_use]
    pub const fn mark_value(self) -> &'static str {
        match self {
            Self::Unplayed => "unplayed",
            Self::Played => "played",
        }
    }

    /// The slot's accessible label while the mark is meaningful (design D1).
    #[must_use]
    pub const fn mark_label(self) -> &'static str {
        match self {
            Self::Unplayed => "Unplayed",
            Self::Played => "Played",
        }
    }
}

/// The props of the trailing cluster.
#[derive(Props, Clone, PartialEq)]
pub struct PlayClusterProps {
    /// The trail class the cluster carries (design D3): the `row-hover-trail`
    /// marker while the row's hover controls cover the trailing end, so the
    /// mark and the trailing content hide together.
    pub class: &'static str,
    /// The row's derived play state: `None` for the empty slot.
    pub play: Option<RowPlay>,
    /// The row's resume fraction while the slot paints the progress circle in
    /// place of a mark (user direction 2026-12-07): the in-progress Workspace
    /// row. `None` on every row that paints a mark.
    #[props(default)]
    pub progress: Option<u8>,
    /// The trailing content that shares the cluster with the mark.
    pub children: Element,
}

impl std::fmt::Debug for PlayClusterProps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PlayClusterProps")
            .field("class", &self.class)
            .field("play", &self.play)
            .field("progress", &self.progress)
            .finish_non_exhaustive()
    }
}

/// The trailing cluster (design D3): the one span — the play mark, then the
/// trailing content at the shared gap — that carries the row's hover swap, so
/// the mark and the content hide together while the hover controls show. The
/// flat row, the tree row, and the Workspace table all paint their trailing
/// end through this component, so the cluster's mechanics have one owner
/// (invariant 38).
#[component]
pub fn PlayCluster(props: PlayClusterProps) -> Element {
    let class = props.class;
    rsx! {
        span {
            class: "{class} flex items-center",
            style: "gap: {PLAY_MARK_GAP_PX}px;",
            PlayMark { play: props.play, progress: props.progress }
            {props.children}
        }
    }
}

/// The props of the play mark.
#[derive(Props, Debug, Clone, Copy, PartialEq)]
pub struct PlayMarkProps {
    /// The row's derived play state: `None` on the now-playing queue row and
    /// the playing Workspace row, which paint the empty slot so their
    /// trailing text stays aligned with the other rows.
    pub play: Option<RowPlay>,
    /// The row's resume fraction while the slot paints the progress circle in
    /// place of a mark (user direction 2026-12-07): the in-progress Workspace
    /// row. `None` on every row that paints a mark.
    #[props(default)]
    pub progress: Option<u8>,
}

/// The play mark (design D1): one `flex-none` slot span, `PLAY_MARK_SLOT_PX`
/// square, that centres its content and names the state in `data-play-mark`.
/// An unplayed row paints the unplayed mark; a played row the watched mark; a
/// row that carries a resume fraction the progress circle at that fraction; no
/// state the empty slot with no role and no label.
#[component]
pub fn PlayMark(props: PlayMarkProps) -> Element {
    let value = props.play.map_or("none", RowPlay::mark_value);
    let label = props.play.map(RowPlay::mark_label);
    let slot_style = format!("width: {PLAY_MARK_SLOT_PX}px; height: {PLAY_MARK_SLOT_PX}px;");
    let content: Element = match (props.progress, props.play) {
        (Some(percent), _) => progress_ring(percent),
        (None, Some(RowPlay::Unplayed)) => unplayed_mark(),
        (None, Some(RowPlay::Played)) => watched_mark(),
        (None, None) => rsx! {},
    };
    rsx! {
        span {
            class: "flex flex-none items-center justify-center",
            style: "{slot_style}",
            "data-play-mark": value,
            "role": label.map(|_| "img"),
            "aria-label": label,
            {content}
        }
    }
}

/// The watched mark (design D1, D2): the foreground ring with a check inside,
/// in the shared mark box. A card paints the same mark.
pub fn watched_mark() -> Element {
    let fg = ef_var(EfToken::Fg);
    mark_box(rsx! {
        svg {
            xmlns: "http://www.w3.org/2000/svg",
            width: "{PLAY_MARK_SLOT_PX}",
            height: "{PLAY_MARK_SLOT_PX}",
            view_box: "0 0 18 18",
            fill: "none",
            stroke: "currentColor",
            style: "color: {fg};",
            "aria-hidden": "true",
            circle {
                cx: "9",
                cy: "9",
                r: "8.25",
                stroke_width: "1.5",
            }
            path {
                d: "M5 9l3 3l5 -6",
                stroke_width: "1.6",
            }
        }
    })
}

/// The unplayed mark (design D1, D2): a centred green dot in the shared mark
/// box. A card paints the same mark.
pub fn unplayed_mark() -> Element {
    let green = ef_var(EfToken::Green);
    mark_box(rsx! {
        span {
            style: "width: {PLAY_DOT_PX}px; height: {PLAY_DOT_PX}px; border-radius: 50%; background: {green};",
        }
    })
}

/// The shared mark box (design D1, D2): an 18 px round box filled with the dim
/// background, which centres `content`.
fn mark_box(content: Element) -> Element {
    let dim = ef_var(EfToken::BgDim);
    rsx! {
        span {
            class: "flex flex-none items-center justify-center",
            style: "width: {PLAY_MARK_SLOT_PX}px; height: {PLAY_MARK_SLOT_PX}px; border-radius: 50%; background: {dim};",
            {content}
        }
    }
}

/// The progress circle (user direction 2026-12-07): the ring a queue row
/// paints, at its own 12 px box, centred in the mark slot.
fn progress_ring(percent: u8) -> Element {
    rsx! {
        span {
            class: "flex flex-none",
            style: "width: {PROGRESS_RING_PX}px; height: {PROGRESS_RING_PX}px;",
            "data-progress": "{percent}",
            {ring_svg(PROGRESS_RING, percent_fraction(percent), ef_var(EfToken::Bg2), ef_var(EfToken::Orange), "-rotate-90")}
        }
    }
}

/// The share of the circle `percent` plays.
fn percent_fraction(percent: u8) -> f32 {
    f32::from(percent) / 100.0
}

#[cfg(test)]
mod tests;
