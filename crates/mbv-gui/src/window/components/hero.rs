//! HERO BASE (`gui-component-architecture` design D1, D2, D5, D7, D10;
//! invariant 38): the window's one Hero. Every detail pane — the Music album
//! and artist page, the Shows series and episode, the plain Emby item, the
//! Audiobook, the Podcast episode, the Feed entry, the Home row, the
//! Favourite — paints through this level, so one header band, one detail
//! block, one actions row, and one body band serve them all.
//!
//! The level takes one neutral [`GuiHeroFrame`] and the list it paints for,
//! and composes the seven shared Hero parts: the frame's backdrop layer, the
//! header band with the fact pills, the detail block's artwork arm and text
//! column, the labelled fact rows, the section bands, and the fact pills. The
//! actions row paints through CONTROL BASE's action pills — one press, one
//! hover look — and the favourite heart is the band's one toggle ([`heart`]).
//! The body band is a WORKSPACE list ([`WorkspaceView`]): the strip above it
//! stacks vertically, and the body's columns run horizontally beneath it.
//!
//! Every act goes back to the core as one [`GuiHeroIntent`] (design D7): an
//! action press names its [`GuiHeroActionId`], the heart names the new
//! favourite state, and a body act rides `GuiHeroAct::Body` stamped with the
//! body list's own identity. The backdrop is the one fact the frame cannot
//! carry — its baked width is the window's pane width — so the level mints it
//! from the frame's art, as the per-destination Heroes did.
//!
//! Nothing mounts the level yet (task 8.3 does, from the neutral section).

mod heart;

use dioxus_native::prelude::*;

use crate::art::backdrop::{BackdropStyle, baked_width};
use crate::art::{GuiArtRef, backdrop_from_art};
use crate::bridge::frame::hero::{
    GuiHeroActionFrame, GuiHeroActionId, GuiHeroBodyFrame, GuiHeroFrame, GuiHeroMenuEntryFrame,
};
use crate::bridge::frame::library::GuiArtShapeFrame;
use crate::bridge::frame::list::{GuiListHeadingFrame, GuiListId};
use crate::bridge::intent::{GuiHeroAct, GuiHeroIntent, GuiListIntent};
use crate::window::channel::CoreLink;
use crate::window::components::control::glyph::ControlGlyph;
use crate::window::components::control::pill::{Pill, PillTone};
use crate::window::components::library_hero_frame::{
    FALLBACK_PANE_WIDTH, HeroBlock, HeroHeader, HeroPaneWidth, LibraryHeroFrame,
};
use crate::window::components::list::WorkspaceView;
use crate::window::components::popup::PopupPlacement;
use crate::window::components::popup::menu::entry::MenuEntry;
use crate::window::components::popup::menu::{Menu, MenuLook};
use crate::window::icons::Ellipsis;
use crate::window::list_states::ListStates;

use heart::HeroHeart;

/// The header band's backdrop (design D5): the shared art-to-backdrop mapping
/// over the Hero's own art, `None` while the art is absent, still loading, or
/// the bundled placeholder. The frame cannot carry it: the bake's width is the
/// pane's, which only the window knows.
fn hero_backdrop(art: Option<&GuiArtRef>, style: BackdropStyle) -> Option<GuiArtRef> {
    let pane =
        try_consume_context::<HeroPaneWidth>().map_or(FALLBACK_PANE_WIDTH, |pane| *pane.0.read());
    let width = baked_width(pane);
    art.and_then(|art| backdrop_from_art(art, width, style))
        .map(|src| GuiArtRef::Image { src })
}

/// The backdrop's style from the artwork box the frame reserves: a square item
/// — an album, an artist — takes the music mapping, and every other shape the
/// video one (the Favourites Hero's rule, made the level's).
fn backdrop_style(shape: GuiArtShapeFrame) -> BackdropStyle {
    match shape {
        GuiArtShapeFrame::Square => BackdropStyle::Music,
        GuiArtShapeFrame::Landscape | GuiArtShapeFrame::Portrait => BackdropStyle::Video,
    }
}

/// The body band's section title (design D5): the body list's own heading, or
/// `None` while the body carries no titled band — then the body paints bare,
/// as an untitled list band does.
fn body_title(heading: &GuiListHeadingFrame) -> Option<String> {
    match heading {
        GuiListHeadingFrame::Title(title) if !title.is_empty() => Some(title.clone()),
        _ => None,
    }
}

/// The action's look (design D10): the core's stable action ids name the
/// mechanic, and the level names the pill's tone and glyph for each — the
/// accent Play, and the raised Shuffle and Enqueue beside it. An id the level
/// does not look up keeps the raised pill with no glyph.
fn action_look(id: &GuiHeroActionId) -> (PillTone, Option<ControlGlyph>) {
    match id.as_str() {
        "play" => (PillTone::Accent, Some(ControlGlyph::Play)),
        "shuffle" => (PillTone::Raised, Some(ControlGlyph::Shuffle)),
        "enqueue" => (PillTone::Raised, Some(ControlGlyph::Plus)),
        _ => (PillTone::Raised, None),
    }
}

/// The actions row (design D5, D7): one CONTROL BASE pill per frame action, in
/// the frame's paint order, followed by the picked item's More actions control
/// while the frame carries menu entries.
fn actions_row(
    actions: &[GuiHeroActionFrame],
    menu: &[GuiHeroMenuEntryFrame],
    list: &GuiListId,
    send: Callback<GuiHeroAct>,
) -> Element {
    rsx! {
        for action in actions.iter() {
            { action_pill(action, send) }
        }
        { more_actions(menu, list, send) }
    }
}

/// The More actions control and its menu (design D8): the band's ellipsis
/// control, painted while the frame carries menu entries, whose press opens
/// the one MENU the entries paint. A press runs the entry the core built —
/// the index the entry carries is the core's shared-builder order, forwarded
/// verbatim — and closes the menu. The open fact is the window's list map's
/// (design D11), keyed by the list the Hero paints for.
fn more_actions(
    menu: &[GuiHeroMenuEntryFrame],
    list: &GuiListId,
    send: Callback<GuiHeroAct>,
) -> Element {
    let states = consume_context::<ListStates>();
    let open = states.hero_menu_open(list);
    let toggle_states = states.clone();
    let toggle_id = list.clone();
    let on_toggle = Callback::new(move |()| {
        let open = toggle_states.hero_menu_open(&toggle_id);
        toggle_states.set_hero_menu(&toggle_id, !open);
    });
    let select_send = send;
    let select_states = states;
    let select_id = list.clone();
    let on_select = Callback::new(move |index: usize| {
        select_states.set_hero_menu(&select_id, false);
        select_send.call(GuiHeroAct::MenuEntry(index));
    });
    rsx! {
        if !menu.is_empty() {
            button {
                "type": "button",
                class: "flex items-center justify-center",
                style: "width: 44px; height: 44px; background: none; border: 0; color: var(--canvas-muted); cursor: pointer;",
                "aria-label": "More actions",
                "aria-expanded": "{open}",
                "data-hero-more": "",
                onclick: move |_| on_toggle.call(()),
                Ellipsis { size: 16 }
            }
        }
        if open && !menu.is_empty() {
            Menu {
                look: MenuLook::RowActions,
                placement: PopupPlacement {
                    top: Some("52px".to_owned()),
                    right: Some("0".to_owned()),
                    ..PopupPlacement::default()
                },
                entries: menu_entries(menu),
                on_select: Some(on_select),
                label: None,
            }
        }
    }
}

/// The menu's entries in the MENU's entry shape: the label, the key hint, and
/// the entry's own shared-builder index, which a press reports verbatim.
fn menu_entries(menu: &[GuiHeroMenuEntryFrame]) -> Vec<MenuEntry> {
    menu.iter()
        .map(|entry| MenuEntry {
            label: entry.label.clone(),
            shortcut: entry.key_hint.clone(),
            index: Some(entry.index),
            ..MenuEntry::default()
        })
        .collect()
}

/// One action's pill (design D5, D7): the label the frame carries, in the
/// look the id's mechanic takes, whose press sends the action's own id.
fn action_pill(action: &GuiHeroActionFrame, send: Callback<GuiHeroAct>) -> Element {
    let (tone, glyph) = action_look(&action.id);
    let press = send;
    let id = action.id.clone();
    rsx! {
        Pill {
            label: action.label.clone(),
            tone,
            glyph,
            press: Some(Callback::new(move |()| {
                press.call(GuiHeroAct::Action(id.clone()));
            })),
        }
    }
}

/// The props of the Hero (design D5): the neutral frame the core minted, and
/// the list the Hero paints for, whose identity stamps every Hero act.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct HeroViewProps {
    /// The Hero's facts: the header band, the detail block, the artwork, the
    /// overview, the cast, the actions, the heart, the backdrop, and the body.
    pub frame: GuiHeroFrame,
    /// The list the Hero paints for: the identity the core resolves the Hero's
    /// acts against (design D7).
    pub list: GuiListId,
}

/// One Hero (design D1, D5): the backdrop behind the header band, the detail
/// block with the artwork and the picked item's text, the actions row, the
/// Overview and Cast sections, and the body band's Workspace table.
#[component]
pub fn HeroView(props: HeroViewProps) -> Element {
    let HeroViewProps { frame, list } = props;

    // The Hero's acts (design D7): one channel, each act stamped with the list
    // the Hero paints for.
    let link = consume_context::<CoreLink>();
    let send = Callback::new({
        let link = CoreLink::clone(&link);
        let list = list.clone();
        move |act: GuiHeroAct| {
            link.hero(GuiHeroIntent {
                list: list.clone(),
                act,
            });
        }
    });

    // The body band's acts (design D5, D7): the WORKSPACE level stamps its own
    // list identity into every list act, and the body act carries it whole, so
    // the core resolves a body row against the body list it painted.
    let body_send = Callback::new({
        let link = CoreLink::clone(&link);
        move |intent: GuiListIntent| {
            link.hero(GuiHeroIntent {
                list: intent.list,
                act: GuiHeroAct::Body(intent.act),
            });
        }
    });

    // The heart (design D5): the header band's one action, present exactly
    // while the frame carries the favourite's facts. The toggle names the new
    // state, and the act carries it.
    let heart = frame.favourite.as_ref().map(|favourite| {
        let on_toggle = send;
        rsx! {
            HeroHeart {
                favourite: favourite.favourite,
                on_toggle: Callback::new(move |favourite: bool| {
                    on_toggle.call(GuiHeroAct::SetFavourite(favourite));
                }),
            }
        }
    });

    // The body band (design D5): a WORKSPACE list while the frame carries one,
    // and nothing while the Hero paints no body. The frame paints the band
    // under its section header while the body's heading carries a title, and
    // bare while it carries none.
    let body_frame = match &frame.body {
        GuiHeroBodyFrame::None => None,
        GuiHeroBodyFrame::Workspace(body_frame) => {
            Some((body_title(&body_frame.header.heading), body_frame.clone()))
        }
    };
    let list_title = body_frame.as_ref().and_then(|(title, _)| title.clone());
    let body = body_frame.map(|(_, body_frame)| {
        rsx! {
            WorkspaceView { frame: body_frame, send: body_send }
        }
    });

    // The detail block's text (design D5): the frame's lines, each painted
    // only while it carries one.
    let detail = &frame.detail;
    let eyebrow = detail.eyebrow.clone().filter(|eyebrow| !eyebrow.is_empty());

    rsx! {
        LibraryHeroFrame {
            attr: "",
            root: "data-hero",
            header: HeroHeader {
                title: frame.header.title.clone(),
                pills: frame.header.pills.clone(),
            },
            block: HeroBlock {
                label: detail.label.clone(),
                eyebrow,
                name: detail.name.clone(),
                name_episode: detail.name_episode,
                pills: detail.pills.clone(),
                rows: detail.rows.clone(),
            },
            art_shape: frame.art_shape,
            art: frame.art.clone(),
            art_title: frame.header.title.clone(),
            actions: (!frame.actions.is_empty() || !frame.menu.is_empty())
                .then(|| rsx! {
                    { actions_row(&frame.actions, &frame.menu, &list, send) }
                }),
            overview: frame.overview.clone(),
            cast: frame.cast.clone(),
            backdrop: hero_backdrop(frame.art.as_ref(), backdrop_style(frame.art_shape)),
            list_title,
            children: body,
            header_action: heart,
        }
    }
}
