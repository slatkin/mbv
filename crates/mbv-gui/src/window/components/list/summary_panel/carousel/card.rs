//! The Carousel card's face (design D5 of `gui-ui-refresh`): the art that fills
//! the card, the opaque band pinned to its bottom edge, and the corner mark the
//! row's play state names.
//!
//! The card is the art alone: the frame's image cover-fills the `136 px` box
//! inside the card's `8 px` corners, and a card with no image paints the shared
//! well and its media icon. The played card keeps the dim its row takes, on the
//! art layer, so the band and the mark stay at full strength.
//!
//! The band is opaque `bg_dim` — the design's gradient variant is not built, at
//! the one no-transparency rule — carrying the title over the subtitle at the
//! band's padding and line gap. Each line is one [`Truncate`] cut, measured with
//! the [`TypeRole`] it paints.
//!
//! The marks are the [`RowPlay`] facts the card derives from its row, as the
//! strip's other rows read them ([`RowPlay::mark_of_row`], [`episode_progress`]),
//! so the card carries no frame field of its own: an unplayed card paints the
//! green dot in its `bg_dim` ring, a watched card the `bg_dim` circle with its
//! grey check — both band lines in `grey2`, the title at `BodyMedium` — and a
//! card in progress paints no corner mark, because its band's top edge carries
//! the fact: the `bg2` border with the yellow run at the frame's percent.
//!
//! The hover and selected mark is the accent ring and the band's accent top
//! edge (design D5). Both are the stylesheet's work on the card's `:hover` and
//! on the `data-summary-card-selected` marker the frame's pick sets, so the
//! window keeps no hover state, as every other hover in the crate does. A card
//! with progress keeps its own border instead of the accent one, and a
//! display-only card — Shows Upcoming's premieres, which carry no play state
//! and offer no act — paints neither the ring nor the edge. The hover controls
//! are [`host::hover_actions`]'s, at [`HoverActionsLook::Card`]: the accent
//! Play and the `bg_dim` Enqueue, centred in the card's art above the band.

use std::fmt::Write as _;

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{GuiListRowFrame, GuiRowKey, GuiRowThumbFrame};
use crate::window::components::art_image::ArtImage;
use crate::window::components::list::host;
use crate::window::components::list::{RowSender, RowState};
use crate::window::components::play_mark::{RowPlay, episode_progress};
use crate::window::components::row_hover_actions::HoverActionsLook;
use crate::window::icons::Check;
use crate::window::theme::{canvas_var, ef_var};
use crate::window::tokens::{EfToken, TypeRole};
use crate::window::truncate::Truncate;

/// One card's height, in logical pixels (design D5): every art shape's, inside
/// the body's `152 px` with its `8 px` padding above and below.
const CARD_HEIGHT_PX: f32 = 136.0;

/// The media kind icon's size inside a card with no image, in CSS pixels.
const CARD_ICON_PX: u16 = 16;

/// The band's top border, and the yellow run painted over it, in logical
/// pixels (design D5): the card's in-progress fact.
const CARD_PROGRESS_PX: f32 = 3.0;

/// The band's accent top edge, in logical pixels (design D5): the hover and
/// selected mark that a rest card reserves, so the pointer moves no text.
const CARD_ACCENT_PX: f32 = 2.0;

/// The unplayed dot's circle and its ring, in logical pixels (design D5): the
/// `10 px` green dot sits inside a `2 px` `bg_dim` border on a `14 px` circle.
const DOT_RING_PX: f32 = 14.0;

/// The unplayed dot's ring width, in logical pixels (design D5): a border, never
/// a `box-shadow`, which the renderer does not paint.
const DOT_BORDER_PX: f32 = 2.0;

/// The unplayed dot's inset from the card's top and right edges, in logical
/// pixels (design D5).
const DOT_INSET_PX: f32 = 10.0;

/// The watched circle's size, in logical pixels (design D5).
const WATCHED_CIRCLE_PX: f32 = 20.0;

/// The watched check's glyph size, in CSS pixels (design D5).
const WATCHED_CHECK_PX: u16 = 12;

/// The watched circle's inset from the card's top and right edges, in logical
/// pixels (design D5).
const WATCHED_INSET_PX: f32 = 8.0;

/// The card's face (design D5): the pressable box the art fills, clipped by the
/// card's own corners. The band and the corner mark are its later children, so
/// they paint over the art and never take its place.
const FACE_STYLE: &str = concat!(
    "position: relative; width: 100%; height: 100%; box-sizing: border-box; ",
    "border: 0; padding: 0; background: none; text-align: left; cursor: pointer; ",
    "display: block; overflow: hidden;",
);

/// The art layer's box (design D5): the card's whole face, so the frame's image
/// cover-fills it, inside the card's own clip.
const ART_STYLE: &str = concat!(
    "position: absolute; left: 0; top: 0; width: 100%; height: 100%; ",
    "overflow: hidden;",
);

/// What every card of one paint shares: the width the track gives them, the
/// pick the frame names, and where their acts go (design D5).
pub(super) struct CardFacts<'a> {
    /// One card's width, in logical pixels.
    pub(super) width: f32,
    /// The item the destination's pick names, while it is one of the cards.
    pub(super) selected: Option<&'a GuiRowKey>,
    /// The panel's sender: the card's press, its double-click, its menu, and its
    /// hover controls.
    pub(super) sender: &'a RowSender,
}

/// The card's selection marker (design D5): the card the destination's pick
/// names shows its accent ring and its band's accent edge at rest, so the
/// stylesheet needs the fact on the card's own box.
fn selection_marker(selected: bool) -> Vec<Attribute> {
    if selected {
        vec![Attribute::new(
            "data-summary-card-selected",
            "",
            None,
            false,
        )]
    } else {
        Vec::new()
    }
}

/// One card of the strip (design D5): the item's art at the cards' one width,
/// the band pinned to the card's bottom edge, the play state's corner mark, the
/// hover and selected ring, and the row's own press, double-click, right-press,
/// and hover Play/Enqueue.
pub(super) fn card(row: &GuiListRowFrame, facts: &CardFacts<'_>) -> Element {
    let play = row.play.as_ref();
    let row_play = play.map(RowPlay::of_row);
    let watched = row_play == Some(RowPlay::Played);
    let progress = play.and_then(episode_progress);
    // A display-only card (design D5) — Shows Upcoming's premieres — carries no
    // play state and offers no act, so it paints no ring and no hover mark.
    let display_only = play.is_none();
    let selected = facts.selected == Some(&row.key);
    let state = RowState::default();
    // The card's acts and markers from the frame's own row (design D3): a card
    // paints no `ListRow`, so its paint clones no row.
    let handlers = host::RowHandlers::of_row(
        row.key.clone(),
        row.role,
        row.expandable,
        state,
        facts.sender,
    );
    let fill = host::row_fill(state, false);
    let press = handlers.press;
    let double = handlers.double;
    let context = handlers.context;
    let actions = host::hover_actions(
        &row.hover_actions,
        row.role,
        &row.key,
        state.open.unwrap_or(false),
        &row.cells.title,
        facts.sender,
        HoverActionsLook::Card,
    );
    let key = row.key.to_string();
    // The card's box (design D5): the strip's one width, the body's one height,
    // and the `8 px` corners the art, the band, and the mark are clipped to.
    let card_style = format!(
        "width: {width}px; height: {CARD_HEIGHT_PX}px; flex: none; overflow: hidden; \
         border-radius: 8px;",
        width = facts.width
    );
    // The band's lines, which place the hover controls above it (design D5).
    let lines = if row.cells.subtitle.is_some() {
        "two"
    } else {
        "one"
    };
    let art = art_layer(row, row_play.and_then(RowPlay::thumb_opacity));
    let mark = match play.and_then(RowPlay::mark_of_row) {
        Some(RowPlay::Unplayed) => unplayed_dot(),
        Some(RowPlay::Played) => watched_mark(),
        None => rsx! {},
    };
    let band = band(row, watched, progress, display_only);
    rsx! {
        div {
            key: "{key}",
            style: "{card_style}",
            "data-summary-card": "",
            "data-pointer-row": "{key}",
            "data-summary-card-lines": "{lines}",
            ..selection_marker(selected),
            div {
                class: "row-hover-host row-hover-row",
                style: "{host::row_host_style(&fill, 0.0)}",
                button {
                    "type": "button",
                    class: "row-hover-face w-full",
                    style: FACE_STYLE,
                    onclick: move |event: MouseEvent| press.call(event),
                    ondoubleclick: move |_| double.call(()),
                    oncontextmenu: move |event: MouseEvent| context.call(event),
                    ..host::role_markers(row.role, state),
                    {art}
                    {band}
                    {mark}
                    if !display_only {
                        span { "data-summary-card-ring": "" }
                    }
                }
                {actions}
            }
        }
    }
}

/// One card's band (design D5): the opaque `bg_dim` box pinned to the card's
/// bottom edge, at its `8 px` top, `12 px` sides, and `9 px` bottom padding and a
/// `2 px` gap between the two lines, each one cut line measured with the role it
/// paints.
///
/// The ink is the play state's, and only the play state's: a watched card's two
/// lines read the secondary grey and its title drops to `BodyMedium`. The
/// frame's pick no longer fills the card, so it lifts no line either.
///
/// The top edge carries the card's one border. A card in progress paints its
/// `bg2` border with the yellow run over it, and the stylesheet turns it to the
/// accent under the pointer or the pick. Every other card reserves the same
/// `2 px` as a clear border instead, which `background-clip: padding-box`
/// frees of the fill, so neither the pointer nor the pick moves the band's
/// text; a display-only card names no accent there, so it takes no hover mark.
fn band(row: &GuiListRowFrame, watched: bool, progress: Option<u8>, display_only: bool) -> Element {
    let (title_role, tone) = if watched {
        (TypeRole::BodyMedium, ef_var(EfToken::Grey2))
    } else {
        (TypeRole::BodyStrong, ef_var(EfToken::Fg))
    };
    let title_css = format!("{} color: {tone};", title_role.css());
    let subtitle_css = format!("{} color: {tone};", TypeRole::SmallProse.css());
    let (edge, edge_colour, edge_kind) = match (progress, display_only) {
        (Some(_), _) => (CARD_PROGRESS_PX, ef_var(EfToken::Bg2), "progress"),
        (None, true) => (CARD_ACCENT_PX, "transparent", "none"),
        (None, false) => (CARD_ACCENT_PX, "transparent", "accent"),
    };
    let style = format!(
        "position: absolute; left: 0; right: 0; bottom: 0; display: flex; \
         flex-direction: column; gap: 2px; padding: 8px 12px 9px; \
         background: {}; background-clip: padding-box; \
         border-top: {edge}px solid {edge_colour};",
        ef_var(EfToken::BgDim)
    );
    let yellow = ef_var(EfToken::Yellow);
    let subtitle = row.cells.subtitle.clone();
    rsx! {
        span {
            style: "{style}",
            "data-summary-card-band": "{edge_kind}",
            Truncate {
                text: row.cells.title.clone(),
                class: "min-w-0",
                css: title_css,
                style: title_role.text_style(),
                attrs: vec![Attribute::new("data-summary-card-title", "", None, false)],
            }
            if let Some(subtitle) = subtitle {
                Truncate {
                    text: subtitle,
                    class: "min-w-0",
                    css: subtitle_css,
                    style: TypeRole::SmallProse.text_style(),
                    attrs: vec![Attribute::new("data-summary-card-subtitle", "", None, false)],
                }
            }
            if let Some(progress) = progress {
                span {
                    class: "absolute",
                    style: "left: 0; top: -{CARD_PROGRESS_PX}px; height: {CARD_PROGRESS_PX}px; width: {progress}%; background: {yellow};",
                    "data-summary-card-progress": "",
                }
            }
        }
    }
}

/// One card's art layer (design D5): the frame's image cover-filling the card,
/// the shared `bg1` well and the media icon while it carries none, and the
/// played card's dim, which leaves the band and the corner mark alone.
fn art_layer(row: &GuiListRowFrame, opacity: Option<f32>) -> Element {
    let mut style = format!("{ART_STYLE} background: {};", canvas_var("well"));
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
            host::thumb_icon(*media, CARD_ICON_PX)
        }
        Some(GuiRowThumbFrame::Loading(_)) | None => rsx! {},
    };
    rsx! {
        span {
            class: "flex items-center justify-center",
            style: "{style}",
            "data-summary-card-art": "",
            {body}
        }
    }
}

/// The unplayed mark (design D5): the `10 px` green dot inside its `2 px`
/// `bg_dim` ring, `10 px` from the card's top and right edges.
fn unplayed_dot() -> Element {
    let style = format!(
        "position: absolute; top: {DOT_INSET_PX}px; right: {DOT_INSET_PX}px; \
         width: {DOT_RING_PX}px; height: {DOT_RING_PX}px; box-sizing: border-box; \
         border: {DOT_BORDER_PX}px solid {}; border-radius: 50%; background: {};",
        ef_var(EfToken::BgDim),
        ef_var(EfToken::Green)
    );
    rsx! {
        span {
            style: "{style}",
        }
    }
}

/// The watched mark (design D5): the `20 px` `bg_dim` circle with its `12 px`
/// grey check, `8 px` from the card's top and right edges, in the dot's place.
fn watched_mark() -> Element {
    let style = format!(
        "position: absolute; top: {WATCHED_INSET_PX}px; right: {WATCHED_INSET_PX}px; \
         width: {WATCHED_CIRCLE_PX}px; height: {WATCHED_CIRCLE_PX}px; border-radius: 50%; \
         background: {}; display: flex; align-items: center; justify-content: center;",
        ef_var(EfToken::BgDim)
    );
    rsx! {
        span {
            style: "{style}",
            Check {
                size: WATCHED_CHECK_PX,
                color: ef_var(EfToken::Grey2).to_owned(),
                aria_hidden: true,
            }
        }
    }
}
