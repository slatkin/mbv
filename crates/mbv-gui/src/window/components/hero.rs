//! HERO BASE (`gui-component-architecture` design D1, D2, D5, D7, D10;
//! invariant 38): the window's one Hero. Every detail pane — the Music album
//! and artist page, the Shows series and episode, the plain Emby item, the
//! Audiobook, the Podcast episode, the Feed entry, the Home row, the
//! Favourite — paints through this level, so one artwork, one title, one meta
//! line, one actions row, and one list band serve them all.
//!
//! The level takes one neutral [`GuiHeroFrame`], the list it paints for, and
//! the Hero's item key, and composes the Hero's parts as one stacked column
//! (`gui-library-first-layout` design D3): the artwork ([`art`]), the title,
//! the meta line ([`meta`]), the actions row with the favourite heart
//! ([`actions`], [`heart`]), the overview with its six-line cut ([`overview`]),
//! the labelled fact rows ([`fact_rows`]), the cast ([`cast`]), and the list
//! band ([`section`]). The actions row paints through CONTROL BASE's action
//! pills — one press, one hover look — and the body band is a WORKSPACE list.
//!
//! The level holds the frame and its sinks only (invariant 38 rule 4): the
//! [`frame`] takes the neutral data and the intent sinks, and every part it
//! paints is its own. Nothing hands it rsx.
//!
//! Every act goes back to the core as one [`GuiHeroIntent`] (design D7): an
//! action press names its
//! [`GuiHeroActionId`](crate::bridge::frame::hero::GuiHeroActionId), a press on
//! a linked title or a place entry sends `GuiHeroAct::Title`, the heart names
//! the new favourite state, and a body act rides `GuiHeroAct::Body` stamped
//! with the body list's own identity.

mod actions;
mod art;
mod cast;
mod fact_rows;
mod frame;
mod heart;
mod meta;
mod overview;
mod section;

#[cfg(test)]
mod tests;

use dioxus_native::prelude::*;

use crate::bridge::frame::hero::{GuiHeroBodyFrame, GuiHeroFrame};
use crate::bridge::frame::list::{GuiListId, GuiRowKey};
use crate::bridge::intent::{GuiHeroAct, GuiHeroIntent, GuiListIntent};
use crate::window::channel::CoreLink;
use crate::window::library::state::LibraryState;
use crate::window::list_states::{ListStates, default_section, sections_decidable};

pub(crate) use art::{ART_MAX_HEIGHT_PX, PORTRAIT_MAX_WIDTH_PX};
pub(crate) use frame::HERO_TITLE_PX;
use frame::LibraryHeroFrame;
pub(crate) use section::TITLE_STYLE;

/// The props of the Hero (design D5; `gui-library-first-layout` design D3): the
/// neutral frame the core minted, the list the Hero paints for, whose identity
/// stamps every Hero act, and the Hero's item key.
#[derive(Props, Debug, Clone, PartialEq)]
pub struct HeroViewProps {
    /// The Hero's facts: the title, the meta line, the artwork, the overview,
    /// the rows, the cast, the actions, the heart, and the body.
    pub frame: GuiHeroFrame,
    /// The list the Hero paints for: the identity the core resolves the Hero's
    /// acts against (design D7).
    pub list: GuiListId,
    /// The Hero's item key: the key of the row the Hero shows, which the
    /// overview's expanded fact is keyed by (design D4 of
    /// `gui-library-first-layout`), so a new pick shows the cut overview.
    pub item: Option<GuiRowKey>,
}

/// One Hero (design D1, D5): the stacked column of the artwork, the title, the
/// meta line, the actions with the heart, the overview, the fact rows, the
/// cast, and the body band's Workspace table.
#[component]
pub fn HeroView(props: HeroViewProps) -> Element {
    let HeroViewProps { frame, list, item } = props;

    // A new pick shows the new overview cut (design D4 of
    // `gui-library-first-layout`): the settle rides the Hero, which mounts for
    // every item, not the overview part, which an item without an overview
    // never paints — so an item between two picks drops the former item's
    // expanded fact too, and the former item is cut when it is picked again.
    let library = consume_context::<LibraryState>();
    use_effect(use_reactive(&item, move |item| {
        library.settle_hero_overview_item(item.as_ref());
    }));

    // The body's album sections (change `artist-page-album-sections` design D4,
    // task 3.2): a Tracklist body's first frame opens the section the artist
    // page starts with — the playing track's album, or the body's only album —
    // and the store keeps that fact, so a later frame's default never reopens a
    // section the user closed.
    //
    // A tree season press seeds the section it opens (change
    // `shows-hero-season-sections` design D9): its seed names the section and
    // the press that minted it, so it runs ahead of the default and needs no
    // landed rows, and a later frame of the same press reopens nothing.
    //
    // The body's tracks arrive after its headings, so the seed waits for the
    // frame that decides the default ([`sections_decidable`]), which the core
    // flags once every track list has landed; the effect follows the body frame
    // rather than the item key, so the rows arriving in a later frame re-run it.
    //
    // A seed whose key names no heading row of this frame's list is stale —
    // the detail dropped or renumbered the season mid-session (PR #1129
    // review) — and the window applies none of it, so the body's default can
    // still decide once the sections land.
    let lists = consume_context::<ListStates>();
    use_effect(use_reactive(&frame.body, move |body| {
        let GuiHeroBodyFrame::Tracklist {
            list,
            sections_landed,
            section_seed,
            ..
        } = body
        else {
            return;
        };
        let seed = section_seed.filter(|seed| {
            list.rows
                .iter()
                .any(|row| row.heads_section() && row.key == seed.key)
        });
        lists.apply_section_seed(&list.id, seed);
        if sections_decidable(&list.rows, sections_landed) {
            lists.seed_sections(&list.id, default_section(&list.rows));
        }
    }));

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
                act: GuiHeroAct::Body(intent.act, intent.press),
            });
        }
    });

    rsx! {
        LibraryHeroFrame {
            attr: "",
            root: "data-hero",
            frame,
            list,
            item,
            send,
            body_send,
        }
    }
}
