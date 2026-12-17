//! The summary panel's Carousel body (design D3 of `library-summary-panel`):
//! the horizontal strip of media-shaped cards inside the panel's fixed `220 px`
//! body, with its `<` and `>` stepping controls and its wheel stepping.
//!
//! The cards are sized by the frame's art shape ([`GuiSummaryArtShape`]): the
//! track reports its border-box width, and the number of cards it shows follows
//! from the shape's target width, never fewer than [`MIN_CARDS`], so a narrow
//! Library still shows three cards and a wider one shows more
//! ([`visible_cards`]). Every card keeps the body's one height whatever its
//! width, because the height is design D3's and the width is the track's.
//!
//! Stepping is one item at a time, from the `<` and `>` controls or from the
//! wheel over the strip: a playable tab steps the pick by one card and sends
//! the [`GuiListAct::Press`] the core selects and shows in the Hero, while a
//! display-only tab — Shows Upcoming, whose premieres take no selection —
//! shifts the strip's window and sends nothing ([`Step`]). A card is one row of
//! the panel's list: its press, double-click, right-press, hover Play/Enqueue,
//! played mark, and resume run are the ones every other row paints, and its
//! acts name the panel's own list identity.
//!
//! The strip reports the cards it paints, with [`ART_OVERSCAN`] cards beside
//! them, as [`GuiListAct::RowsInView`] on the panel's list, so the core fetches
//! the cards' art without touching the main list's scope. A card starts no
//! drag, as a Thumbnails tile does (design D3).

use std::fmt::Write as _;
use std::sync::Arc;

use dioxus_native::prelude::dioxus_html::geometry::WheelDelta;
use dioxus_native::prelude::*;

use crate::bridge::frame::list::{
    GuiListId, GuiListRowFrame, GuiRowActionId, GuiRowKey, GuiRowMediaKind, GuiRowThumbFrame,
};
use crate::bridge::frame::summary::{GuiSummaryArtShape, GuiSummaryFrame, GuiSummaryTab};
use crate::bridge::intent::{GuiListAct, GuiListIntent};
use crate::window::channel::CoreLink;
use crate::window::components::art_image::ArtImage;
use crate::window::components::control::glyph::ControlGlyph;
use crate::window::components::control::icon_button::{IconButton, IconButtonLook};
use crate::window::components::list::library::view::LIST_TOKENS;
use crate::window::components::list::{
    ListRow, ListSink, RowFill, RowSender, RowState, role_offers_actions,
};
use crate::window::components::play_mark::{PLAY_MARK_GAP_PX, PlayMark, RowPlay, episode_progress};
use crate::window::components::row_hover_actions::RowHoverActions;
use crate::window::components::tree_row::TREE_ROW_FONT_PX;
use crate::window::icons::{EighthNotes, MonitorPlay};
use crate::window::layout::width_resize;
use crate::window::library::LIBRARY_ROW_TITLE_WEIGHT;
use crate::window::sections::SectionRef;
use crate::window::theme::canvas_var;
use crate::window::truncate::{TextStyle, Truncate};

use super::super::host;

/// The cards a strip never falls below, in cards (design D3): a narrow Library
/// paints three, and the count only grows with the track's width.
const MIN_CARDS: u16 = 3;

/// The most cards a strip paints (design D3 bounds the count by the track's
/// width alone): a column wide enough for more than this is beyond any window,
/// and the bound keeps the count off the end of the fixed-width number the
/// geometry scales by.
const MAX_CARDS: u16 = 64;

/// The gap between two cards, in logical pixels (design D3).
const CARD_GAP_PX: f32 = 10.0;

/// One card's height, in logical pixels (design D3): the art box and the title
/// band, inside the body's `220 px` with its `8 px` padding above and below.
const CARD_HEIGHT_PX: f32 = 204.0;

/// The card's art box height, in logical pixels (design D3).
const CARD_ART_HEIGHT_PX: f32 = 148.0;

/// The title band's height, in logical pixels (design D3): the rest of the card
/// under its art box, holding the title, its subtitle, and the played mark.
const CARD_BAND_HEIGHT_PX: f32 = CARD_HEIGHT_PX - CARD_ART_HEIGHT_PX;

/// The body's padding above and below the cards, in logical pixels (design D3).
const BODY_PADDING_PX: f32 = 8.0;

/// The gutter each stepping control reserves beside the track, in logical
/// pixels (design D3).
const GUTTER_PX: f32 = 28.0;

/// The cards either side of the visible slice the art report names (design D3):
/// a step shows the next card's art without a second report.
const ART_OVERSCAN: usize = 2;

/// The card art box's corner radius, in logical pixels: the row thumb's own.
const CARD_RADIUS_PX: f32 = 3.0;

/// The media kind icon's size inside a card with no image, in CSS pixels.
const CARD_ICON_PX: u16 = 16;

/// The resume run's height along the art box's bottom edge, in logical pixels:
/// the row thumb's own.
const CARD_PROGRESS_PX: f32 = 3.0;

/// The card band's text inset from the card's edges, in logical pixels, and its
/// subtitle's size in CSS pixels.
const BAND_INSET_PX: f32 = 4.0;
const CARD_SUBTITLE_FONT_PX: f32 = 12.0;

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

/// One step of the strip (design D3): the first card the step paints, and the
/// card it selects — `None` on a display-only tab.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Step {
    /// The first painted card's index after the step.
    offset: usize,
    /// The card the step selects into the Hero, `None` while it selects none.
    select: Option<GuiRowKey>,
}

impl Step {
    /// The step `forward` or backward from `offset` (design D3). A playable
    /// strip moves its pick one card and moves the window only as far as it
    /// must to hold that card; a display-only strip shifts its window by one
    /// card and selects nothing, because its items take no selection.
    fn of(
        rows: &[GuiListRowFrame],
        selected: Option<&GuiRowKey>,
        offset: usize,
        cols: usize,
        playable: bool,
        forward: bool,
    ) -> Self {
        let last = rows.len().saturating_sub(1);
        let offset = offset.min(rows.len().saturating_sub(cols));
        if !playable {
            let offset = if forward {
                (offset + 1).min(rows.len().saturating_sub(cols))
            } else {
                offset.saturating_sub(1)
            };
            return Self {
                offset,
                select: None,
            };
        }
        let current = selected.and_then(|key| rows.iter().position(|row| &row.key == key));
        let next = match (current, forward) {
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
            select: rows.get(next).map(|row| row.key.clone()),
        }
    }

    /// Whether the step moves the strip at all: a control at a still edge
    /// paints disabled and sends nothing (design D3).
    fn moves(&self, offset: usize, selected: Option<&GuiRowKey>) -> bool {
        self.offset != offset || self.select.as_ref() != selected
    }
}

/// The window that paints card `index` after a step (design D3): the offset
/// moves only as far as the card it must hold needs.
fn window_after(offset: usize, index: usize, cols: usize) -> usize {
    if index < offset {
        index
    } else if index >= offset + cols {
        index + 1 - cols
    } else {
        offset
    }
}

/// The frame facts a strip's offset belongs to (design D3): the panel's list,
/// its active tab, that tab's Hide played state, and its rolling window. A
/// frame that changes one of them starts the strip at its first card again.
#[derive(Debug, Clone, PartialEq, Eq)]
struct StripFrame {
    /// The panel's own list instance.
    list: GuiListId,
    /// The active tab's category.
    tab: Option<GuiSummaryTab>,
    /// The active tab's Hide played state, `None` on a tab that offers none.
    hide_played: Option<bool>,
    /// The rolling-window option the tab current holds.
    window: Option<String>,
}

impl StripFrame {
    /// The identity of one frame.
    fn of(frame: &GuiSummaryFrame) -> Self {
        Self {
            list: frame.id.clone(),
            tab: frame.tabs.iter().find(|tab| tab.active).map(|tab| tab.tab),
            hide_played: frame.hide_played,
            window: frame.window_switch.as_ref().and_then(|switch| {
                switch
                    .options
                    .iter()
                    .find(|option| option.active)
                    .map(|option| option.key.as_str().to_owned())
            }),
        }
    }
}

/// The strip's offset and the frame it belongs to (design D3): a frame the held
/// offset was not written in paints its first card, so a tab press, a Hide
/// played toggle, or a rolling-window press resets the strip without anyone
/// writing a second fact.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct StripOffset {
    /// The frame the held offset belongs to, `None` before the first step.
    frame: Option<StripFrame>,
    /// The first painted card's index.
    offset: usize,
}

impl StripOffset {
    /// The offset the frame paints: the held one while it belongs to `frame`,
    /// clamped into the strip, and the strip's first card otherwise.
    fn of(&self, frame: &StripFrame, max_offset: usize) -> usize {
        if self.frame.as_ref() == Some(frame) {
            self.offset.min(max_offset)
        } else {
            0
        }
    }
}

/// The facts one step reads, held off the frame's borrow so the strip's three
/// controls can carry them into their callbacks (design D3).
#[derive(Clone)]
struct Stepping {
    /// The frame's rows, in paint order.
    rows: Arc<[GuiListRowFrame]>,
    /// The cards the track holds.
    cols: usize,
    /// The item the destination's pick names, while it is one of the rows.
    selected: Option<GuiRowKey>,
    /// Whether the tab's items take a press at all.
    playable: bool,
    /// Where the step's `Press` goes.
    sink: ListSink<GuiRowKey>,
}

impl Stepping {
    /// One step in `forward`'s direction (design D3): it writes the offset the
    /// step paints and sends the `Press` it selects, if it selects one.
    fn step(&self, mut held: Signal<StripOffset>, frame: &StripFrame, forward: bool) -> Step {
        let current = held.cloned();
        let step = self.at(current.of(frame, self.max_offset()), forward);
        held.set(StripOffset {
            frame: Some(frame.clone()),
            offset: step.offset,
        });
        if let Some(key) = step.select.as_ref() {
            self.sink.send(GuiListAct::Press(key.clone()));
        }
        step
    }

    /// The step from `offset` in `forward`'s direction.
    fn at(&self, offset: usize, forward: bool) -> Step {
        Step::of(
            &self.rows,
            self.selected.as_ref(),
            offset,
            self.cols,
            self.playable,
            forward,
        )
    }

    /// The furthest first card the strip paints: its last window.
    fn max_offset(&self) -> usize {
        self.rows.len().saturating_sub(self.cols)
    }
}

/// The props of the Carousel body: the neutral summary frame the panel paints.
#[derive(Props, Debug, Clone, PartialEq)]
pub(super) struct SummaryCarouselProps {
    /// The frame whose cards the strip paints.
    pub section: SectionRef<GuiSummaryFrame>,
}

/// The Carousel body (design D3): the frame's cards inside the panel's fixed
/// body, between the two stepping controls, with the wheel stepping over them.
///
/// The body holds the strip's own offset and its measured track width, and
/// nothing else: the pick, the tab, the mode, and the rows are the core's, and
/// every card act names the panel's list identity so the core resolves it beside
/// the main list's.
#[component]
pub(super) fn SummaryCarousel(props: SummaryCarouselProps) -> Element {
    let section = props.section;
    let frame = &*section;
    let rows: Arc<[GuiListRowFrame]> = Arc::clone(&frame.rows);
    let selected = frame.selected.clone();
    // A premiere takes no selection, so a display-only tab offers no press and
    // its stepping moves the strip alone (design D4).
    let playable = rows
        .iter()
        .any(|row| row.play.is_some() || !row.hover_actions.actions.is_empty());
    let identity = StripFrame::of(frame);

    // The track's own width (design D3): the border-box the `onresize` report
    // writes, deduped at half a pixel, and the cards follow that width.
    let width = use_signal(|| 0.0_f32);
    let measured = width();
    let cols = visible_cards(measured, frame.art_shape);
    let card_px = card_width(measured, cols);

    // The strip's offset (design D3): the window's own, held here because the
    // panel's scroll state is not the strip's.
    let held = use_signal(StripOffset::default);
    let offset = held().of(&identity, rows.len().saturating_sub(cols));

    // The panel's acts (design D3): every card act names the panel's own list,
    // so the core resolves it beside the main list's.
    let link = consume_context::<CoreLink>();
    let send = {
        let link = CoreLink::clone(&link);
        Callback::new(move |intent: GuiListIntent| link.list(intent))
    };
    let key_row = Callback::new(|key: GuiRowKey| key);
    let sink = ListSink::new(frame.id.clone(), send, key_row);
    let sender = ListSink::sender(&sink);

    let stepping = Stepping {
        rows: Arc::clone(&rows),
        cols,
        selected: selected.clone(),
        playable,
        sink: sink.clone(),
    };
    let previous = stepping.at(offset, false);
    let next = stepping.at(offset, true);
    let on_prev = {
        let stepping = stepping.clone();
        let identity = identity.clone();
        Callback::new(move |()| {
            stepping.step(held, &identity, false);
        })
    };
    let on_next = {
        let stepping = stepping.clone();
        let identity = identity.clone();
        Callback::new(move |()| {
            stepping.step(held, &identity, true);
        })
    };
    // The wheel over the strip steps one card, as the controls do: down and
    // right move forward, up and left backward (design D3).
    let on_wheel = {
        let stepping = stepping.clone();
        let identity = identity.clone();
        move |event: WheelEvent| {
            let delta = match event.data().delta() {
                WheelDelta::Pixels(delta) => delta.y,
                WheelDelta::Lines(delta) => delta.y,
                WheelDelta::Pages(delta) => delta.y,
            };
            if delta != 0.0 {
                stepping.step(held, &identity, delta > 0.0);
            }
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
                    selected: selected.as_ref(),
                    sender: &sender,
                    sink: &sink,
                },
            )
        })
        .collect();

    // The art report (design D3): the visible cards with the overscan beside
    // them, so the core fetches the cards the strip paints and the next step
    // shows, and never the whole tab.
    let report = rows
        .iter()
        .any(|row| row.art.is_some())
        .then(|| sink.clone());
    let from = offset.saturating_sub(ART_OVERSCAN);
    let to = (offset + cols + ART_OVERSCAN).min(rows.len());
    let reported: Vec<GuiRowKey> = rows[from..to].iter().map(|row| row.key.clone()).collect();
    use_effect(use_reactive(&reported, move |keys| {
        if let Some(sink) = report.clone() {
            sink.send(GuiListAct::RowsInView(keys));
        }
    }));

    let list = frame.id.to_string();
    let track_style = "flex: 1 1 0%; min-width: 0; height: 100%; display: flex; \
         align-items: center; overflow: hidden;"
        .to_owned();
    let strip_style = format!(
        "display: flex; align-items: center; gap: {CARD_GAP_PX}px; height: 100%; \
         padding: {BODY_PADDING_PX}px 0; box-sizing: border-box;"
    );
    let gutter_style = format!(
        "width: {GUTTER_PX}px; flex: none; height: 100%; display: flex; align-items: center; \
         justify-content: center;"
    );
    rsx! {
        div {
            // The row fills are the Library list's own, as List mode paints
            // them, so a selected or played card reads the same as its row.
            style: "{LIST_TOKENS} height: 100%; display: flex; align-items: center;",
            "data-summary-carousel": "",
            div {
                style: "{gutter_style}",
                IconButton {
                    glyph: ControlGlyph::ChevronStepLeft,
                    label: "Previous summary item".to_owned(),
                    tooltip: "Previous item".to_owned(),
                    look: IconButtonLook::TabsChevron,
                    disabled: !previous.moves(offset, selected.as_ref()),
                    attrs: vec![Attribute::new("data-summary-prev", "", None, false)],
                    onpress: Some(on_prev),
                }
            }
            div {
                style: "{track_style}",
                "data-summary-track": "",
                "data-pointer-list": "{list}",
                onresize: width_resize(width),
                onwheel: on_wheel,
                div {
                    style: "{strip_style}",
                    for card in cards {
                        {card}
                    }
                }
            }
            div {
                style: "{gutter_style}",
                IconButton {
                    glyph: ControlGlyph::ChevronStepRight,
                    label: "Next summary item".to_owned(),
                    tooltip: "Next item".to_owned(),
                    look: IconButtonLook::TabsChevron,
                    disabled: !next.moves(offset, selected.as_ref()),
                    attrs: vec![Attribute::new("data-summary-next", "", None, false)],
                    onpress: Some(on_next),
                }
            }
        }
    }
}

/// What every card of one paint shares: the width the track gives them, the
/// pick the frame names, and where their acts go (design D3).
struct CardFacts<'a> {
    /// One card's width, in logical pixels.
    width: f32,
    /// The item the destination's pick names, while it is one of the cards.
    selected: Option<&'a GuiRowKey>,
    /// The panel's sender: the card's press, its double-click, and its menu.
    sender: &'a RowSender,
    /// The panel's sink: the card's hover actions.
    sink: &'a ListSink<GuiRowKey>,
}

/// One card of the strip (design D3): the item's art box at the cards' one
/// width, the title band under it with its played mark, and the row's own
/// press, double-click, right-press, and hover Play/Enqueue.
fn card(row: &GuiListRowFrame, facts: &CardFacts<'_>) -> Element {
    let play = row.play.as_ref();
    let row_play = play.map(RowPlay::of_row);
    let (title_tone, title_weight) =
        host::title(play, &canvas_var("text"), LIBRARY_ROW_TITLE_WEIGHT);
    let title_css = format!("color: {title_tone}; font-weight: {title_weight};");
    let state = RowState {
        fill: if facts.selected == Some(&row.key) {
            RowFill::Selected
        } else {
            RowFill::Rest
        },
        ..RowState::default()
    };
    let list_row = ListRow::from_frame(row.clone(), ());
    let handlers = host::RowHandlers::new(&list_row, state, facts.sender);
    let fill = host::row_fill(state, false);
    let press = handlers.press;
    let double = handlers.double;
    let context = handlers.context;
    let actions = hover_actions(row, facts.sink);
    let key = row.key.to_string();
    let card_style = format!(
        "width: {width}px; height: {CARD_HEIGHT_PX}px; flex: none;",
        width = facts.width
    );
    let face_style = format!(
        "height: 100%; box-sizing: border-box; border: 0; padding: 0; \
         background: var(--row-fill); text-align: left; cursor: pointer; display: flex; \
         flex-direction: column; align-items: stretch; overflow: hidden; \
         font-size: {TREE_ROW_FONT_PX}px;"
    );
    let band_style = format!(
        "height: {CARD_BAND_HEIGHT_PX}px; box-sizing: border-box; display: flex; \
         flex-direction: column; justify-content: center; gap: {PLAY_MARK_GAP_PX}px; \
         padding: 0 {BAND_INSET_PX}px; overflow: hidden;"
    );
    let line_style =
        format!("display: flex; align-items: center; gap: {PLAY_MARK_GAP_PX}px; min-width: 0;");
    let art = card_art(
        row,
        facts.width,
        play.and_then(episode_progress).map(f32::from),
        row_play.and_then(RowPlay::thumb_opacity),
    );
    let mark = play.and_then(RowPlay::mark_of_row);
    let subtitle = row.cells.subtitle.clone().map(|subtitle| {
        let css = format!("color: {};", canvas_var("muted"));
        rsx! {
            Truncate {
                text: subtitle,
                class: "min-w-0",
                css,
                style: TextStyle::sans(CARD_SUBTITLE_FONT_PX, 400.0),
                attrs: vec![Attribute::new("data-summary-card-subtitle", "", None, false)],
            }
        }
    });
    rsx! {
        div {
            key: "{key}",
            style: "{card_style}",
            "data-summary-card": "",
            "data-pointer-row": "{key}",
            div {
                class: "row-hover-host row-hover-row",
                style: "{host::row_host_style(&fill, 0.0)}",
                button {
                    "type": "button",
                    class: "row-hover-face w-full",
                    style: "{face_style}",
                    onclick: move |event: MouseEvent| press.call(event),
                    ondoubleclick: move |_| double.call(()),
                    oncontextmenu: move |event: MouseEvent| context.call(event),
                    ..host::row_markers(&list_row, state),
                    {art}
                    span {
                        style: "{band_style}",
                        span {
                            style: "{line_style}",
                            Truncate {
                                text: row.cells.title.clone(),
                                class: "min-w-0 flex-1",
                                css: title_css,
                                style: TextStyle::sans(TREE_ROW_FONT_PX, title_weight),
                                attrs: vec![
                                    Attribute::new("data-summary-card-title", "", None, false),
                                ],
                            }
                            PlayMark { play: mark }
                        }
                        {subtitle}
                    }
                }
                {actions}
            }
        }
    }
}

/// One card's hover controls (design D3): the same Play and Enqueue the row
/// paints, each sending the same [`GuiListAct::RowAction`] the row's sends.
fn hover_actions(row: &GuiListRowFrame, sink: &ListSink<GuiRowKey>) -> Option<Element> {
    let offers = |id: GuiRowActionId| {
        role_offers_actions(row.role) && row.hover_actions.actions.contains(&id)
    };
    let action = |id: GuiRowActionId| {
        let sink = sink.clone();
        let key = row.key.clone();
        Callback::new(move |()| sink.send(GuiListAct::RowAction(key.clone(), id)))
    };
    let on_play = offers(GuiRowActionId::Play).then(|| action(GuiRowActionId::Play));
    let on_queue = offers(GuiRowActionId::Enqueue).then(|| action(GuiRowActionId::Enqueue));
    let on_shuffle = offers(GuiRowActionId::Shuffle).then(|| action(GuiRowActionId::Shuffle));
    if on_play.is_none() && on_queue.is_none() && on_shuffle.is_none() {
        return None;
    }
    Some(rsx! {
        RowHoverActions {
            on_play,
            on_queue,
            on_shuffle,
            row_name: Some(row.cells.title.clone()),
        }
    })
}

/// One card's art box (design D3): the row's own art state in the card's shape
/// at `width` and the card's art height, with the resume run along its bottom
/// edge — the List rows' thumb states, at the card's pixels. A card whose art
/// is still loading paints the shared well, so the card keeps its place.
fn card_art(
    row: &GuiListRowFrame,
    width: f32,
    progress: Option<f32>,
    opacity: Option<f32>,
) -> Element {
    let mut style = format!(
        "width: {width}px; height: {CARD_ART_HEIGHT_PX}px; border-radius: {CARD_RADIUS_PX}px; \
         background: {};",
        canvas_var("well"),
    );
    if let Some(opacity) = opacity {
        let _ = write!(style, " opacity: {opacity};");
    }
    let body = match row.art.as_ref() {
        Some(GuiRowThumbFrame::Image { art, .. }) => rsx! {
            ArtImage {
                art: Some(art.clone()),
                alt: String::new(),
                class: "h-full w-full object-cover".to_owned(),
                style: String::new(),
            }
        },
        Some(GuiRowThumbFrame::Missing(media) | GuiRowThumbFrame::NoSource(media)) => {
            art_icon(*media)
        }
        Some(GuiRowThumbFrame::Loading(_)) | None => rsx! {},
    };
    rsx! {
        span {
            class: "relative flex flex-none items-center justify-center overflow-hidden",
            style: "{style}",
            "data-summary-card-art": "",
            {body}
            if let Some(progress) = progress {
                span {
                    class: "absolute",
                    style: "left: 0; bottom: 0; width: 100%; height: {CARD_PROGRESS_PX}px; background: var(--canvas-thumb-track);",
                }
                span {
                    class: "absolute",
                    style: "left: 0; bottom: 0; height: {CARD_PROGRESS_PX}px; width: {progress}%; background: var(--canvas-partial);",
                    "data-summary-card-progress": "",
                }
            }
        }
    }
}

/// The media kind's icon, for a card whose art has none: the audio notes or the
/// video screen, in the muted tone.
fn art_icon(media: GuiRowMediaKind) -> Element {
    let color = canvas_var("muted");
    match media {
        GuiRowMediaKind::Audio => rsx! {
            EighthNotes { size: CARD_ICON_PX, color }
        },
        GuiRowMediaKind::Video => rsx! {
            MonitorPlay { size: CARD_ICON_PX, color }
        },
    }
}
