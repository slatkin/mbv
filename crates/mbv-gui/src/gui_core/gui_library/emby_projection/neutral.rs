//! The plain Emby library's neutral frames (design D6 and D5 of
//! `gui-component-architecture`): the active list — the plain mode's name order
//! or the feed-group mode's merged date order — as one [`GuiListFrame`], and
//! the selected row's Hero as one [`GuiHeroFrame`]. The window paints these
//! frames and sends a `GuiListAct` or a `GuiHeroAct` back (design D7); the core
//! resolves each act to the command the destination runs today.
//!
//! The frame carries every row the list projects. The window's filter text
//! picks the rows it paints (design D11), so the frame carries no filtered
//! subset. The Favourites view paints its own list, so this projection mints no
//! list frame for it and no Hero of its own.
//!
//! ## The old per-destination frame's facts, and the neutral field each one
//! ## goes to
//!
//! [`GuiEmbyList`] → [`GuiListFrame`]:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `lib_idx` | the list's `GuiListId`, `emby:{lib_idx}:{view}`; the index itself is the core's |
//! | `library_name` | no neutral field: the header paints the Service mark and no text label, because the tab bar already names the library |
//! | `collections` | the header's one `GuiChoiceFrame` (id `collections`, the selector's own label, the checkbox its entries paint, the filter row that narrows them, the All entry, every root folder with its checked flag, and the Favourites entry that selects the Favourites view), present exactly in the feed-group mode, whose header paints no other dropdown |
//! | `collection_names` | no neutral field: the Library Status bar's location reads it, not the list |
//! | `feed_group` | no neutral field: the rows' own subtitles, Fact columns, and letters carry the mode's difference |
//! | `view` | the id's view segment, and — in the plain mode alone, whose header carries no collection selector — the header's view `GuiChoiceFrame` (id `view`, the active view's label, and every choice the destination offers with its checked flag); the Favourites view mints no list frame |
//! | `loading` | the list's one notice, `Loading` |
//! | `failed` | the notice, `Failed`, with `Couldn’t load this library.` |
//! | `rows` | `Heading` rows under a name sort, keyed `emby-letter:{letter}`, and flat `Leaf` rows at depth zero keyed by the row's stable Service id |
//! | `sort` | the header's `sort`, present on the All view |
//! | the destination's Fact columns (design D8) | the header's `columns`: `Year, Runtime, Genre` in the plain mode and on the Favourites list, `Date, Runtime` in the feed-group mode |
//! | the List layout | the header's `layout`, present in the plain mode and the feed-group mode |
//! | a landed list holding no row | the notice, `Empty` with `No items` |
//! | `favourites` | no neutral field here: the Favourites view paints the favourites list, which [`GuiFavouritesList`](super::super::GuiFavouritesList) mints |
//! | the A to Z rail | the list's `letters`, present exactly while a painted row carries a letter |
//!
//! [`GuiEmbyRow`] → one flat `Leaf` row:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `id` | the row's key, the stable Service id |
//! | `title` | the row's title cell, with its folder count decoration |
//! | `subtitle` | the row's subtitle cell: the feed-group mode's programme; the plain mode and the Favourites list carry none |
//! | `year` | the `Year` column's cell, and the `Date` column's in the feed-group mode |
//! | `runtime` | the `Runtime` column's cell |
//! | `genre` | the `Genre` column's cell |
//! | `description` | the row's `description`, which the Large layout paints under the title |
//! | `sort_letter` | the `Heading` row above the first row of the letter, and the rail's entry |
//! | `kind` | the hover controls: `Play` and `Enqueue` on every row, and `Shuffle` on a `Collection` row alone |
//! | `state` | the row's `play` state, which is the shared Emby play state in both modes |
//! | `art` | the row's `art` thumb, with the image's fit and its loading state |
//! | `media` | the thumb frame's media kind, which the thumb paints in place of a missing image |
//! | the playing row (the plain list paints none) | `playing: false` |
//!
//! [`GuiEmbyDetail`] → [`GuiHeroFrame`]:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `selected` | the list frame's `selected` key, which the window fills the picked row from; the Hero carries the selected row's own facts |
//! | `hero` (`None`) | no Hero frame |
//!
//! [`GuiEmbyHero`] → the Hero's bands:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `title` | the Hero's `title`: the item's own name (design D3) |
//! | `facts.pills` | the Hero's meta entries, in their old order |
//! | `facts.rows` | the Hero's labelled fact rows |
//! | `overview` | the Hero's `overview` |
//! | `art_shape` | the Hero's `art_shape` |
//! | `art` | the Hero's `art` |
//! | `cast` | the Hero's `cast`: each member's name and role (design D6; user request 2026-12-08) |
//! | `heart` | the Hero's `favourite`, with the item's key and its state |
//! | the header band's backdrop | no neutral field: the baked width is the window's pane width, so the Hero mints it |
//! | the Hero's list band (the plain library paints none) | `body: None` |

use std::sync::Arc;

use crate::bridge::frame::hero::GuiHeroFactsFrame;
use crate::bridge::frame::hero::{
    GuiHeroActionFrame, GuiHeroBodyFrame, GuiHeroFavouriteFrame, GuiHeroFrame,
};
use crate::bridge::frame::library::collections::collections_choice;
use crate::bridge::frame::library::{
    GuiArtShapeFrame, GuiLibrarySection, GuiRowArtFrame, GuiRowMediaKindFrame, row_thumb_frame,
};
use crate::bridge::frame::list::{
    GUI_RAIL_LETTERS, GuiChoiceEntryFrame, GuiChoiceFrame, GuiChoiceId, GuiChoiceKey,
    GuiChoiceMarkFrame, GuiFactColumn, GuiHomeRowStateFrame, GuiLetterFrame, GuiLettersFrame,
    GuiListFilterFrame, GuiListFrame, GuiListHeaderFrame, GuiListId, GuiListNoticeFrame,
    GuiListRefreshFrame, GuiListRowFrame, GuiListShape, GuiMetaKindFrame, GuiMetaSegmentFrame,
    GuiRowActionId, GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey, GuiRowRole,
    GuiServiceMarkFrame,
};
use crate::gui_core::gui_library::list_layout::{GuiLayoutList, list_layout};
use crate::gui_core::gui_library::list_notice::{NoticeTexts, list_notice as notice};
use crate::gui_core::gui_library::neutral_common::hero_actions as actions_of;
use crate::gui_core::gui_library::neutral_common::{heading_mark, letter_heading, meta_entries};
use crate::gui_core::{
    GuiCollections, GuiCore, GuiDestinationKind, GuiEmbyHero, GuiEmbyProjection, GuiEmbyRow,
    GuiEmbyRowKind, GuiHeroHeart, GuiLibraryView, GuiListLayout,
};

/// The choice id the header's view dropdown carries (design D7): the `Choose`
/// act names it, and the core resolves it to the destination's own view.
pub(in crate::gui_core::gui_library) const VIEW_CHOICE_ID: &str = "view";

/// The choice id the header's collection selector carries (design D7): the
/// `Choose` act names it, and the core resolves it to the folder selection.
pub(super) const COLLECTIONS_CHOICE_ID: &str = "collections";

/// The heading key prefix of the list's letter headings (design D6): the hook
/// the plain library's headings keep today.
const HEADING_KEY: &str = "emby-letter";

/// The Fact columns a plain Emby library and its Favourites list name
/// (gui-library-first-layout design D8), in priority order: the production
/// year, the runtime, and the genres. The shared Favourites list paints this
/// same order, whichever destination's items it holds.
pub(in crate::gui_core::gui_library) const PLAIN_COLUMNS: [GuiFactColumn; 3] = [
    GuiFactColumn::Year,
    GuiFactColumn::Runtime,
    GuiFactColumn::Genre,
];

/// The Fact columns the feed-group mode names (design D8): the production-year
/// date and the runtime. Its rows keep the programme (root folder) as their
/// subtitle.
const FEED_COLUMNS: [GuiFactColumn; 2] = [GuiFactColumn::Date, GuiFactColumn::Runtime];

/// The Fact columns the active list names (design D8): the feed-group mode's
/// date and runtime, the plain mode's year, runtime, and genre.
fn list_columns(projection: &GuiEmbyProjection) -> &'static [GuiFactColumn] {
    if projection.feed_group {
        &FEED_COLUMNS
    } else {
        &PLAIN_COLUMNS
    }
}

/// The Hero's action ids (design D5, D7): the resolver matches these strings,
/// so the id the frame mints and the command it means cannot drift. The
/// Favourites Hero paints this same frame, so its resolver reads them too.
pub(in crate::gui_core::gui_library) const HERO_PLAY: &str = "play";
pub(in crate::gui_core::gui_library) const HERO_ENQUEUE: &str = "enqueue";

/// The Hero's actions, in paint order (design D5): the stable id the core
/// resolves and the label the control paints.
const HERO_ACTIONS: [(&str, &str); 2] = [(HERO_PLAY, "Play"), (HERO_ENQUEUE, "Enqueue")];

/// The word the list paints while its rows have not landed.
const LOADING_TEXT: &str = "Loading…";

/// The word the list paints while its fetch failed.
const FAILED_TEXT: &str = "Couldn’t load this library.";

/// The word the list paints while it landed holding no row.
const EMPTY_TEXT: &str = "No items";

const TEXTS: NoticeTexts = NoticeTexts {
    loading: LOADING_TEXT,
    failed: FAILED_TEXT,
    empty: EMPTY_TEXT,
};

/// The plain Emby destination's section frames (design D6, D5): the active
/// list, the selected row's Hero, and the Status bar's location segments. The
/// Favourites view paints the shared Favourites list, so this function forwards
/// to that projection. The section's chrome is the Library's, not one
/// destination's, so the caller fills it.
pub(in crate::gui_core::gui_library) fn section(
    core: &mut GuiCore,
    lib_idx: usize,
    label: Option<&str>,
) -> Option<GuiLibrarySection> {
    let projection = core.gui_emby_projection(lib_idx);
    let destination = GuiDestinationKind::Library { lib_idx };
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
    let layout = list_layout(&core.app, &core.gui, GuiLayoutList::Library(lib_idx));
    Some(GuiLibrarySection {
        list: list_frame(lib_idx, &projection, layout, label),
        hero: projection.hero.as_ref().map(emby_hero_frame),
        tabs: Vec::new(),
        current_tab: None,
        home_active: false,
        location: location(&projection, label),
    })
}

/// The plain Emby list's neutral frame (design D6): the active list with its
/// header facts, its letter headings, and its one notice.
fn list_frame(
    lib_idx: usize,
    projection: &GuiEmbyProjection,
    layout: Option<GuiListLayout>,
    label: Option<&str>,
) -> GuiListFrame {
    let columns = list_columns(projection);
    let (rows, letters) = lettered_rows(&projection.rows, columns);
    GuiListFrame {
        id: GuiListId::new(format!("emby:{lib_idx}:{}", projection.view.key())),
        shape: GuiListShape::Flat,
        selected: projection.selected.as_deref().map(GuiRowKey::new),
        header: Box::new(list_header(lib_idx, projection, layout, label)),
        rows: Arc::from(rows),
        letters,
        notice: list_notice(projection),
    }
}

/// The Status bar's location segments (design D10): the destination's tab
/// label, the selected collections in the feed-group mode, and the selected
/// row's title. A plain library paints no collection segment, whose list is the
/// whole library.
fn location(projection: &GuiEmbyProjection, label: Option<&str>) -> Vec<String> {
    let mut segments = Vec::new();
    segments.extend(label.map(ToOwned::to_owned));
    if projection.feed_group {
        segments.extend(projection.collection_names.iter().cloned());
    }
    if let Some(title) = selected_title(projection) {
        segments.push(title);
    }
    segments
}

/// The selected row's title (design D10): the title of the row the core
/// selected, which is the row the Hero shows. A selection that names no carried
/// row leaves the segment out.
fn selected_title(projection: &GuiEmbyProjection) -> Option<String> {
    let selected = projection.selected.as_deref()?;
    projection
        .rows
        .iter()
        .find(|row| row.id == selected)
        .map(|row| row.title.clone())
}

/// The list header's facts (design D6): the Emby mark, the mode's one dropdown
/// — the collection selector carrying the Favourites entry in the feed-group
/// mode, the view dropdown elsewhere — the All view's sort control, the
/// refresh control, and the `/` filter field, whose placeholder names the
/// selected collections.
fn list_header(
    lib_idx: usize,
    projection: &GuiEmbyProjection,
    layout: Option<GuiListLayout>,
    label: Option<&str>,
) -> GuiListHeaderFrame {
    GuiListHeaderFrame {
        heading: heading_mark(GuiServiceMarkFrame::Emby, label),
        sort: if projection.view == GuiLibraryView::All {
            projection.sort.clone()
        } else {
            None
        },
        layout,
        columns: list_columns(projection).to_vec(),
        choices: header_choices(lib_idx, projection),
        filter: Some(GuiListFilterFrame {
            placeholder: filter_placeholder(&projection.collection_names),
            label: "Filter items".to_owned(),
        }),
        refresh: GuiListRefreshFrame::Idle,
        expand_all: false,
        collapse_all: false,
    }
}

/// The header's dropdowns (design D6, D7; user requirement, one view
/// dropdown): the feed-group mode paints its one selector frame, which carries
/// the Favourites entry beside the collection rows. A non-Music aggregate
/// destination paints the ordinary view dropdown and, beside it, its member
/// selector, as the Shows destination paints its collection selector. Every
/// other library paints the view dropdown alone, because its header carries no
/// selector.
fn header_choices(lib_idx: usize, projection: &GuiEmbyProjection) -> Vec<GuiChoiceFrame> {
    let view = view_choice(GuiDestinationKind::Library { lib_idx }, projection.view);
    match projection.collections.as_ref() {
        Some(collections) if projection.feed_group => {
            vec![feed_group_choice(collections, projection.view)]
        }
        Some(collections) => vec![view, collections_choice(COLLECTIONS_CHOICE_ID, collections)],
        None => vec![view],
    }
}

/// The feed-group mode's one dropdown (user requirement, one view dropdown):
/// the collection selector's All row, every root folder with its checked flag,
/// the checkbox mark, and the filter row, with the Favourites entry as its last
/// row. The mode paints this frame alone, so its header offers no second view
/// dropdown and Favourites is reachable from the one it has.
fn feed_group_choice(collections: &GuiCollections, active: GuiLibraryView) -> GuiChoiceFrame {
    let mut frame = collections_choice(COLLECTIONS_CHOICE_ID, collections);
    frame.entries.push(GuiChoiceEntryFrame {
        key: GuiChoiceKey::new(GuiLibraryView::Favourites.key()),
        label: GuiLibraryView::Favourites.label().to_owned(),
        checked: active.is_favourites_view(),
    });
    frame
}

/// The filter field's placeholder (design D6): the selected collections' names,
/// and the bare field while the list is the whole library.
fn filter_placeholder(names: &[String]) -> String {
    if names.is_empty() {
        "Filter".to_owned()
    } else {
        format!("Filter {}", names.join(" + "))
    }
}

/// The view dropdown's data (design D6, D7): the active view's own label as
/// the trigger, every choice the destination offers with its checked flag, the
/// radio mark its single choice paints, and no filter row. The favourites list
/// paints the same control over the same destination, so this is the one
/// builder both lists read.
pub(in crate::gui_core::gui_library) fn view_choice(
    destination: GuiDestinationKind,
    active: GuiLibraryView,
) -> GuiChoiceFrame {
    GuiChoiceFrame {
        id: GuiChoiceId::new(VIEW_CHOICE_ID),
        label: active.label().to_owned(),
        mark: GuiChoiceMarkFrame::Radio,
        filter: None,
        entries: GuiLibraryView::choices(destination)
            .iter()
            .map(|view| GuiChoiceEntryFrame {
                key: GuiChoiceKey::new(view.key()),
                label: view.label().to_owned(),
                checked: *view == active,
            })
            .collect(),
    }
}

/// The one notice the list paints (design D6): the load line while the list
/// has not landed, else the failure line, else the empty line over a landed
/// list holding no row.
fn list_notice(projection: &GuiEmbyProjection) -> Option<GuiListNoticeFrame> {
    notice(
        projection.loading,
        projection.failed,
        projection.rows.is_empty(),
        &TEXTS,
    )
}

/// The list's rows in paint order (design D6): one letter heading per run of
/// rows of the same sort letter, then the rows themselves. A list whose rows
/// carry no letter paints its rows flat, with no heading and no rail.
fn lettered_rows(
    rows: &[GuiEmbyRow],
    columns: &[GuiFactColumn],
) -> (Vec<GuiListRowFrame>, Option<GuiLettersFrame>) {
    let mut built = Vec::with_capacity(rows.len());
    let mut heading: Option<char> = None;
    for row in rows {
        if let Some(letter) = row.sort_letter
            && heading != Some(letter)
        {
            heading = Some(letter);
            built.push(heading_row(letter));
        }
        built.push(item_row(row, columns));
    }
    let letters = carries_letters(rows).then(|| rail(rows));
    (built, letters)
}

/// One letter heading: a `Heading` row that paints no press.
fn heading_row(letter: char) -> GuiListRowFrame {
    letter_heading(format!("{HEADING_KEY}:{letter}"), letter)
}

/// Whether any row carries a rail letter: a name sort paints the rail, and a
/// date sort paints none.
fn carries_letters(rows: &[GuiEmbyRow]) -> bool {
    rows.iter().any(|row| row.sort_letter.is_some())
}

/// The rail over the list (design D6): A to Z, each letter anchored on the
/// first row under it, so a letter with no row is disabled.
fn rail(rows: &[GuiEmbyRow]) -> GuiLettersFrame {
    GuiLettersFrame {
        letters: GUI_RAIL_LETTERS
            .iter()
            .map(|letter| GuiLetterFrame {
                letter: *letter,
                first: rows
                    .iter()
                    .find(|row| row.sort_letter == Some(*letter))
                    .map(|row| GuiRowKey::new(row.id.clone())),
            })
            .collect(),
    }
}

/// One item row (design D6, D8): a flat leaf that carries the shared Emby play
/// state in both modes, the row's facts in the Fact columns `columns` names —
/// one cell per column, a column the row holds no fact for staying empty — the
/// row's description line, and the hover controls its kind offers. No fact
/// rides the trailing text any more, so the columns are the row's only gutter.
/// The Favourites list paints the same row frame over the plain list's columns,
/// so this mapping is the one both lists read.
pub(in crate::gui_core::gui_library) fn item_row(
    row: &GuiEmbyRow,
    columns: &[GuiFactColumn],
) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(row.id.clone()),
        role: GuiRowRole::Leaf,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: row.title.clone(),
            subtitle: row.subtitle.clone(),
            facts: Vec::new(),
            trailing: None,
        },
        columns: columns
            .iter()
            .map(|column| row_fact(row, *column))
            .collect(),
        description: row.description.clone(),
        play: Some(GuiHomeRowStateFrame::from(&row.state)),
        playing: false,
        span: None,
        art: Some(row_thumb_frame(
            &GuiRowArtFrame::from(&row.art),
            GuiRowMediaKindFrame::from(row.media),
        )),
        expandable: false,
        hover_actions: GuiRowActionsFrame {
            actions: item_actions(row.kind),
            toggle: false,
        },
    }
}

/// One Fact cell (design D8): the row's fact for `column` as the typed segment
/// the column paints, `None` where the row holds no fact for it — an empty cell
/// keeps its place, so a value never shifts into another column.
fn row_fact(row: &GuiEmbyRow, column: GuiFactColumn) -> Option<GuiMetaSegmentFrame> {
    let (text, kind) = match column {
        GuiFactColumn::Year | GuiFactColumn::Date => (row.year.as_ref()?, GuiMetaKindFrame::Date),
        GuiFactColumn::Runtime => (row.runtime.as_ref()?, GuiMetaKindFrame::Time),
        GuiFactColumn::Genre => (row.genre.as_ref()?, GuiMetaKindFrame::Plain),
        GuiFactColumn::Duration
        | GuiFactColumn::Narrator
        | GuiFactColumn::Description
        | GuiFactColumn::Trailing => return None,
    };
    Some(GuiMetaSegmentFrame {
        text: text.clone(),
        kind,
    })
}

/// The hover controls an Emby row offers (design D3, D7): play and enqueue on
/// every row, and shuffle on a collection row alone, whose menu carries the
/// shuffle entry.
fn item_actions(kind: GuiEmbyRowKind) -> Vec<GuiRowActionId> {
    let mut actions = vec![GuiRowActionId::Play, GuiRowActionId::Enqueue];
    if kind == GuiEmbyRowKind::Collection {
        actions.push(GuiRowActionId::Shuffle);
    }
    actions
}

/// The plain Emby Hero's frame (design D3, D6): the item's own name as the
/// title, its old header pills as the meta line in their old order, and its
/// labelled rows. The item is its own largest unit, so the meta line leads with
/// its own short facts and no entry carries the library place. The Favourites
/// Hero paints this same frame.
pub(in crate::gui_core::gui_library) fn emby_hero_frame(hero: &GuiEmbyHero) -> GuiHeroFrame {
    let facts = GuiHeroFactsFrame::from(&hero.facts);
    GuiHeroFrame {
        title: hero.title.clone(),
        // A library's own Hero is already at the item's place.
        title_link: false,
        meta: meta_entries(facts.pills),
        rows: facts.rows,
        art_shape: GuiArtShapeFrame::from(hero.art_shape),
        art: hero.art.as_ref().map(crate::art::GuiArtRef::from),
        overview: hero.overview.clone(),
        // The picked item's cast, each member's name and role (design D6;
        // user request 2026-12-08): the core fetches no cast photo.
        cast: hero.cast.iter().map(Into::into).collect(),
        actions: hero_actions(),
        menu: Vec::new(),
        favourite: hero.heart.as_ref().map(hero_favourite),
        body: GuiHeroBodyFrame::None,
    }
}

/// The Hero's action row (design D5): Play, then Enqueue, in paint order.
fn hero_actions() -> Vec<GuiHeroActionFrame> {
    actions_of(&HERO_ACTIONS)
}

/// The Hero's favourite heart (design D5): the item the toggle addresses and
/// its state, `None` while the item supports no favourite.
fn hero_favourite(heart: &GuiHeroHeart) -> GuiHeroFavouriteFrame {
    GuiHeroFavouriteFrame {
        item: GuiRowKey::new(heart.item_id.clone()),
        favourite: heart.favourite,
    }
}

#[cfg(test)]
mod tests;
