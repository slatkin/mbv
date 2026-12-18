//! The summary panel's Carousel body (design D6 of `gui-ui-refresh`): the
//! horizontal strip of media-shaped cards inside the panel's fixed `152 px`
//! body, with its wheel stepping.
//!
//! The cards are sized by the frame's art shape ([`GuiSummaryArtShape`]): the
//! track reports its border-box width, and the number of cards it shows follows
//! from the shape's target width, never fewer than [`MIN_CARDS`], so a narrow
//! Library still shows three cards and a wider one shows more
//! ([`visible_cards`]). Every card keeps the body's one height whatever its
//! width, because the height is design D6's and the width is the track's.
//!
//! Stepping is one item at a time, from the panel header's previous and next
//! controls ([`Strip`]) or from the wheel over the strip: a playable tab steps
//! the pick by one card and sends the [`GuiListAct::Press`] the core selects and
//! shows in the Hero, while a display-only tab — Shows Upcoming, whose premieres
//! take no selection — shifts the strip's window and sends nothing ([`Step`]).
//! The strip takes the panel's full content width: no gutter shoulders it. A
//! card is one row of the panel's list: its press, double-click, right-press,
//! and hover Play/Enqueue are the ones every other row paints, its acts name
//! the panel's own list identity, and its face — the art, the band, and the
//! play state's mark — is [`card`]'s (design D5).
//!
//! The strip reports the cards it paints, with a window either side, as
//! [`GuiListAct::RowsInView`] on the panel's list, so the core fetches the
//! cards' art without touching the main list's scope. A card starts no drag, as
//! a Thumbnails tile does (design D3).

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash as _, Hasher as _};
use std::sync::Arc;

use dioxus_native::prelude::dioxus_html::geometry::WheelDelta;
use dioxus_native::prelude::*;

use crate::bridge::frame::list::{GuiListRowFrame, GuiRowKey};
use crate::bridge::frame::summary::{GuiSummaryArtShape, GuiSummaryFrame};
use crate::bridge::intent::GuiListAct;
use crate::window::components::list::ListSink;
use crate::window::components::list::row::LIST_TOKENS;
use crate::window::components::list::viewport::{ListWindow, in_view_span};
use crate::window::layout::width_resize;
use crate::window::sections::SectionRef;

use self::card::{CardFacts, card};
use super::summary_sink;

mod card;

/// The cards a strip never falls below, in cards (design D3): a narrow Library
/// paints three, and the count only grows with the track's width.
const MIN_CARDS: u16 = 3;

/// The most cards a strip paints (design D3 bounds the count by the track's
/// width alone): a column wide enough for more than this is beyond any window,
/// and the bound keeps the count off the end of the fixed-width number the
/// geometry scales by.
const MAX_CARDS: u16 = 64;

/// The gap between two cards, in logical pixels (design D5): the panel's own
/// gap, not the tree's row gap, so the cards read as the strip's slots.
const CARD_GAP_PX: f32 = 16.0;

/// The accumulated pixel delta a trackpad gesture crosses before stepping the
/// strip by one card: keeps two-finger horizontal swipes smooth and controllable
/// rather than stepping on every small pixel event.
const WHEEL_STEP_PX: f64 = 48.0;

/// The track's box (design D6): the strip takes the panel's full content width,
/// so no gutter shoulders it.
const TRACK_STYLE: &str = concat!(
    "flex: 1 1 0%; min-width: 0; height: 100%; display: flex; ",
    "align-items: center; overflow: hidden;",
);

/// The cards' run (design D6): one card width each, at the [`CARD_GAP_PX`] gap
/// its `16 px` names, inside the body's `8 px` padding above and below.
const STRIP_STYLE: &str = concat!(
    "display: flex; align-items: center; gap: 16px; height: 100%; ",
    "padding: 8px 0; box-sizing: border-box;",
);

/// The card width an art shape aims for, in logical pixels (design D3): the
/// strip shows how many of those slots fit.
#[must_use]
const fn target_width(shape: GuiSummaryArtShape) -> f32 {
    match shape {
        GuiSummaryArtShape::Portrait => 112.0,
        GuiSummaryArtShape::Square => 156.0,
        GuiSummaryArtShape::Landscape => 210.0,
    }
}

/// The cards a track `track_width` wide shows of `shape` (design D3): every
/// target-width slot that fits with its gap, and never fewer than
/// [`MIN_CARDS`], so the strip stays at least three cards wide however narrow
/// the Library column is.
#[must_use]
pub(super) fn visible_cards(track_width: f32, shape: GuiSummaryArtShape) -> usize {
    let slot = target_width(shape) + CARD_GAP_PX;
    let mut cards = MIN_CARDS;
    // One more card fits while the wider strip stays inside the measured
    // width; the design's floor of three cards is where the count starts, so a
    // narrow Library still paints three.
    while cards < MAX_CARDS && strip_width(cards + 1, slot) <= track_width {
        cards += 1;
    }
    usize::from(cards)
}

/// The width one card takes in a track `track_width` wide showing `cols` cards
/// (design D3): the track's width less the gaps between them, shared evenly.
#[must_use]
pub(super) fn card_width(track_width: f32, cols: usize) -> f32 {
    let cols = cards_u16(cols);
    ((track_width - f32::from(cols - 1) * CARD_GAP_PX) / f32::from(cols)).max(0.0)
}

/// The track width `cards` cards of one slot width take, in logical pixels,
/// gaps included.
fn strip_width(cards: u16, slot: f32) -> f32 {
    f32::from(cards) * slot - CARD_GAP_PX
}

/// The card count as the fixed-width number the geometry scales by: every count
/// comes from [`visible_cards`], which stays inside it by construction.
fn cards_u16(cols: usize) -> u16 {
    u16::try_from(cols).unwrap_or(u16::MAX).max(MIN_CARDS)
}

/// The furthest first card a strip of `len` rows holding `cols` cards paints:
/// its last window (design D3).
fn max_offset(len: usize, cols: usize) -> usize {
    len.saturating_sub(cols)
}

/// One step of the strip (design D3): the first card the step paints, and the
/// index of the card it selects — `None` on a display-only tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Step {
    /// The first painted card's index after the step.
    offset: usize,
    /// The index of the card the step selects into the Hero, `None` while it
    /// selects none.
    target: Option<usize>,
}

impl Step {
    /// The step `forward` or backward from `offset` (design D3). A playable
    /// strip moves its pick one card and moves the window only as far as it
    /// must to hold that card; a display-only strip shifts its window by one
    /// card and selects nothing, because its items take no selection.
    ///
    /// `selected` is the picked row's index, computed once per paint: the rules
    /// compare indexes, so a step clones no key.
    fn of(
        len: usize,
        selected: Option<usize>,
        offset: usize,
        cols: usize,
        playable: bool,
        forward: bool,
    ) -> Self {
        let max = max_offset(len, cols);
        let offset = offset.min(max);
        if !playable {
            let offset = if forward {
                (offset + 1).min(max)
            } else {
                offset.saturating_sub(1)
            };
            return Self {
                offset,
                target: None,
            };
        }
        let last = len.saturating_sub(1);
        let next = match (selected, forward) {
            (Some(index), true) => (index + 1).min(last),
            (Some(index), false) => index.saturating_sub(1),
            // Nothing is picked: a forward step takes the strip's first visible
            // card, and a backward one the one the window starts at (design D3).
            (None, true) => {
                if offset == 0 {
                    0
                } else {
                    (offset + 1).min(last)
                }
            }
            (None, false) => offset,
        };
        Self {
            offset: window_after(offset, next, cols),
            target: Some(next),
        }
    }

    /// Whether the step moves the strip at all: a control at a still edge
    /// paints disabled and sends nothing (design D3).
    fn moves(self, offset: usize, selected: Option<usize>) -> bool {
        self.offset != offset || self.target != selected
    }
}

/// The window that paints card `index` after a step (design D3): the offset
/// moves only as far as the card it must hold needs.
///
/// The viewport's reveal helpers (`scroll_top_to_show_span` and the pick and
/// cursor reveals over them) work in scroll pixels over a row layout, so an
/// index-space window like this one has none to reuse.
fn window_after(offset: usize, index: usize, cols: usize) -> usize {
    if index < offset {
        index
    } else if index >= offset + cols {
        index + 1 - cols
    } else {
        offset
    }
}

/// The frame facts a strip's offset belongs to (design D3), as one cheap key: the
/// panel's list, its active tab, that tab's Hide played state, and its rolling
/// window. A frame that changes one of them starts the strip at its first card
/// again.
fn strip_key(frame: &GuiSummaryFrame) -> u64 {
    let mut key = DefaultHasher::new();
    frame.id.hash(&mut key);
    frame
        .tabs
        .iter()
        .find(|tab| tab.active)
        .map(|tab| tab.tab)
        .hash(&mut key);
    frame.hide_played.hash(&mut key);
    frame
        .window_switch
        .as_ref()
        .and_then(|switch| switch.options.iter().find(|option| option.active))
        .map(|option| option.key.as_str())
        .hash(&mut key);
    key.finish()
}

/// The stronger of the horizontal and vertical wheel axes, preferring
/// horizontal when equal so diagonal trackpad swipes favour the strip's axis.
fn dominant_axis(x: f64, y: f64) -> f64 {
    if x.abs() >= y.abs() { x } else { y }
}

/// The step direction one wheel or trackpad gesture produces, if any:
/// `Some(true)` steps forward, `Some(false)` steps backward, and `None` waits
/// for more pixel motion.
///
/// Reads the dominant axis (`x` when horizontal motion is at least as large as
/// vertical, `y` otherwise), so two-finger horizontal trackpad swipes and
/// vertical mouse wheels both drive the strip. Follows Blitz's wheel sign
/// convention (`viewport/scroll.rs`): a negative delta advances the strip
/// forward, and a positive delta steps back.
pub(super) fn wheel_step(accum: &mut f64, delta: WheelDelta) -> Option<bool> {
    let (axis, discrete) = match delta {
        WheelDelta::Pixels(delta) => (dominant_axis(delta.x, delta.y), false),
        WheelDelta::Lines(delta) => (dominant_axis(delta.x, delta.y), true),
        WheelDelta::Pages(delta) => (dominant_axis(delta.x, delta.y), true),
    };
    if axis == 0.0 {
        return None;
    }
    if discrete {
        *accum = 0.0;
        return Some(axis < 0.0);
    }
    if *accum != 0.0 && accum.signum() != axis.signum() {
        *accum = 0.0;
    }
    *accum += axis;
    if accum.abs() < WHEEL_STEP_PX {
        return None;
    }
    let forward = *accum < 0.0;
    // Keep residual motion inside one threshold so continuous swipes stay
    // responsive without double-stepping against one render's selection.
    *accum = (*accum - WHEEL_STEP_PX * accum.signum()).clamp(-WHEEL_STEP_PX, WHEEL_STEP_PX);
    Some(forward)
}

/// The strip's offset and the frame key it belongs to (design D3): a frame the
/// held offset was not written in paints its first card, so a tab press, a Hide
/// played toggle, or a rolling-window press resets the strip without anyone
/// writing a second fact.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct StripOffset {
    /// The key of the frame the held offset belongs to, `None` before the first
    /// step.
    frame: Option<u64>,
    /// The first painted card's index.
    offset: usize,
}

impl StripOffset {
    /// The offset the frame key names: the held one while it belongs to `key`,
    /// clamped into the strip, and the strip's first card otherwise.
    fn of(self, key: u64, max_offset: usize) -> usize {
        if self.frame == Some(key) {
            self.offset.min(max_offset)
        } else {
            0
        }
    }
}

/// The facts one step reads, held off the frame's borrow so the strip's controls
/// can carry them into their one callback (design D3).
struct Stepping {
    /// The frame's rows, in paint order.
    rows: Arc<[GuiListRowFrame]>,
    /// The cards the track holds.
    cols: usize,
    /// The index of the item the destination's pick names, while it is one of the
    /// rows.
    selected: Option<usize>,
    /// Whether the tab's items take a press at all.
    playable: bool,
    /// Where the step's `Press` goes.
    sink: ListSink<GuiRowKey>,
}

impl Stepping {
    /// One step in `forward`'s direction (design D3): it writes the offset the
    /// step paints and sends the `Press` it selects, if it selects one. A step
    /// that changes nothing writes nothing, so a wheel tick at a still edge marks
    /// no reader.
    fn step(&self, mut held: Signal<StripOffset>, frame: u64, forward: bool) {
        let current = *held.peek();
        let step = self.at(current.of(frame, self.max_offset()), forward);
        let next = StripOffset {
            frame: Some(frame),
            offset: step.offset,
        };
        if next != current {
            held.set(next);
        }
        if let Some(row) = step.target.and_then(|index| self.rows.get(index)) {
            self.sink.send(GuiListAct::Press(row.key.clone()));
        }
    }

    /// The step from `offset` in `forward`'s direction.
    fn at(&self, offset: usize, forward: bool) -> Step {
        Step::of(
            self.rows.len(),
            self.selected,
            offset,
            self.cols,
            self.playable,
            forward,
        )
    }

    /// The furthest first card the strip paints: its last window.
    fn max_offset(&self) -> usize {
        max_offset(self.rows.len(), self.cols)
    }
}

/// Scroll the strip by one card in `forward`'s direction without changing the
/// destination's selection: a wheel or trackpad gesture moves the visible
/// window of cards alone, leaving the Hero pick untouched.
fn scroll_strip(mut held: Signal<StripOffset>, frame: u64, max: usize, forward: bool) {
    let offset = held.peek().of(frame, max);
    let shifted = if forward {
        (offset + 1).min(max)
    } else {
        offset.saturating_sub(1)
    };
    if shifted != offset {
        held.set(StripOffset {
            frame: Some(frame),
            offset: shifted,
        });
    }
}

/// The strip's own state, and the one step its controls share (design D6): the
/// panel holds it, because the tab and toolbar row's previous and next
/// controls step the strip the body paints.
///
/// The width signal is the track's own measurement, so the card count the panel
/// reads and the count the strip paints are one value. The offset and the two
/// callbacks are the strip's, so the toolbar's controls and the wheel move one
/// window and one pick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Strip {
    /// The track's measured width, in CSS pixels: the strip's own `onresize`
    /// writes it.
    pub width: Signal<f32>,
    /// The first painted card's index.
    pub offset: usize,
    /// The cards the track holds.
    pub cols: usize,
    /// One card's width, in logical pixels.
    pub card_px: f32,
    /// Whether a backward step moves the strip.
    pub back: bool,
    /// Whether a forward step moves it.
    pub forward: bool,
    /// One step of the strip, forward when `true`: the toolbar's two controls
    /// move the pick, as the wheel does not.
    pub step: Callback<bool>,
    /// One card of the visible window alone, forward when `true`: what the wheel
    /// and trackpad gestures run.
    pub scroll: Callback<bool>,
}

/// The strip's state for `section`, held by the panel (design D6).
///
/// The step's facts — the rows, the card count, the pick, and whether the tab is
/// playable — are scanned once per paint, and the step compares indexes, not
/// keys. A frame that changes the list, the active tab, its Hide played state, or
/// its rolling window starts the strip at its first card again ([`strip_key`]).
pub(super) fn use_strip(section: &SectionRef<GuiSummaryFrame>) -> Strip {
    let frame = &**section;
    let rows = &frame.rows;
    // The picked row's index, and whether any card takes a press (design D3,
    // D6): a premiere takes no selection, so a display-only tab offers no press
    // and its stepping moves the strip alone.
    let selected = frame.selected.as_ref();
    let selected_index = selected.and_then(|key| rows.iter().position(|row| &row.key == key));
    let playable = rows
        .iter()
        .any(|row| row.play.is_some() || !row.hover_actions.actions.is_empty());

    // The track's own width (design D6): the border-box the `onresize` report
    // writes, deduped at half a pixel, and the cards follow that width.
    let width = use_signal(|| 0.0_f32);
    let measured = width();
    let cols = visible_cards(measured, frame.art_shape);
    let card_px = card_width(measured, cols);

    // The strip's offset (design D6): the window's own, held here because the
    // panel's scroll state is not the strip's.
    let frame_key = strip_key(frame);
    let held = use_signal(StripOffset::default);

    // The step's facts, then the one step the toolbar's two controls share
    // (design D6): both move the same strip, so they hold one callback and one
    // copy of its facts.
    let stepping = Stepping {
        rows: Arc::clone(&frame.rows),
        cols,
        selected: selected_index,
        playable,
        sink: summary_sink(frame),
    };
    let max = stepping.max_offset();
    let offset = held().of(frame_key, max);
    let previous = stepping.at(offset, false);
    let next = stepping.at(offset, true);
    let step = use_callback(move |forward: bool| stepping.step(held, frame_key, forward));
    let scroll = use_callback(move |forward: bool| scroll_strip(held, frame_key, max, forward));
    Strip {
        width,
        offset,
        cols,
        card_px,
        back: previous.moves(offset, selected_index),
        forward: next.moves(offset, selected_index),
        step,
        scroll,
    }
}

/// The props of the Carousel body: the neutral summary frame the panel paints,
/// and the strip's state the panel holds.
#[derive(Props, Debug, Clone, PartialEq)]
pub(super) struct SummaryCarouselProps {
    /// The frame whose cards the strip paints.
    pub section: SectionRef<GuiSummaryFrame>,
    /// The strip's measured width, its offset, and the scroll its wheel runs
    /// (design D6).
    pub strip: Strip,
}

/// The Carousel body (design D6): the frame's cards inside the panel's fixed
/// body, at the panel's full content width, with the wheel stepping over them.
///
/// The strip's measured width and its offset are the panel's ([`Strip`]), so the
/// header's controls step the cards this body paints; everything else — the
/// pick, the tab, the mode, and the rows — is the core's, and every card act
/// names the panel's list identity so the core resolves it beside the main
/// list's.
#[component]
pub(super) fn SummaryCarousel(props: SummaryCarouselProps) -> Element {
    let section = props.section;
    let strip = props.strip;
    let frame = &*section;
    let rows: Arc<[GuiListRowFrame]> = Arc::clone(&frame.rows);
    // The item the destination's pick names, while it is one of the cards: the
    // cards read it for their own fill.
    let selected = frame.selected.as_ref();
    let cols = strip.cols;
    let card_px = strip.card_px;
    let offset = strip.offset;

    // The panel's acts (design D6): every card act names the panel's own list,
    // so the core resolves it beside the main list's.
    let sink = summary_sink(frame);
    let sender = ListSink::sender(&sink);

    // The wheel or trackpad gesture over the strip scrolls the visible cards
    // without moving selection: horizontal two-finger swipes and vertical
    // wheels both shift the strip window, accumulating pixel deltas so
    // trackpad gestures scroll smoothly.
    let scroll = strip.scroll;
    let mut wheel_accum = use_hook(|| CopyValue::new(0.0_f64));
    let on_wheel = move |event: WheelEvent| {
        let mut accum = *wheel_accum.peek();
        let direction = wheel_step(&mut accum, event.data().delta());
        wheel_accum.set(accum);
        if let Some(forward) = direction {
            scroll.call(forward);
        }
    };

    // The cards this paint shows (design D3): the window's slice of the rows,
    // left-aligned at the one card width.
    let visible = rows.len().saturating_sub(offset).min(cols);
    let cards: Vec<Element> = rows[offset..offset + visible]
        .iter()
        .map(|row| {
            card(
                row,
                &CardFacts {
                    width: card_px,
                    selected,
                    sender: &sender,
                },
            )
        })
        .collect();

    // The art report (design D3): the cards the strip shows and one window
    // either side, so a step shows the next card's art without a second report,
    // and never the whole tab. The effect follows the window and the frame's
    // handle — a tab press keeps the window but names other rows — builds the
    // keys itself, and reports nothing on a strip that carries no art.
    let reports_art = rows.iter().any(|row| row.art.is_some());
    let span = in_view_span(
        ListWindow {
            start: offset,
            end: offset + visible,
        },
        rows.len(),
        cols,
    );
    let mut reported = use_hook(|| CopyValue::new(Vec::<GuiRowKey>::new()));
    use_effect(use_reactive(
        &(span.start, span.end, SectionRef::clone(&section)),
        move |(from, to, _)| {
            if !reports_art {
                return;
            }
            let keys: Vec<GuiRowKey> = rows[from..to].iter().map(|row| row.key.clone()).collect();
            if *reported.peek() == keys {
                return;
            }
            reported.set(keys.clone());
            sink.send(GuiListAct::RowsInView(keys));
        },
    ));

    rsx! {
        div {
            // The row fills are the Library list's own, as List mode paints
            // them, so a selected or played card reads the same as its row.
            style: "{LIST_TOKENS} height: 100%; display: flex; align-items: center;",
            "data-summary-carousel": "",
            div {
                style: TRACK_STYLE,
                "data-summary-track": "",
                "data-pointer-list": "{frame.id}",
                onresize: width_resize(strip.width),
                onwheel: on_wheel,
                div {
                    style: STRIP_STYLE,
                    for card in cards {
                        {card}
                    }
                }
            }
        }
    }
}
