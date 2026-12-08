//! The Audiobooks destination's neutral frames (design D6 and D5 of
//! `gui-component-architecture`): the flat book list as one [`GuiListFrame`],
//! and the selected book's Hero with its chapters Workspace body as one
//! [`GuiHeroFrame`]. The window paints these frames and sends a `GuiListAct`
//! or a `GuiHeroAct` back (design D7); the core resolves each act to the
//! command the destination runs today.
//!
//! The frame carries every row the projection builds. The window's filter text
//! picks the rows it paints (design D11), so the frame carries no filtered
//! subset.
//!
//! ## The old per-destination frame's facts, and the neutral field each one
//! ## goes to
//!
//! [`GuiAudiobooksList`] → [`GuiListFrame`]:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `lib_idx` | the list's `GuiListId`, `audiobooks:{lib_idx}`; the index itself is the core's |
//! | `loading` | the list's one notice, `Loading` |
//! | `failed` | the notice, `Failed`, with `Couldn’t load this catalog.` |
//! | `rows` | `Heading` rows under a name sort, keyed `abs-letter:{letter}`, and flat `Leaf` rows at depth zero keyed by the book's `library_item_id` |
//! | `sort` | the header's `sort` |
//! | the List layout | the header's `layout`, present on the book list and on no Hero body |
//! | the destination's Fact columns (gui-library-first-layout design D8) | the header's `columns`: `Duration, Narrator, Genre` |
//! | a landed list holding no row | the notice, `Empty` with `No audiobooks` |
//! | the header's Audiobookshelf mark | the header's `Mark(Audiobookshelf)` heading |
//! | the header's Refresh control | the header's `refresh` |
//! | the collection selector, the view dropdown, the tree controls (Audiobooks paints none) | no `GuiChoiceFrame`, no Expand all and Collapse all |
//! | the A to Z rail | the list's `letters`, present exactly while a painted row carries a letter |
//! | the list's filter text | no neutral field: it is window list state (design D11) |
//!
//! [`GuiAudiobooksRowFrame`] → one flat `Leaf` row:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `id` | the row's key, the book's stable `library_item_id` |
//! | `title` | the row's title cell |
//! | `subtitle` | the row's subtitle cell: the author credit |
//! | `duration` | the `Duration` column's cell, typed as a time; `None` while the catalog holds no duration |
//! | `narrator` | the `Narrator` column's cell, typed as plain text |
//! | `genre` | the `Genre` column's cell, typed as plain text |
//! | `description` | the row's `description`, which the Large layout paints under the title; Audiobooks names no Description column |
//! | `sort_letter` | the `Heading` row above the first row of the letter, and the rail's entry |
//! | `art` | the row's `art` thumb, with the image's fit and its loading state |
//! | `media` | the thumb frame's media kind, which the thumb paints in place of a missing image |
//! | the row's play state (Audiobooks paints none) | `play: None` |
//! | the hover controls | `Play` and `Enqueue`: a book is no collection, so it offers no shuffle and no toggle |
//! | the playing row (the list paints none) | `playing: false`, and `span: None` |
//!
//! [`GuiAudiobooksDetail`] → [`GuiHeroFrame`]:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `hero` (`None`) | no Hero frame |
//! | `selected` | the body list's `GuiListId`, `abs-hero:{book}`: the Chapters list is one instance per book |
//! | `workspace_loading` | the body's notice, `Loading` with `Loading chapters…`, while no Workspace has landed; a book whose detail has landed no Workspace paints no body band |
//! | `playing_book_id` | the chapter rows' `span`, carried exactly while it names the selected book: the window marks the row whose span holds the playhead position |
//! | the action row | `Play` and `Enqueue`, as `GuiHeroActionFrame`s with stable ids |
//! | the backdrop | no neutral field can carry it: the baked width is the window's pane width, so the Hero mints it |
//! | the cast and the favourite heart | none on Audiobooks: empty, and `None` |
//!
//! [`GuiAudiobooksHeroFrame`] → the Hero's bands:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `title` | the Hero's `title`: the book's own name; no title is a link |
//! | `facts.pills` | the meta line, in their old order: a book is its own largest unit, so no unit name leads it |
//! | `facts.rows` | the Hero's labelled fact rows, the Author row among them |
//! | `overview` | the Hero's `overview` |
//! | `art_shape` | the Hero's `art_shape`, the portrait box |
//! | `art` | the Hero's `art` |
//! | `workspace` | the body's `Workspace` list: the book's chapter rows |
//!
//! The spec's larger-unit examples name no author for a book, and its fact rule
//! puts an author in a label-and-value row, so a book has no larger-unit meta
//! entry: the `Author` row carries the author, and the meta line is the book's
//! own short facts.
//!
//! [`GuiAudiobooksWorkspaceFrame`] → the body's list:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `rows` | the body's `Leaf` rows at depth zero, keyed by the chapter's stable Service discriminator |
//!
//! [`GuiAudiobooksChapterRowFrame`] → one `Leaf` row of the body:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `chapter` | the row's key and its number cell: the value a chapter command names |
//! | `title` | the row's title cell |
//! | `duration` | the row's trailing segment, typed as a time; `None` while the chapter holds no duration |
//! | `start_ticks` and `end_ticks` | the row's `span`, present exactly while the Hero's book plays at the playhead |
//! | the hover controls | `Play` alone: a chapter enqueues nothing, and no press selects it |
//! | the row's play state (a chapter carries none) | `play: None`, and `playing: false`: the position picks the mark |

use std::sync::Arc;

use crate::bridge::frame::hero::{
    GuiHeroActionFrame, GuiHeroBodyFrame, GuiHeroFactsFrame, GuiHeroFrame,
};
use crate::bridge::frame::list::{
    GuiFactColumn, GuiListFilterFrame, GuiListFrame, GuiListHeaderFrame, GuiListHeadingFrame,
    GuiListId, GuiListNoticeFrame, GuiListNoticeKind, GuiListRefreshFrame, GuiListRowFrame,
    GuiListShape, GuiMetaKindFrame, GuiMetaSegmentFrame, GuiRowActionId, GuiRowActionsFrame,
    GuiRowCellsFrame, GuiRowKey, GuiRowRole, GuiRowSpanFrame, GuiServiceMarkFrame,
};
use crate::gui_core::gui_library::list_layout::{GuiLayoutList, list_layout, offered_layout};
use crate::gui_core::gui_library::list_notice::{NoticeTexts, list_notice as notice};
use crate::gui_core::gui_library::neutral_common::duration_segment;
use crate::gui_core::gui_library::neutral_common::heading_mark;
use crate::gui_core::gui_library::neutral_common::hero_actions as actions_of;
use crate::gui_core::gui_library::neutral_common::meta_entries;

use crate::bridge::frame::library::{
    GuiArtShapeFrame, GuiLibrarySection, GuiRowArtFrame, GuiRowMediaKindFrame, lettered_list_rows,
    row_thumb_frame,
};
use crate::gui_core::{
    GuiAudiobooksChapterRow, GuiAudiobooksHero, GuiAudiobooksProjection, GuiAudiobooksRow, GuiCore,
    GuiListLayout,
};

/// The heading key prefix of the list's letter headings (design D6): the hook
/// the book list's headings keep today.
const HEADING_KEY: &str = "abs-letter";

/// The Fact columns the book list names (gui-library-first-layout design D8),
/// in priority order: the book's duration, its narrator, and its genres. The
/// author stays the row's subtitle, and the description is the Large layout's
/// line alone, so it names no column.
const COLUMNS: [GuiFactColumn; 3] = [
    GuiFactColumn::Duration,
    GuiFactColumn::Narrator,
    GuiFactColumn::Genre,
];

/// The Hero's action ids (design D5, D7): the resolver matches these strings,
/// so the id the frame mints and the command it means cannot drift.
pub(super) const HERO_PLAY: &str = "play";
pub(super) const HERO_ENQUEUE: &str = "enqueue";

/// The Hero's actions, in paint order (design D5): the stable id the core
/// resolves and the label the control paints.
const HERO_ACTIONS: [(&str, &str); 2] = [(HERO_PLAY, "Play"), (HERO_ENQUEUE, "Enqueue")];

/// The word the body list's header names (design D4): the table's accessible
/// name today.
const WORKSPACE_HEADING: &str = "Chapters";

/// The word the list paints while its rows have not landed.
const LOADING_TEXT: &str = "Loading…";

/// The word the list paints while its fetch failed.
const FAILED_TEXT: &str = "Couldn’t load this catalog.";

/// The word the list paints while it landed holding no row.
const EMPTY_TEXT: &str = "No audiobooks";

const TEXTS: NoticeTexts = NoticeTexts {
    loading: LOADING_TEXT,
    failed: FAILED_TEXT,
    empty: EMPTY_TEXT,
};

/// The word the Hero's body paints while the book's detail has not landed.
const CHAPTERS_LOADING_TEXT: &str = "Loading chapters…";

/// The Audiobooks destination's section frames (design D6, D5): the book list,
/// the selected book's Hero, and the Status bar's location segments. The
/// section's chrome is the Library's, not one destination's, so the caller
/// fills it.
pub(in crate::gui_core::gui_library) fn section(
    core: &mut GuiCore,
    lib_idx: usize,
    label: Option<&str>,
) -> GuiLibrarySection {
    let projection = core.gui_audiobooks_projection(lib_idx);
    let layout = list_layout(&core.app, &core.gui, GuiLayoutList::Audiobooks(lib_idx));
    GuiLibrarySection {
        list: list_frame(lib_idx, &projection, layout, label),
        hero: hero_frame(&projection),
        tabs: Vec::new(),
        current_tab: None,
        home_active: false,
        location: location(&projection, label),
    }
}

/// The Audiobooks list's neutral frame (design D6): the book list with its
/// header facts, its letter headings, and its one notice.
fn list_frame(
    lib_idx: usize,
    projection: &GuiAudiobooksProjection,
    layout: Option<GuiListLayout>,
    label: Option<&str>,
) -> GuiListFrame {
    let (rows, letters) = lettered_list_rows(
        HEADING_KEY,
        projection
            .rows
            .iter()
            .map(|row| (row.sort_letter, item_row(row, &COLUMNS))),
    );
    GuiListFrame {
        id: GuiListId::new(format!("audiobooks:{lib_idx}")),
        shape: GuiListShape::Flat,
        selected: projection.selected.as_deref().map(GuiRowKey::new),
        header: Box::new(list_header(projection, layout, label)),
        rows: Arc::from(rows),
        letters,
        notice: list_notice(projection),
    }
}

/// The book Hero's neutral frame (design D3, D5): the book's own name as the
/// title, its meta line, its labelled rows, and its Chapters body. `None` while
/// no book is selected, which is an empty catalog.
fn hero_frame(projection: &GuiAudiobooksProjection) -> Option<GuiHeroFrame> {
    let hero = projection.hero.as_ref()?;
    Some(GuiHeroFrame {
        // The picked book's own name titles the Hero (design D3).
        title: hero.title.clone(),
        // The Audiobooks Hero is already at the book's place.
        title_link: false,
        // A book is its own largest unit, so no unit name leads the line and
        // its own short facts alone ride it.
        meta: meta_entries(GuiHeroFactsFrame::from(&hero.facts).pills),
        rows: GuiHeroFactsFrame::from(&hero.facts).rows,
        art_shape: GuiArtShapeFrame::from(hero.art_shape),
        art: hero.art.as_ref().map(crate::art::GuiArtRef::from),
        overview: hero.overview.clone(),
        // No Audiobooks item carries a cast (design D6).
        cast: Vec::new(),
        actions: hero_actions(),
        menu: Vec::new(),
        favourite: None,
        body: hero_body(projection, hero),
    })
}

/// The Status bar's location segments (design D10): the destination's tab
/// label and the selected book's title.
fn location(projection: &GuiAudiobooksProjection, label: Option<&str>) -> Vec<String> {
    let mut segments = Vec::new();
    segments.extend(label.map(ToOwned::to_owned));
    let selected = projection.selected.as_deref();
    if let Some(title) = selected
        .and_then(|selected| projection.rows.iter().find(|row| row.id == selected))
        .map(|row| row.title.clone())
    {
        segments.push(title);
    }
    segments
}

/// The list header's facts (design D6): the Audiobookshelf mark, the book
/// library's sort control, the refresh control, and the `/` filter field, which
/// names the books it narrows. Audiobooks has no collection selector, no view
/// dropdown, and no tree, so it carries no choice and no tree control.
fn list_header(
    list: &GuiAudiobooksProjection,
    layout: Option<GuiListLayout>,
    label: Option<&str>,
) -> GuiListHeaderFrame {
    GuiListHeaderFrame {
        heading: heading_mark(GuiServiceMarkFrame::Audiobookshelf, label),
        sort: list.sort.clone(),
        layout,
        columns: COLUMNS.to_vec(),
        choices: Vec::new(),
        filter: Some(GuiListFilterFrame {
            placeholder: "Filter books".to_owned(),
            label: "Filter books".to_owned(),
        }),
        refresh: GuiListRefreshFrame::Idle,
        expand_all: false,
        collapse_all: false,
    }
}

/// The one notice the list paints (design D6): the load line while the list
/// has not landed, else the failure line, else the empty line over a landed
/// list holding no row.
fn list_notice(list: &GuiAudiobooksProjection) -> Option<GuiListNoticeFrame> {
    notice(list.loading, list.failed, list.rows.is_empty(), &TEXTS)
}

/// One book row (design D6, D8): a flat leaf that carries the author credit as
/// its subtitle, the row's facts in the Fact columns `columns` names — one cell
/// per column, a column the row holds no fact for staying empty — the row's
/// description line, its art thumb, and the hover controls a book offers. No
/// fact rides the trailing text any more, so the columns are the row's only
/// gutter. A book carries no play state and is never the playing row.
fn item_row(row: &GuiAudiobooksRow, columns: &[GuiFactColumn]) -> GuiListRowFrame {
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
        play: None,
        playing: false,
        span: None,
        art: Some(row_thumb_frame(
            &GuiRowArtFrame::from(&row.art),
            GuiRowMediaKindFrame::from(row.media),
        )),
        expandable: false,
        hover_actions: GuiRowActionsFrame {
            actions: vec![GuiRowActionId::Play, GuiRowActionId::Enqueue],
            toggle: false,
        },
    }
}

/// One Fact cell (gui-library-first-layout design D8): the row's fact for
/// `column` as the typed segment the column paints, `None` where the row holds
/// no fact for it — an empty cell keeps its place, so a value never shifts into
/// another column.
fn row_fact(row: &GuiAudiobooksRow, column: GuiFactColumn) -> Option<GuiMetaSegmentFrame> {
    match column {
        GuiFactColumn::Duration => duration_segment(&row.duration),
        GuiFactColumn::Narrator => plain_segment(row.narrator.as_deref()),
        GuiFactColumn::Genre => plain_segment(row.genre.as_deref()),
        GuiFactColumn::Year
        | GuiFactColumn::Date
        | GuiFactColumn::Runtime
        | GuiFactColumn::Description
        | GuiFactColumn::Trailing => None,
    }
}

/// One plain-text Fact cell: the row's text as the column paints it, `None`
/// while the row carries none.
fn plain_segment(text: Option<&str>) -> Option<GuiMetaSegmentFrame> {
    let text = text?;
    (!text.is_empty()).then(|| GuiMetaSegmentFrame {
        text: text.to_owned(),
        kind: GuiMetaKindFrame::Plain,
    })
}

/// The Hero's action row (design D5): Play, then Enqueue, in paint order.
fn hero_actions() -> Vec<GuiHeroActionFrame> {
    actions_of(&HERO_ACTIONS)
}

/// The Hero's body band (design D5): the book's chapter rows as one Workspace
/// list, with the load line while the detail fetch has not landed. A book
/// whose detail has not landed and is not loading paints no body band.
fn hero_body(projection: &GuiAudiobooksProjection, hero: &GuiAudiobooksHero) -> GuiHeroBodyFrame {
    let playing =
        projection.playing_book_id.is_some() && projection.playing_book_id == projection.selected;
    let (rows, loading) = match (&hero.workspace, projection.workspace_loading) {
        (Some(workspace), _) => (
            workspace
                .rows
                .iter()
                .map(|row| chapter_row(row, playing))
                .collect::<Vec<_>>(),
            false,
        ),
        (None, true) => (Vec::new(), true),
        (None, false) => return GuiHeroBodyFrame::None,
    };
    GuiHeroBodyFrame::Workspace(GuiListFrame {
        id: body_id(projection),
        shape: GuiListShape::Flat,
        // A Hero body paints no pick: the rows it marks are the chapters the
        // playhead's span holds.
        selected: None,
        header: Box::new(GuiListHeaderFrame {
            heading: GuiListHeadingFrame::Title(WORKSPACE_HEADING.to_owned()),
            sort: None,
            layout: offered_layout(GuiLayoutList::HeroBody),
            columns: Vec::new(),
            choices: Vec::new(),
            filter: None,
            refresh: GuiListRefreshFrame::None,
            expand_all: false,
            collapse_all: false,
        }),
        rows: Arc::from(rows),
        letters: None,
        notice: loading.then(|| GuiListNoticeFrame {
            kind: GuiListNoticeKind::Loading,
            text: CHAPTERS_LOADING_TEXT.to_owned(),
        }),
    })
}

/// The body list's identity (design D6): one instance per book, so the
/// window's scroll survives a book switch and a re-landed detail.
fn body_id(projection: &GuiAudiobooksProjection) -> GuiListId {
    match projection.selected.as_deref() {
        Some(book) => GuiListId::new(format!("abs-hero:{book}")),
        None => GuiListId::new("abs-hero"),
    }
}

/// One chapter row of the body (design D5): a leaf whose key and number cell
/// are the chapter's stable Service discriminator, whose duration paints the
/// trailing cell, and whose hover offers Play alone. `playing` is the gate the
/// projection decides; the window's position picks the row, so every row keeps
/// `playing` false and carries its span while the gate holds.
fn chapter_row(row: &GuiAudiobooksChapterRow, playing: bool) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(row.chapter.to_string()),
        role: GuiRowRole::Leaf,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: Some(row.chapter.to_string()),
            title: row.title.clone(),
            subtitle: None,
            facts: Vec::new(),
            trailing: duration_segment(&row.duration),
        },
        columns: Vec::new(),
        description: None,
        play: None,
        playing: false,
        span: playing.then_some(GuiRowSpanFrame {
            start_ticks: row.start_ticks,
            end_ticks: row.end_ticks,
        }),
        art: None,
        expandable: false,
        hover_actions: GuiRowActionsFrame {
            actions: vec![GuiRowActionId::Play],
            toggle: false,
        },
    }
}

#[cfg(test)]
mod tests;
