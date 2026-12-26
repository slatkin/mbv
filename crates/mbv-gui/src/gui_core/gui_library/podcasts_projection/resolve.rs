//! The Podcasts destination's list and Hero acts, resolved to the writes and the
//! commands the destination runs (change `podcasts-grouped-tree-view` design D3,
//! D4; change `library-summary-panel` design D4). The window sends a
//! `GuiListAct` or a `GuiHeroAct` keyed by the list and the row's branch-scoped
//! key, and this module maps it to the write or the command, so no destination
//! behaviour moves into the window.
//!
//! A band's open is the destination's own write: it stores the show, clears that
//! show's terminal failure mark, commits the band's detail scope, and starts the
//! load. The rolling window is the summary panel's own act
//! (`GuiSummaryAct::SetWindow`), which the shared summary module resolves, so no
//! list act writes it.
//!
//! An episode row's press, double-click, menu, and hover control name the
//! episode the row's key carries — on the summary panel's `Recent` card or under
//! its show's band, because both mint the same canonical identity. A category
//! band names no episode, so every one of those acts on it resolves to nothing.
//! The acts the window or the core's own passes run — the tree's open state, the
//! rename draft, a reorder, the multi-selection, the two in-view reports, and a
//! cross-list drop — resolve to nothing here as well.
//!
//! The rows-in-view report is LIST BASE's (design D3) — the base reports the
//! painted rows' neutral keys, and this module turns each painted episode row's
//! branch-scoped key into the canonical identity the core's row-art fetch
//! matches. The panel's own report names its own art scope, ahead of this
//! resolver. The Hero's acts are [`resolve_hero`]'s: Play and Enqueue name the
//! picked episode.

use super::super::GuiLibraryCommand;
use super::keys::{PodcastGroupKey, PodcastRowKey};
use super::neutral::{HERO_ENQUEUE, HERO_PLAY};
use crate::bridge::frame::hero::GuiHeroActionId;
use crate::bridge::frame::list::{GuiRowActionId, GuiRowKey};
use crate::bridge::intent::{GuiHeroAct, GuiListAct, GuiListHeaderAct};
use crate::gui_core::gui_library::command::{GuiGroup, group_verb};
use crate::gui_core::gui_library::podcasts::open_podcast_group;
use crate::gui_core::{
    GuiCore, GuiLibraryMenuRow, GuiPodcastsHero, GuiPodcastsProjection, GuiRowArtScope,
    GuiRowDestination, GuiRowVerb,
};
use mbv_ui_msg::QueueInsertAt;

/// The command a Podcasts list act runs (design D3, D4).
///
/// A band act resolves to the write it makes and runs no further command: the
/// open stores the show. An episode row's act names the episode its key carries;
/// a category band and a key a repaint no longer holds name no episode.
pub(in crate::gui_core::gui_library) fn resolve(
    core: &mut GuiCore,
    lib_idx: usize,
    act: &GuiListAct,
) -> Option<GuiLibraryCommand> {
    match act {
        // A band's open is the destination's own write (design D4): the show is
        // stored, its failure mark cleared, its scope committed, and its lazy
        // load started, and a closed control (`None`) closes every band. A
        // `Some` key that names no band is a stale or malformed row, so it
        // changes nothing: only `None` means close-all.
        GuiListAct::OpenCollection(key) => {
            let show_id = match key {
                Some(key) => Some(PodcastGroupKey::parse(key.as_str())?.show_id().to_owned()),
                None => None,
            };
            open_podcast_group(&mut core.app, &mut core.gui, lib_idx, show_id);
            None
        }
        GuiListAct::Press(key) => press(lib_idx, key),
        GuiListAct::Activate(key) => episode_act(lib_idx, key, GuiRowVerb::Play),
        GuiListAct::Menu(key) => menu(key),
        GuiListAct::RowAction(key, action) => match PodcastGroupKey::parse(key.as_str()) {
            Some(band) => Some(GuiLibraryCommand::Group {
                group: GuiGroup::Podcast {
                    lib_idx,
                    show_id: band.show_id().to_owned(),
                },
                verb: group_verb(*action)?,
            }),
            None => row_action(lib_idx, key, *action),
        },
        GuiListAct::Header(act) => header(*act),
        GuiListAct::RowsInView(keys) => Some(rows_in_view(keys)),
        // These acts run no core command: the flat list's two retired header
        // controls — a List layout press, whose tree paints no switch, and a
        // dropdown choice, whose tree paints no control (change
        // `podcasts-grouped-tree-view` design D4) — the rename draft, a
        // reorder, and the open control's own tree state are the window's
        // (design D11 of `gui-component-architecture`), the tree reports no
        // open parent to load (an open band's rows are the cached episodes the
        // frame paints), and the multi-selection and a cross-list drop resolve
        // in `core_thread::intents`, ahead of every destination's resolver.
        GuiListAct::Layout(_)
        | GuiListAct::Search(_)
        | GuiListAct::Choose(..)
        | GuiListAct::Toggle(..)
        | GuiListAct::Rename(..)
        | GuiListAct::Reorder(..)
        | GuiListAct::OpenRowsInView(_)
        | GuiListAct::SetMarks(..)
        | GuiListAct::Drop(..) => None,
    }
}

/// A press picks the row (design D3): the destination stores the pressed row's
/// branch-scoped key, so the Hero describes that episode and the pressed
/// surface marks that row — the tree its band's row, the panel its card. A
/// category band picks nothing.
fn press(lib_idx: usize, key: &GuiRowKey) -> Option<GuiLibraryCommand> {
    podcast_row(key).map(|_| row_act(lib_idx, GuiRowVerb::Select, key.as_str().to_owned()))
}

/// An episode row's play, add, or select (design D3, D12): the row's own key,
/// which the destination's row command reads back to the episode it names.
fn episode_act(lib_idx: usize, key: &GuiRowKey, verb: GuiRowVerb) -> Option<GuiLibraryCommand> {
    podcast_row(key).map(|_| row_act(lib_idx, verb, key.as_str().to_owned()))
}

/// The context menu's press names the row's episode (design D8, D15): the core
/// builds the row's entries, and the window keeps the position it paints the
/// menu at. A category band opens no menu.
fn menu(key: &GuiRowKey) -> Option<GuiLibraryCommand> {
    let row = podcast_row(key)?;
    Some(GuiLibraryCommand::row_menu(
        GuiLibraryMenuRow::Audiobookshelf(row.episode().encode()),
    ))
}

/// A hover control's press (gui-row-hover-actions design D3, D4): Play and
/// Enqueue run the commands the row's keys run. An episode is no collection, so
/// its hover offers no Shuffle and the act runs nothing.
fn row_action(
    lib_idx: usize,
    key: &GuiRowKey,
    action: GuiRowActionId,
) -> Option<GuiLibraryCommand> {
    let verb = match action {
        GuiRowActionId::Play => GuiRowVerb::Play,
        GuiRowActionId::Enqueue => GuiRowVerb::Queue(QueueInsertAt::Tail),
        GuiRowActionId::Shuffle | GuiRowActionId::Delete => return None,
    };
    episode_act(lib_idx, key, verb)
}

/// The row act the destination's own paths send (design D12): `id` is the row's
/// branch-scoped key.
fn row_act(lib_idx: usize, verb: GuiRowVerb, id: String) -> GuiLibraryCommand {
    GuiLibraryCommand::Row {
        dest: GuiRowDestination::Podcasts { lib_idx },
        verb,
        id,
    }
}

/// The rows in view the tree paints (design D3, D4): each painted episode row's
/// canonical identity, which the row-art fetch matches. A band paints no thumb,
/// so it carries no fetch.
fn rows_in_view(rows: &[GuiRowKey]) -> GuiLibraryCommand {
    let ids = rows
        .iter()
        .filter_map(podcast_row)
        .map(|row| row.episode().encode())
        .collect();
    GuiLibraryCommand::RowsInView {
        scope: GuiRowArtScope::Podcasts,
        ids,
    }
}

/// The typed key a row key string names (design D3), on either surface. `None`
/// while the string names no episode row — a category band, a key of a form
/// this build dropped, or a key a repaint no longer holds.
fn podcast_row(key: &GuiRowKey) -> Option<PodcastRowKey> {
    key.as_str().parse().ok()
}

/// The header's presses (design D3): Refresh refetches the summary panel's
/// `Recent` episodes and the open band's in place — the tree names no album id
/// and paints no sort control, so a sort press names nothing.
fn header(act: GuiListHeaderAct) -> Option<GuiLibraryCommand> {
    match act {
        GuiListHeaderAct::Refresh => Some(GuiLibraryCommand::Refresh {
            album_ids: Vec::new(),
        }),
        GuiListHeaderAct::Sort(_) => None,
    }
}

/// The command a Podcasts Hero act runs (design D3). `None` while the act runs
/// no core command: no episode is picked, the picked row is no episode key, the
/// action names no control the Hero paints, the act is the linked title, which
/// this Hero never sends, a More-actions entry, the favourite toggle the episode
/// Hero paints no heart for, or a body act, which a Hero with no body band never
/// sends.
pub(in crate::gui_core::gui_library) fn resolve_hero(
    core: &mut GuiCore,
    lib_idx: usize,
    act: &GuiHeroAct,
) -> Option<GuiLibraryCommand> {
    let projection = core.gui_podcasts_projection(lib_idx);
    let hero = projection.hero.as_ref();
    match act {
        GuiHeroAct::Action(id) => hero_action(lib_idx, &projection, hero, id),
        GuiHeroAct::Title
        | GuiHeroAct::MenuEntry(_)
        | GuiHeroAct::SetFavourite(_)
        | GuiHeroAct::Body(..) => None,
    }
}

/// The Hero's action row (design D12): Play and Enqueue name the picked row's
/// episode.
fn hero_action(
    lib_idx: usize,
    list: &GuiPodcastsProjection,
    hero: Option<&GuiPodcastsHero>,
    id: &GuiHeroActionId,
) -> Option<GuiLibraryCommand> {
    let item_id = selected_episode(list, hero)?;
    match id.as_str() {
        HERO_PLAY => Some(row_act(lib_idx, GuiRowVerb::Play, item_id)),
        HERO_ENQUEUE => Some(row_act(
            lib_idx,
            GuiRowVerb::Queue(QueueInsertAt::Tail),
            item_id,
        )),
        _ => None,
    }
}

/// The picked row's key the Hero's controls name (design D3): the row the pick
/// stores, only while it names an episode row and the frame also carries a
/// Hero. The pick is the one the Hero follows, so a card's pick drives the
/// Hero's controls as a band row's does.
fn selected_episode(
    list: &GuiPodcastsProjection,
    hero: Option<&GuiPodcastsHero>,
) -> Option<String> {
    hero?;
    let picked = list.picked_row.as_deref()?;
    picked.parse::<PodcastRowKey>().ok()?;
    Some(picked.to_owned())
}
