//! The plain Emby library's list acts, resolved to the commands the
//! destination runs today (design D7 of `gui-component-architecture`, task
//! 3.3). The window sends a `GuiListAct` keyed by the list and the row's
//! stable identity, and this module maps it to the command the window's own
//! press, key, hover, and header paths send today, so no destination behaviour
//! moves into the window.
//!
//! A plain library, an aggregate, and its Favourites view carry one row frame,
//! so every row act resolves the same way on each. A letter heading and a key a
//! repaint no longer carries name no row, so every row act on them runs
//! nothing. A feed-view `homevideos` library paints its group tree instead, so
//! its acts are that tree's (change `homevideos-grouped-tree-view` design D1,
//! D7).
//!
//! The acts the window runs itself resolve to `None`: the list is flat, so it
//! carries no open control, no rename draft, and no tree control. The
//! rows-in-view report is LIST BASE's (design D3) — the base reports the
//! painted rows' neutral keys, and this module turns them into the Emby scope's
//! report, in the encoding the core's row-art fetch matches, so one act carries
//! both.
//!
//! The Hero's acts are [`resolve_hero`]'s (task 3.6): its Play and Enqueue run
//! the selected row's commands, its heart flips the item's favourite, and it
//! paints no body band.

use super::super::GuiLibraryCommand;
use super::super::list_layout::{GuiLayoutList, layout_command};
use crate::bridge::frame::hero::GuiHeroActionId;
use crate::bridge::frame::list::{GuiChoiceId, GuiChoiceKey, GuiRowActionId, GuiRowKey};
use crate::bridge::intent::{GuiHeroAct, GuiListAct, GuiListHeaderAct};
use crate::gui_core::GuiRowArtScope;
use crate::gui_core::{
    GuiCore, GuiDestinationKind, GuiEmbyProjection, GuiEmbyRow, GuiEmbyRowKind, GuiLibraryMenuRow,
    GuiLibraryView, GuiRowDestination, GuiRowVerb,
};
use mbv_ui_msg::QueueInsertAt;

use super::super::favourites::resolve::{self as favourites, GuiFavouritesListContext};
use super::super::library_presentation::{LibraryPresentation, library_presentation};
use super::super::movies_projection;
use super::neutral::{COLLECTIONS_CHOICE_ID, HERO_ENQUEUE, HERO_PLAY, VIEW_CHOICE_ID};

/// The command a plain Emby list act runs today (design D7, task 3.3).
///
/// `None` while the act runs no core command: the act names no item row (a
/// letter heading, or a key a repaint no longer holds), the row offers no such
/// control (Shuffle outside a collection row), the header carries no control
/// the act names (Sort outside the All view's sort control), or the act names a
/// dropdown entry the
/// destination does not offer.
pub(in crate::gui_core::gui_library) fn resolve(
    core: &mut GuiCore,
    lib_idx: usize,
    act: &GuiListAct,
) -> Option<GuiLibraryCommand> {
    // A feed-view library paints its own tree, so its acts are that tree's
    // (change `homevideos-grouped-tree-view` design D1, D5). The tree is the
    // destination's whole section, so no flat list of its own resolves an act.
    // A Movies library's grouped tree resolves its own acts, and its flat list
    // resolves the header's view switch alone (change `movies-grouped-tree-view`
    // design D3, D4).
    let presentation = library_presentation(&core.app, &core.gui, lib_idx);
    match presentation {
        LibraryPresentation::FeedTree => {
            return super::feed_tree::resolve::resolve(core, lib_idx, act);
        }
        LibraryPresentation::MoviesTree => {
            return movies_projection::resolve::resolve(core, lib_idx, act);
        }
        LibraryPresentation::Flat | LibraryPresentation::MoviesFlat => {}
    }
    if let GuiListAct::Choose(id, key) = act
        && presentation == LibraryPresentation::MoviesFlat
        && let Some(command) = movies_projection::resolve::view_mode_command(lib_idx, id, key)
    {
        return Some(command);
    }
    // The summary panel paints above this flat list too, and its branch-scoped
    // card keys name no flat row, so the Movies destination resolves a card's
    // item acts as its tree does (change `library-summary-panel` design D4, D7).
    if presentation == LibraryPresentation::MoviesFlat && is_summary_act(act) {
        return movies_projection::resolve::resolve(core, lib_idx, act);
    }
    // A flat row's press makes the flat list the pressed surface, so a summary
    // panel card's stored band no longer holds the highlight (change
    // `library-summary-panel` design D7).
    if presentation == LibraryPresentation::MoviesFlat
        && let GuiListAct::Press(key) = act
        && movies_projection::keys::movies_item_id(key.as_str()).is_none()
    {
        core.gui.emby_libs.entry(lib_idx).or_default().picked_band = None;
    }
    // The plain library's own summary panel paints above this flat list too
    // (change `library-summary-panel` design D4), so a card's branch-scoped key
    // names the item it paints and the destination resolves its item acts over
    // that item.
    if presentation == LibraryPresentation::Flat
        && let Some(command) = summary_card_act(core, lib_idx, act)
    {
        return Some(command);
    }
    // A flat row's press makes the flat list the pressed surface, so a summary
    // panel card's stored band no longer holds the highlight (change
    // `library-summary-panel` design D7).
    if presentation == LibraryPresentation::Flat
        && let GuiListAct::Press(_) = act
    {
        core.gui.emby_libs.entry(lib_idx).or_default().picked_band = None;
    }
    let projection = core.gui_emby_projection(lib_idx);
    if projection.view.is_favourites_view() {
        return favourites::resolve(
            &GuiFavouritesListContext {
                list: projection.favourites.as_ref()?,
                lib_idx,
                destination: GuiDestinationKind::Library { lib_idx },
            },
            act,
        );
    }
    match act {
        GuiListAct::Press(key) => press(lib_idx, &projection, key),
        GuiListAct::Activate(key) => activate(lib_idx, &projection, key),
        GuiListAct::Menu(key) => menu(&projection, key),
        GuiListAct::RowAction(key, action) => row_action(lib_idx, &projection, key, *action),
        GuiListAct::Header(act) => header(&projection, *act),
        GuiListAct::Layout(layout) => layout_command(GuiLayoutList::Library(lib_idx), *layout),
        GuiListAct::Choose(id, key) => choose(lib_idx, &projection, id, key),
        GuiListAct::RowsInView(keys) => Some(rows_in_view(&projection, keys)),
        // The list is flat, so it carries no open control, no rename draft, and
        // no reorder, and no open parent paints for the open-parent report to
        // name.
        // The multi-selection resolves in `core_thread::intents`, ahead of every
        // destination's resolver.
        GuiListAct::SetMarks(..)
        | GuiListAct::Toggle(..)
        | GuiListAct::Rename(..)
        | GuiListAct::Reorder(..)
        | GuiListAct::OpenCollection(..)
        | GuiListAct::OpenRowsInView(_)
        | GuiListAct::RowChoice(..)
        // A cross-list drop resolves in `core_thread::intents`, ahead of a destination's resolver.
        | GuiListAct::Drop(..) => None,
    }
}

/// The command a plain library summary panel card's act runs (change
/// `library-summary-panel` design D4, D7): the card's key carries the item's
/// stable Service id, so its press selects that item into the Hero and keeps the
/// card's key as the pressed band — the panel alone highlights it — while its
/// other item acts name the item the flat list's own rows name. `None` for every
/// act that names no card, which is what the flat list's own rows resolve.
fn summary_card_act(
    core: &mut GuiCore,
    lib_idx: usize,
    act: &GuiListAct,
) -> Option<GuiLibraryCommand> {
    match act {
        GuiListAct::Press(key) => {
            let item_id = super::summary_item_id(key.as_str())?.to_owned();
            core.gui.emby_libs.entry(lib_idx).or_default().picked_band =
                Some(key.as_str().to_owned());
            Some(row_act(lib_idx, GuiRowVerb::Select, item_id))
        }
        GuiListAct::Activate(key) => Some(row_act(
            lib_idx,
            GuiRowVerb::Play,
            super::summary_item_id(key.as_str())?.to_owned(),
        )),
        GuiListAct::Menu(key) => Some(GuiLibraryCommand::RowMenu {
            row: GuiLibraryMenuRow::Emby(super::summary_item_id(key.as_str())?.to_owned()),
        }),
        GuiListAct::RowAction(key, action) => {
            let item_id = super::summary_item_id(key.as_str())?;
            let item = super::emby_item(&core.app, &core.gui, lib_idx, item_id)?;
            row_action_of(lib_idx, item_id, super::rows::row_kind(&item), *action)
        }
        GuiListAct::Header(_)
        | GuiListAct::Layout(_)
        | GuiListAct::Choose(..)
        | GuiListAct::RowsInView(_)
        | GuiListAct::SetMarks(..)
        | GuiListAct::Toggle(..)
        | GuiListAct::Rename(..)
        | GuiListAct::Reorder(..)
        | GuiListAct::OpenCollection(..)
        | GuiListAct::OpenRowsInView(_)
        | GuiListAct::RowChoice(..)
        | GuiListAct::Drop(..) => None,
    }
}

/// Whether `act` is one of the summary panel's item acts (change
/// `library-summary-panel` design D1, D4): the panel keys each card by the
/// branch that paints it, so only the Movies destination names the movie the
/// card carries.
fn is_summary_act(act: &GuiListAct) -> bool {
    match act {
        GuiListAct::Press(key)
        | GuiListAct::Activate(key)
        | GuiListAct::Menu(key)
        | GuiListAct::RowAction(key, _) => {
            movies_projection::keys::movies_item_id(key.as_str()).is_some()
        }
        GuiListAct::Header(_)
        | GuiListAct::Layout(_)
        | GuiListAct::Choose(..)
        | GuiListAct::RowsInView(_)
        | GuiListAct::SetMarks(..)
        | GuiListAct::Toggle(..)
        | GuiListAct::Rename(..)
        | GuiListAct::Reorder(..)
        | GuiListAct::OpenCollection(..)
        | GuiListAct::OpenRowsInView(_)
        | GuiListAct::RowChoice(..)
        | GuiListAct::Drop(..) => false,
    }
}

/// The rows in view the list paints (design D3): the Emby scope's report, with
/// each painted item row's own id — the stable Service id, which the row-art
/// fetch matches and which is also the row key. A heading, and a row a repaint
/// no longer holds, name no item row, so they carry no fetch.
fn rows_in_view(list: &GuiEmbyProjection, keys: &[GuiRowKey]) -> GuiLibraryCommand {
    let ids = keys
        .iter()
        .filter_map(|key| item_row(list, key))
        .map(|row| row.id.clone())
        .collect();
    GuiLibraryCommand::RowsInView {
        scope: GuiRowArtScope::Emby,
        ids,
    }
}

/// A press selects the row (row 8.1): the Hero shows the picked row.
/// The row act the destination's own paths send (design D12): `id` is the
/// row's stable Service identity.
pub(in crate::gui_core::gui_library) fn row_act(
    lib_idx: usize,
    verb: GuiRowVerb,
    id: String,
) -> GuiLibraryCommand {
    GuiLibraryCommand::Row {
        dest: GuiRowDestination::Emby { lib_idx },
        verb,
        id,
    }
}

fn press(lib_idx: usize, list: &GuiEmbyProjection, key: &GuiRowKey) -> Option<GuiLibraryCommand> {
    item_row(list, key).map(|row| row_act(lib_idx, GuiRowVerb::Select, row.id.clone()))
}

/// A double-click plays the row (row 8.1): the folder-play rule expands a
/// collection row, so every row is playable.
fn activate(
    lib_idx: usize,
    list: &GuiEmbyProjection,
    key: &GuiRowKey,
) -> Option<GuiLibraryCommand> {
    item_row(list, key).map(|row| row_act(lib_idx, GuiRowVerb::Play, row.id.clone()))
}

/// The context menu's press names the row's item (design D8): the core builds
/// the row's entries, and the window keeps the position it paints the menu at.
fn menu(list: &GuiEmbyProjection, key: &GuiRowKey) -> Option<GuiLibraryCommand> {
    item_row(list, key).map(|row| GuiLibraryCommand::RowMenu {
        row: GuiLibraryMenuRow::Emby(row.id.clone()),
    })
}

/// A hover control's press (gui-row-hover-actions design D3, D4): Play and
/// Enqueue run the commands the row's keys run, and Shuffle runs the row's own
/// menu entry — which only a `Collection` row's menu carries.
fn row_action(
    lib_idx: usize,
    list: &GuiEmbyProjection,
    key: &GuiRowKey,
    action: GuiRowActionId,
) -> Option<GuiLibraryCommand> {
    let row = item_row(list, key)?;
    row_action_of(lib_idx, &row.id, row.kind, action)
}

/// The command one row's hover control runs (design D3, D4), by the item the
/// row names and the kind it paints: the flat list's own rows and the summary
/// panel's cards resolve the same controls.
fn row_action_of(
    lib_idx: usize,
    id: &str,
    kind: GuiEmbyRowKind,
    action: GuiRowActionId,
) -> Option<GuiLibraryCommand> {
    match action {
        GuiRowActionId::Play => Some(row_act(lib_idx, GuiRowVerb::Play, id.to_owned())),
        GuiRowActionId::Enqueue => Some(row_act(
            lib_idx,
            GuiRowVerb::Queue(QueueInsertAt::Tail),
            id.to_owned(),
        )),
        GuiRowActionId::Shuffle => {
            (kind == GuiEmbyRowKind::Collection).then(|| GuiLibraryCommand::Shuffle {
                row: GuiLibraryMenuRow::Emby(id.to_owned()),
            })
        }
        // A plain Emby library offers no delete control on a row.
        GuiRowActionId::Delete => None,
    }
}

/// The header's presses (design D7): Sort sets the All view's sort through the
/// target its control carries, and Refresh reloads the library in place — the
/// flat list names no album id.
fn header(list: &GuiEmbyProjection, act: GuiListHeaderAct) -> Option<GuiLibraryCommand> {
    match act {
        GuiListHeaderAct::Sort(sort) => {
            list.sort.as_ref().map(|frame| GuiLibraryCommand::ListSort {
                target: frame.target,
                sort,
            })
        }
        GuiListHeaderAct::Refresh => Some(GuiLibraryCommand::Refresh {
            album_ids: Vec::new(),
        }),
    }
}

/// A header dropdown's press (design D7; user requirement, one view dropdown):
/// the member selector toggles its library or selects All, and the view
/// dropdown selects one of the destination's own views. A choice id the list
/// carries no control for runs nothing, and so does an entry the destination
/// does not offer.
fn choose(
    lib_idx: usize,
    list: &GuiEmbyProjection,
    id: &GuiChoiceId,
    key: &GuiChoiceKey,
) -> Option<GuiLibraryCommand> {
    match id.as_str() {
        COLLECTIONS_CHOICE_ID => list
            .collections
            .as_ref()
            .map(|collections| collections.pressed(key.as_str())),
        VIEW_CHOICE_ID => view_command(lib_idx, key),
        _ => None,
    }
}

/// The view a dropdown entry names (design D7; emby-favourites design D5): one
/// of the plain Emby destination's own choices, never a Shows-only view.
fn view_command(lib_idx: usize, key: &GuiChoiceKey) -> Option<GuiLibraryCommand> {
    let view = GuiLibraryView::from_key(key.as_str())?;
    GuiLibraryView::choices(GuiDestinationKind::Library { lib_idx })
        .contains(&view)
        .then_some(GuiLibraryCommand::LibrarySetView { lib_idx, view })
}

/// The item row a key names in the carried list (design D6): the key is the
/// row's stable Service id, which the projection mints as the row key. A
/// letter heading and a row a repaint no longer carries name no row.
fn item_row<'a>(list: &'a GuiEmbyProjection, key: &GuiRowKey) -> Option<&'a GuiEmbyRow> {
    list.rows.iter().find(|row| row.id == key.as_str())
}

/// The command a plain Emby library Hero act runs today (design D7, task 3.6).
///
/// `None` while the act runs no core command: the action names no control the
/// Hero paints, the carried detail holds no Hero or no selected row (the Hero's
/// controls paint only while both do), the act is the favourite toggle and the
/// item supports no favourite, or the act is a body act, which this Hero — a
/// Hero with no body band — never sends.
pub(in crate::gui_core::gui_library) fn resolve_hero(
    core: &mut GuiCore,
    lib_idx: usize,
    act: &GuiHeroAct,
) -> Option<GuiLibraryCommand> {
    // A feed-view library's Hero describes the tree's picked row (change
    // `homevideos-grouped-tree-view` design D1, D2).
    match library_presentation(&core.app, &core.gui, lib_idx) {
        LibraryPresentation::FeedTree => {
            return super::feed_tree::resolve::resolve_hero(core, lib_idx, act);
        }
        LibraryPresentation::MoviesTree => {
            return movies_projection::resolve::resolve_hero(core, lib_idx, act);
        }
        LibraryPresentation::Flat | LibraryPresentation::MoviesFlat => {}
    }
    let projection = core.gui_emby_projection(lib_idx);
    if projection.view.is_favourites_view() {
        return favourites::resolve_hero(projection.favourites.as_ref()?, act);
    }
    match act {
        GuiHeroAct::Action(id) => hero_action(lib_idx, &selected_row(&projection)?, id),
        GuiHeroAct::SetFavourite(favourite) => set_favourite(&projection, *favourite),
        // The plain Emby library's Hero is already at the item's place, so
        // its title is no link; it paints no More actions control and no body
        // band, so neither act reaches a control.
        GuiHeroAct::Title | GuiHeroAct::MenuEntry(_) | GuiHeroAct::Body(_) => None,
    }
}

/// The Hero's action row (design D12, row 8.1): Play and Enqueue name the
/// picked row's own stable id.
pub(in crate::gui_core::gui_library) fn hero_action(
    lib_idx: usize,
    item_id: &str,
    id: &GuiHeroActionId,
) -> Option<GuiLibraryCommand> {
    let verb = match id.as_str() {
        HERO_PLAY => GuiRowVerb::Play,
        HERO_ENQUEUE => GuiRowVerb::Queue(QueueInsertAt::Tail),
        _ => return None,
    };
    Some(row_act(lib_idx, verb, item_id.to_owned()))
}

/// The selected row the Hero's controls name: the row the frame painted, only
/// while the frame also carries a Hero.
fn selected_row(list: &GuiEmbyProjection) -> Option<String> {
    list.hero.as_ref()?;
    list.selected.clone()
}

/// The favourite heart (emby-favourites design D10): the write carries the state
/// the act names, and an item that supports no favourite paints no heart, so no
/// press sends one.
fn set_favourite(list: &GuiEmbyProjection, favourite: bool) -> Option<GuiLibraryCommand> {
    let heart = list.hero.as_ref()?.heart.as_ref()?;
    Some(GuiLibraryCommand::SetFavourite {
        item_id: heart.item_id.clone(),
        favourite,
    })
}
