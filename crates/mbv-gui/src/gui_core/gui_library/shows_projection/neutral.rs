//! The Shows destination's neutral frames (design D6 and D5 of
//! `gui-component-architecture`): the All series tree and the flat New and
//! Upcoming lists as one [`GuiListFrame`], and the selected series' or
//! episode's Hero as one [`GuiHeroFrame`]. The window paints these frames and
//! sends a `GuiListAct` or a `GuiHeroAct` back (design D7); the core resolves
//! each act to the command the destination runs today.
//!
//! The tree frame holds every row the projection carries. The window's open
//! nodes and its filter text pick the rows it paints (design D11), so the
//! frame carries no open state and no filtered subset. A season whose episode
//! load has not landed carries no child row and counts as expandable, so its
//! open asks the core for the load.
//!
//! The favourites views paint the favourites list, which task 2.6 projects, so
//! this projection mints no list frame for them and no Hero of its own.
//!
//! ## The old per-destination frame's facts, and the neutral field each one
//! ## goes to
//!
//! [`GuiShowsList`] → [`GuiListFrame`]:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `lib_idx` | the list's `GuiListId`, `shows:{lib_idx}:{view}`; the index itself is the core's |
//! | `view` | the id's view segment, the list's `shape` (All is `Tree`, New and Upcoming are `Flat`), the header's one view `GuiChoiceFrame` (id `view`, the view's own label, the radio its entries paint, and every choice the destination offers with its checked flag), and the header's Expand all and Collapse all controls (All only) |
//! | `loading` | the list's one notice, `Loading` |
//! | `upcoming_failed` | the notice, `Failed`, with `Upcoming fetch failed`; the core clears the fact today, so the line never paints |
//! | `sort` | the header's `sort`, present on the New view alone |
//! | the List layout | the header's `layout`, present on the New view alone |
//! | the destination's Fact columns (gui-library-first-layout design D8) | the header's `columns`: `Date` on the New view, and none on the All tree and the Upcoming list |
//! | `series` | `Root` rows at depth zero, each under the `Heading` row of its rail letter, with `Branch` season rows at depth one and `Leaf` episode rows at depth two |
//! | `rows` | flat `Leaf` rows at depth zero |
//! | `favourites` | no neutral field here: the favourites views paint the favourites list, which task 2.6 projects |
//! | the A to Z rail | the list's `letters`, present exactly while a painted row carries a letter: every series row on All, and the New rows while the sort is a name sort |
//!
//! [`GuiShowsSeries`] → one `Root` row:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `id` | the row's key, `shows-series:{id}` |
//! | `title` | the row's title cell |
//! | `sort_letter` | the `Heading` row above the first series of the letter, and the rail's entry |
//! | `expandable` | the row's `expandable` and its hover toggle: a series with no cached detail counts as expandable |
//! | `seasons` | `Branch` rows at depth one |
//! | `art` | the row's `art` thumb, with the image's fit and its loading state |
//! | `media` | the thumb frame's media kind, which the thumb paints in place of a missing image |
//!
//! [`GuiShowsSeasonNode`] → one `Branch` row:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `id` | the row's key, `shows-season:{series_id}:{id}` |
//! | `name` | the row's title cell |
//! | `episodes` | `Leaf` rows at depth two, keyed `shows-episode:{episode_id}`; `None` paints no child row and leaves the row's facts empty, a landed season's count paints them as `3 episodes`, and a landed season with no episode is not expandable |
//!
//! [`GuiShowsEpisodeRow`] → one `Leaf` row of the tree or of the Hero's
//! body:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `episode_id` | the row's key: `shows-episode:{id}` on the tree, and the bare id in the Hero's body, which is the value the Workspace's commands name |
//! | `number` | the row's number cell |
//! | `name` | the row's title cell |
//! | `duration` | the row's trailing segment, typed as a time; `None` while the runtime is unknown |
//! | `state` | the row's `play` state |
//! | the hover controls | `Play` and `Enqueue` on every episode row: an episode is no collection, so it offers no shuffle and no toggle |
//!
//! [`GuiShowsRow`] → one flat `Leaf` row:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `id` | the row's key |
//! | `title` | the row's title cell |
//! | `subtitle` | the row's subtitle cell |
//! | `date` | the `Date` column's cell on the New view, typed as a date, and the row's trailing segment on the Upcoming list, which names no column |
//! | `description` | the row's `description`, which the Large layout paints under the title |
//! | `sort_letter` | the rail's entry for the letter, on the New view's name sort |
//! | `display_only` | no hover action: an Upcoming premiere takes no play and no enqueue |
//! | `art` | the row's `art` thumb |
//! | `media` | the thumb frame's media kind |
//!
//! [`GuiShowsDetail`] → [`GuiHeroFrame`]:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `hero` (`None`) | no Hero frame |
//! | `selected` | the body list's `GuiListId`, `shows-hero:{series_id}`: the Episodes list is one instance per series |
//! | `workspace_loading` | the body's notice, `Loading` with `Loading episodes…`, and an empty season pill |
//! | `playing_episode_id` | `playing` on the body row whose episode id it names: the playing Workspace row keeps its own mark |
//! | the action row | `Play` and `Enqueue` on an episode Hero, and `Play`, `Shuffle`, and `Enqueue` on a series Hero (the one with a Workspace), as `GuiHeroActionFrame`s with stable ids |
//! | the backdrop | no neutral field can carry it: the baked width is the window's pane width, so the Hero mints it |
//! | the cast | none on Shows: empty |
//!
//! [`GuiShowsHero`] → the Hero's bands:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `title` | the header's title on a series Hero, and the detail's label on both subjects; on an episode Hero it is also the detail's name line |
//! | `parent` | the header's title on an episode Hero (the series took the header), which also makes the detail's name line an episode |
//! | `facts.pills` | the header's pills |
//! | `facts.rows` | the detail's labelled fact rows |
//! | `overview` | the Hero's `overview` |
//! | `art_shape` | the Hero's `art_shape` |
//! | `art` | the Hero's `art` |
//! | `workspace` | the body's `Workspace` list: the seasons choice in its header and the selected season's episodes as rows; `None` paints no body band, which is the episode Hero |
//! | `heart` | the Hero's `favourite`, with the item's key and its state |
//!
//! [`GuiShowsWorkspace`] → the body's list:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `seasons` | the header's one `GuiChoiceFrame` (id `seasons`, the selected season's name as its label, and one entry per season with its checked flag) |
//! | `selected_season` | the checked entry and the choice's label |
//! | `episodes` | the body's rows, keyed by the bare episode id |
//!
//! [`GuiShowsSeasonPillFrame`] → one entry of the seasons choice: `season_id`
//! is the entry's key, `name` its label, and `selected` its checked flag.

mod hero;
mod list;
mod rows;

use crate::bridge::frame::library::GuiLibrarySection;
use crate::gui_core::gui_library::list_layout::{GuiLayoutList, list_layout};
use crate::gui_core::gui_library::list_notice::NoticeTexts;
use crate::gui_core::{GuiCore, GuiDestinationKind, GuiLibraryView, GuiShowsProjection};

/// The choice id the header's view dropdown carries (design D7): the `Choose`
/// act names it, and the core resolves it to the destination's own view.
pub(super) const VIEW_CHOICE_ID: &str = "view";

/// The choice id the header's member selector carries (change
/// `aggregate-libraries` design D4): the `Choose` act names it, and the core
/// resolves it to the member toggle or All.
pub(super) const COLLECTIONS_CHOICE_ID: &str = "collections";

/// The choice id the Hero body's season dropdown carries (design D7).
pub(super) const SEASONS_CHOICE_ID: &str = "seasons";

/// The word the season dropdown's trigger paints while no season is selected.
const NO_SEASON_LABEL: &str = "Season";

/// The Hero's action ids (design D5, D7): the resolver matches these strings,
/// so the id the frame mints and the command it means cannot drift.
pub(super) const HERO_PLAY: &str = "play";
pub(super) const HERO_SHUFFLE: &str = "shuffle";
pub(super) const HERO_ENQUEUE: &str = "enqueue";

/// The episode Hero's actions, in paint order (design D5): the stable id the
/// core resolves and the label the control paints.
const HERO_ACTIONS: [(&str, &str); 2] = [(HERO_PLAY, "Play"), (HERO_ENQUEUE, "Enqueue")];

/// The series Hero's actions, in paint order: a series holds many episodes, so
/// it adds Shuffle between Play and Enqueue.
const WORKSPACE_HERO_ACTIONS: [(&str, &str); 3] = [
    (HERO_PLAY, "Play"),
    (HERO_SHUFFLE, "Shuffle"),
    (HERO_ENQUEUE, "Enqueue"),
];

/// The word the body list's header names (design D4): the table's accessible
/// name today.
const WORKSPACE_HEADING: &str = "Episodes";

/// The word the list paints while its rows have not landed.
const LOADING_TEXT: &str = "Loading…";

/// The words the list paints: the load line alone. The projection carries no
/// failure and no empty fact, so the shared notice's other two words never
/// paint.
const TEXTS: NoticeTexts = NoticeTexts {
    loading: LOADING_TEXT,
    failed: "",
    empty: "",
};

/// The word the Hero's body paints while the series detail or the selected
/// season's episodes have not landed.
const EPISODES_LOADING_TEXT: &str = "Loading episodes…";

/// The Shows destination's section frames (design D6, D5): the All series
/// tree or the flat New and Upcoming list, the selected series' or episode's
/// Hero, and the Status bar's location segments. The favourites views paint the
/// shared Favourites list, whose frames carry their own list identity, so this
/// function forwards to that projection. The section's chrome is the Library's,
/// not one destination's, so the caller fills it.
pub(in crate::gui_core::gui_library) fn section(
    core: &mut GuiCore,
    lib_idx: usize,
    label: Option<&str>,
) -> Option<GuiLibrarySection> {
    let projection = core.gui_shows_projection(lib_idx);
    let destination = GuiDestinationKind::Shows { lib_idx };
    if projection.view.is_favourites_view() {
        let layout = list_layout(&core.app, &core.gui, GuiLayoutList::Favourites(destination));
        return super::super::favourites::neutral::section(
            projection.favourites.as_ref(),
            lib_idx,
            destination,
            layout,
            label,
        );
    }
    let layout = list_layout(&core.app, &core.gui, shows_list(projection.view, lib_idx));
    Some(GuiLibrarySection {
        list: list::list_frame(lib_idx, &projection, layout),
        hero: hero::hero_frame(&projection),
        tabs: Vec::new(),
        current_tab: None,
        home_active: false,
        location: location(&projection, label),
    })
}

/// The Shows list a view paints (gui-library-first-layout design D7): the All
/// series tree and the Upcoming list offer no List layout, and the flat New
/// list does. A favourites view paints the Favourites list, whose section runs
/// before the list frame this function's caller builds. The layout switch's
/// resolver reads the same mapping, so the two cannot name different lists.
pub(super) fn shows_list(view: GuiLibraryView, lib_idx: usize) -> GuiLayoutList {
    match view {
        GuiLibraryView::New => GuiLayoutList::ShowsNew(lib_idx),
        GuiLibraryView::Upcoming => GuiLayoutList::ShowsUpcoming,
        GuiLibraryView::All => GuiLayoutList::ShowsTree,
        GuiLibraryView::Favourites
        | GuiLibraryView::FavouriteShows
        | GuiLibraryView::FavouriteEpisodes => {
            GuiLayoutList::Favourites(GuiDestinationKind::Shows { lib_idx })
        }
    }
}

/// The Status bar's location segments (design D10): the destination's tab
/// label, the active view's label while the view is a favourites one (the
/// series list is the whole library and paints no collection selector), and the
/// selected row's title, or the Favourites list's own pick.
fn location(projection: &GuiShowsProjection, label: Option<&str>) -> Vec<String> {
    let mut segments = Vec::new();
    segments.extend(label.map(ToOwned::to_owned));
    match projection.view {
        GuiLibraryView::Favourites
        | GuiLibraryView::FavouriteShows
        | GuiLibraryView::FavouriteEpisodes => {
            segments.push(projection.view.label().to_owned());
            if let Some(favourites) = projection.favourites.as_ref()
                && let Some(title) = super::super::favourites::neutral::picked_title(favourites)
            {
                segments.push(title);
            }
        }
        GuiLibraryView::All | GuiLibraryView::New | GuiLibraryView::Upcoming => {
            if let Some(title) = selected_title(projection) {
                segments.push(title);
            }
        }
    }
    segments
}

/// The selected row's title (design D10): the title of the row the core
/// selected, which is the row the Hero shows. A selection that names no carried
/// row leaves the segment out.
fn selected_title(projection: &GuiShowsProjection) -> Option<String> {
    let selected = projection.selected.as_deref()?;
    projection
        .rows
        .iter()
        .find(|row| row.id == selected)
        .map(|row| row.title.clone())
}

#[cfg(test)]
mod tests;
