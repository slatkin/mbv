//! The Library Hero's frame (`gui-library-first-layout` design D3): the one
//! stacked column every Hero paints — Music, Shows, Emby, Audiobooks,
//! Podcasts, Feeds, and Home. Top to bottom:
//!
//!   1. the artwork (`art.rs`), always — the art while the frame carries it,
//!      the box's placeholder while it carries none — at the column's inner
//!      width, the pane less this stack's padding;
//!   2. the title, a link to the item's place while the frame says so;
//!   3. the meta line (`meta.rs`): the item's short facts, the larger unit's
//!      name first, the external links and the place link pressable;
//!   4. the actions row (`actions.rs`) with the favourite heart (`heart.rs`);
//!   5. the overview (`overview.rs`), cut at six lines until a press shows it
//!      in full;
//!   6. the labelled fact rows (`fact_rows.rs`);
//!   7. the cast (`cast.rs`), the names in one carded list;
//!   8. the list band, under a titled header while the body's heading carries
//!      a title.
//!
//! No part sits beside another, and an absent part leaves no space, so the
//! same column serves the Wide Hero pane and the Narrow hero overlay (design
//! D1). The Hero paints no header band and no backdrop.
//!
//! The column has two bands (task 8.3, user direction 2026-12-07): the
//! artwork and the title are *pinned* — they never scroll — and every part
//! below them, from the meta line through the body, scrolls under the pinned
//! header. The body band carries the scroll, so the Hero paints one scroll
//! site whatever mounts it, and the pinned header never scrolls with the
//! parts under it. The body's parts sit in one non-shrinking column inside
//! the scroller (user report 2026-12-10): a part that is the scroller's own
//! flex item shrinks to fit a box with a definite height, so a long Hero
//! squeezed its parts and had no overflow left to scroll.
//!
//! The frame takes the neutral `GuiHeroFrame` and the level's intent sinks,
//! never rsx (invariant 38 rule 4): it paints the stack itself, the actions
//! row through CONTROL BASE and the body through WORKSPACE. A destination
//! supplies the frame and never restates the layout, so a fix here lands in
//! all of them.
//!
//! `attr` names the destination's own attributes: the Music Hero's are
//! `data-library-hero-*` (`attr` empty) and the Shows Hero's are
//! `data-library-shows-hero-*`, so a destination's tests keep their hooks.

use dioxus_native::prelude::*;

use crate::bridge::frame::hero::{GuiHeroBodyFrame, GuiHeroFrame, GuiSectionRowsFrame};
use crate::bridge::frame::list::{GuiListHeadingFrame, GuiListId, GuiRowKey};
use crate::bridge::intent::{GuiHeroAct, GuiListIntent};
use crate::window::components::hero::actions::actions_row;
use crate::window::components::hero::art::LibraryHeroArt;
use crate::window::components::hero::cast::LibraryHeroCast;
use crate::window::components::hero::fact_rows::LibraryHeroFactRows;
use crate::window::components::hero::heart::HeroHeart;
use crate::window::components::hero::meta::LibraryHeroMeta;
use crate::window::components::hero::overview::LibraryHeroOverview;
use crate::window::components::hero::section::LibraryHeroSection;
use crate::window::components::library_attr::library_attr;
use crate::window::components::list::WorkspaceView;
use crate::window::components::list::workspace::WorkspaceLook;
use crate::window::list_states::{ListStates, default_section};
use crate::window::theme::HEADING_STYLE;

/// The body band's section title (design D5): the body list's own heading, or
/// `None` while the body carries no titled band — then the body paints bare,
/// as an untitled list band does.
fn body_title(heading: &GuiListHeadingFrame) -> Option<String> {
    match heading {
        GuiListHeadingFrame::Title(title) if !title.is_empty() => Some(title.clone()),
        _ => None,
    }
}

/// The props of the frame (the `LibraryHeroFrame` props, in order).
#[derive(Props, Clone, PartialEq)]
pub(in crate::window::components::hero) struct LibraryHeroFrameProps {
    /// The destination's attribute prefix: empty for Music, `shows` for
    /// Shows.
    pub attr: &'static str,
    /// The root's own attribute, the hook the panel's tests take.
    pub root: &'static str,
    /// The Hero's facts: the title, the meta line, the artwork, the overview,
    /// the rows, the cast, the actions, the heart, and the body.
    pub frame: GuiHeroFrame,
    /// The list the Hero paints for: the identity the More actions menu's open
    /// fact is keyed by (design D11).
    pub list: GuiListId,
    /// The Hero's item key: the picked row's own identity, which the overview
    /// cut's expanded fact is keyed by (design D4). `None` while the section
    /// names no picked row.
    pub item: Option<GuiRowKey>,
    /// The level's intent sink: every press goes back as one `GuiHeroAct`.
    pub send: Callback<GuiHeroAct>,
    /// The body band's sink: a body act carries the body list's own identity
    /// (design D7).
    pub body_send: Callback<GuiListIntent>,
    /// The artwork box's placeholder while no art is carried.
    #[props(default)]
    pub art_placeholder: Option<String>,
}

impl std::fmt::Debug for LibraryHeroFrameProps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LibraryHeroFrameProps")
            .field("attr", &self.attr)
            .field("root", &self.root)
            .field("frame", &self.frame)
            .field("list", &self.list)
            .field("item", &self.item)
            .finish_non_exhaustive()
    }
}

/// The attribute name of one part of the destination's Hero (the former client
/// `own` helper): the destination's prefix sits before the shared `hero`
/// segment, and Music's empty prefix names the shared hooks.
#[must_use]
pub(in crate::window::components::hero) fn own(attr: &'static str, part: &str) -> &'static str {
    let prefix = if attr.is_empty() {
        "hero".to_owned()
    } else {
        format!("{attr}-hero")
    };
    // The name interns through [`library_attr`], so each distinct name is
    // built once and the per-render lookup key drops.
    library_attr(&prefix, part)
}

/// The Hero title's size, in CSS pixels (user request 2026-12-08; change
/// `gui-ui-refresh` design D1): the canvas's detail-pane title, 18 px.
const HERO_TITLE_PX: f32 = 18.0;

/// The pinned header's padding, in CSS pixels: the column starts at the pane's
/// edge, and the header's bottom padding is the room the title keeps over the
/// part scrolling under it. A narrow Hero pane holds the same padding, so the
/// text keeps its full width.
const PINNED_PADDING: &str = "18px 16px";

/// The scrolling body's padding: the pinned header's sides and bottom, and no
/// top, so the meta line stands its one gap under the title at rest and meets
/// the pinned header's own bottom padding while it scrolls.
const BODY_PADDING: &str = "0 16px 18px";

/// The gap between two parts of the column, in CSS pixels: the pinned header's
/// art and title, and every part of the scrolling body, stand one gap under
/// the one above them.
const STACK_GAP: f32 = 18.0;

/// The gap the actions row keeps between its controls, in CSS pixels (change
/// `gui-ui-refresh` design D1, task 1.4): 6 px, because 8 px did not fit the
/// pane's narrowest content width.
///
/// The measure is the four controls in Lexend Deca at 13 px, each box adding
/// its own padding, border, and 14 px glyph to its label's width — Play 73.29
/// (weight 600, the accent padding `0 14px 0 11px`, no border), Shuffle 90.68
/// and Enqueue 100.87 (weight 400, `0 12px` and a 1 px border), and the heart
/// 32.00 (a fixed box) — which is 296.84 px of control, and 320.84 px over
/// three 8 px gaps. The content width at the narrowest pane is 188 px:
/// `HERO_PANE_MIN_WIDTH_PX` (220) less the body's 32 px of padding
/// (`BODY_PADDING`).
///
/// Three 6 px gaps give 314.84 px, so the row still wraps there: the pane's
/// narrowest width holds neither gap on one line, and the gap is no lever that
/// could. The 6 px is the row's own floor, not a fit.
const ACTIONS_GAP_PX: f32 = 6.0;

/// The Hero's title (user request 2026-11-29): a plain heading, or a link
/// whose press sends [`GuiHeroAct::Title`], so the core opens the item's place
/// in its library. Only a frame whose `title_link` is set paints the link;
/// every other Hero's title stays plain text.
///
/// The title's look (user requests 2026-12-02, 2026-12-06, 2026-12-08) is the
/// app's heading weight ([`HEADING_STYLE`]) over the canvas heading tone, at the
/// canvas's detail-pane title: 18 px, 0.04 em tracking, on a 24 px line. The
/// title is no longer upper case, but a frame whose `title_caps` is set paints
/// it in capitals (user request 2026-12-10): the transform is the paint's, so
/// the title's string keeps the item's own case.
fn title_line(
    attr: &'static str,
    title: &str,
    link: bool,
    caps: bool,
    send: Callback<GuiHeroAct>,
) -> Element {
    let attrs = vec![Attribute::new(own(attr, "title"), "", None, false)];
    let caps_style = if caps {
        " text-transform: uppercase;"
    } else {
        ""
    };
    let style = format!(
        "margin: 0;{caps_style} {HEADING_STYLE} color: var(--canvas-heading); font-size: {HERO_TITLE_PX}px; letter-spacing: 0.04em; line-height: 24px;"
    );
    if link {
        rsx! {
            button {
                "type": "button",
                class: "hover:underline",
                style: "{style} background: none; border: 0; padding: 0; text-align: left; cursor: pointer; text-decoration-thickness: 1px; text-underline-offset: 4px;",
                onclick: move |_| send.call(GuiHeroAct::Title),
                ..attrs,
                "{title}"
            }
        }
    } else {
        rsx! {
            h1 {
                style: "{style}",
                ..attrs,
                "{title}"
            }
        }
    }
}

/// The Library Hero's frame: the one stacked column of the Hero's parts, in
/// the order the `gui-client` requirement names.
#[component]
pub(in crate::window::components::hero) fn LibraryHeroFrame(
    props: LibraryHeroFrameProps,
) -> Element {
    let LibraryHeroFrameProps {
        attr,
        root,
        frame,
        list,
        item,
        send,
        body_send,
        art_placeholder,
    } = props;

    let root_attrs = vec![Attribute::new(root, "", None, false)];

    // The heart (design D5): the action row's one toggle, present exactly
    // while the frame carries the favourite's facts. The toggle names the new
    // state, and the act carries it.
    let heart = frame.favourite.as_ref().map(|favourite| {
        let favourite_state = favourite.favourite;
        rsx! {
            HeroHeart {
                favourite: favourite_state,
                on_toggle: Callback::new(move |favourite: bool| {
                    send.call(GuiHeroAct::SetFavourite(favourite));
                }),
            }
        }
    });
    let actions = !frame.actions.is_empty() || !frame.menu.is_empty() || heart.is_some();

    // The body band (design D5): a body list while the frame carries one, and
    // nothing while the Hero paints no body. The band paints under its section
    // header while the body's heading carries a title, and bare while it
    // carries none. A `Workspace` body paints the table's look (change
    // `artist-page-album-sections` design D2), and a `Tracklist` body the look
    // its `section_rows` names: the `Tracklist` look for a Music track list,
    // whose rows are plain, and the `Seasons` look for a Shows series, whose
    // rows carry the episode's description (change
    // `shows-hero-season-sections` design D4, D6). The frame states which it
    // is, so the look never follows the rows' own content.
    let body_band = match &frame.body {
        GuiHeroBodyFrame::None => None,
        GuiHeroBodyFrame::Workspace(body_frame) => Some((body_frame, WorkspaceLook::Table)),
        GuiHeroBodyFrame::Tracklist {
            list, section_rows, ..
        } => Some((
            list,
            match section_rows {
                GuiSectionRowsFrame::Plain => WorkspaceLook::Tracklist,
                GuiSectionRowsFrame::Detailed => WorkspaceLook::Seasons,
            },
        )),
    }
    .map(
        |(body_frame, look)| match body_title(&body_frame.header.heading) {
            Some(title) => rsx! {
                LibraryHeroSection {
                    attr,
                    hook: "list",
                    title,
                    frame: body_frame.clone(),
                    send: body_send,
                }
            },
            None => rsx! {
                WorkspaceView { frame: body_frame.clone(), send: body_send, look }
            },
        },
    );

    let hero_art = match &frame.body {
        GuiHeroBodyFrame::Tracklist {
            list: body_list,
            section_art,
            ..
        } if !section_art.is_empty() => {
            let states = consume_context::<ListStates>();
            let open = states
                .state(&body_list.id)
                .sections
                .unwrap_or_else(|| default_section(&body_list.rows));
            open.and_then(|key| {
                section_art
                    .iter()
                    .find(|(section_key, _)| section_key == &key)
                    .map(|(_, art)| art.clone())
            })
            .or_else(|| frame.art.clone())
        }
        _ => frame.art.clone(),
    };

    let art_title = frame.title.clone();

    rsx! {
        div {
            class: "flex min-h-0 flex-1 flex-col",
            ..root_attrs,
            // The pinned header (task 8.3, user direction 2026-12-07): the
            // artwork and the title sit outside the body's scroll, so they
            // never leave the pane's top however far the body scrolls under
            // them. The artwork takes the column's inner width, the pane less
            // this band's padding: it paints for every item — the art while
            // the frame carries it, and the box's placeholder while it carries
            // none, so an item without art keeps its reserve instead of
            // dropping the part.
            div {
                class: "flex flex-none flex-col",
                style: "padding: {PINNED_PADDING}; gap: {STACK_GAP}px;",
                ..vec![Attribute::new(own(attr, "pinned"), "", None, false)],
                LibraryHeroArt {
                    shape: frame.art_shape,
                    art: hero_art,
                    title: art_title,
                    attr,
                    placeholder: art_placeholder,
                }
                if !frame.title.is_empty() {
                    { title_line(attr, &frame.title, frame.title_link, frame.title_caps, send) }
                }
            }
            // The scrolling body: the meta line down through the body band,
            // under the pinned header. It carries the column's one scroll, so
            // the parts scroll while the art and the title stay put. It adds no
            // handler, so the Hero's presses reach the sinks the parts own.
            //
            // The parts sit in one non-shrinking column inside the scroller
            // (user report 2026-12-10: a long Hero did not scroll). The scroller
            // has a definite height, and a flex item of such a box shrinks to
            // fit it, so a long Hero squeezed its own parts — the cast card
            // reached zero height — and the scroller had no overflow to scroll.
            // The inner column's height follows its content, so every part keeps
            // its own height, the content overflows the scroller, and it scrolls.
            div {
                class: "flex min-h-0 flex-1 flex-col",
                style: "padding: {BODY_PADDING}; overflow-y: auto;",
                ..vec![Attribute::new(own(attr, "scroll"), "", None, false)],
                div {
                    class: "flex flex-none flex-col",
                    style: "gap: {STACK_GAP}px;",
                    if !frame.meta.is_empty() {
                        LibraryHeroMeta { attr, entries: frame.meta.clone(), send }
                    }
                    if actions {
                        div {
                            class: "flex flex-wrap items-center",
                            style: "gap: {ACTIONS_GAP_PX}px;",
                            ..vec![Attribute::new(own(attr, "actions"), "", None, false)],
                            { actions_row(&frame.actions, &frame.menu, &list, send) }
                            if let Some(heart) = heart {
                                { heart }
                            }
                        }
                    }
                    if let Some(overview) = frame.overview.as_ref().filter(|overview| !overview.is_empty()) {
                        LibraryHeroOverview { attr, text: overview.clone(), item: item.clone() }
                    }
                    if !frame.rows.is_empty() {
                        LibraryHeroFactRows { attr, hook: "rows", rows: frame.rows.clone() }
                    }
                    if !frame.cast.is_empty() {
                        LibraryHeroCast { attr, hook: "cast", cast: frame.cast.clone() }
                    }
                    if let Some(body_band) = body_band {
                        { body_band }
                    }
                }
            }
        }
    }
}
