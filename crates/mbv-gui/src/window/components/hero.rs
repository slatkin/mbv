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
//! The body band is a WORKSPACE list: the strip above it stacks vertically,
//! and the body's columns run horizontally beneath it.
//!
//! The level holds the frame and its sinks only (invariant 38 rule 4): the
//! [`frame`] takes the neutral data and the intent sinks, and every part it
//! paints — the actions row, the body, the facts — is its own. Nothing hands
//! it rsx.
//!
//! Every act goes back to the core as one [`GuiHeroIntent`] (design D7): an
//! action press names its
//! [`GuiHeroActionId`](crate::bridge::frame::hero::GuiHeroActionId), a press on
//! a linked title sends `GuiHeroAct::Title`, the heart names the new favourite
//! state, and a body act rides `GuiHeroAct::Body` stamped with the body list's
//! own identity.
//!
//! Nothing mounts the level yet (task 8.3 does, from the neutral section).

mod actions;
mod art;
mod cast;
mod detail;
mod fact_rows;
mod frame;
mod heart;
mod pills;
mod section;

#[cfg(test)]
mod tests;

use dioxus_native::prelude::*;

use crate::bridge::frame::hero::GuiHeroFrame;
use crate::bridge::frame::list::GuiListId;
use crate::bridge::intent::{GuiHeroAct, GuiHeroIntent, GuiListIntent};
use crate::window::channel::CoreLink;

use frame::LibraryHeroFrame;

/// The pane width the Library panel provides (the level's one context type):
/// the Heroes bake the backdrop at the next 200 px step above it.
pub use frame::HeroPaneWidth;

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

    rsx! {
        LibraryHeroFrame {
            attr: "",
            root: "data-hero",
            frame,
            list,
            send,
            body_send,
        }
    }
}
