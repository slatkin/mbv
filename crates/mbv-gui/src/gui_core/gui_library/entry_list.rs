//! The GUI Library's one collection-scoped entry-list projection (row 7C.4,
//! from the /simplify review of PR 993): the entry row and projection frame
//! the Feeds (row 11.1) and Podcasts (row 10.1) destinations share, the
//! row-state arm both of their row builders apply, and the select-by-id arm the
//! Audiobooks destination (row 9.1) shares with them. Each destination's own
//! module keeps what is truly its own — the collection catalogs, the row
//! builder, the Hero, and the loads — so the share carries only the vocabulary
//! every list paints and the fallback rules every list applies. Audiobooks has
//! no collection selector (its letter rail replaces the TUI's surname buckets)
//! and a book row of its own fields, so it takes the selection arm only.

use mbv_ui_model::media_list::MediaSemanticState;

use super::GuiListSortFrame;
use super::artwork::{GuiRowArt, GuiRowMediaKind};
use super::collection::{GuiCollectionNoun, GuiCollectionSet, GuiCollectionTarget, GuiCollections};
use crate::bridge::frame::list::{GuiFactColumn, GuiMetaKindFrame, GuiMetaSegmentFrame};

/// One row of a collection-scoped destination's entry list (rows 10.1,
/// 11.1). The identity is the entry's stable Service identity, encoded as one
/// opaque string a select, play, or enqueue command sends, never a row
/// position.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiEntryRow {
    /// The entry identity, as the destination's id encoding writes it.
    pub id: String,
    /// The entry's display title, the row's primary label.
    pub title: String,
    /// The row's secondary label — the fact that names the row's scope (the
    /// subscription, the show) in the merged Latest view.
    pub subtitle: Option<String>,
    /// The row's publish date (design D8): the Date column's fact, the TUI
    /// row's `day month` text (`fmt_publish_date_short` over the publish
    /// instant), which the Feeds Hero body keeps as its trailing gutter. `None`
    /// on an undated entry, and `Some("")` never rides here — the TUI's rows
    /// drop an empty gutter too.
    pub date: Option<String>,
    /// The row's duration in the list's short form (design D8): the Duration
    /// column's fact. Podcasts paint the total, or the time left while the row
    /// resumes; Feeds paint the total alone. `None` when the entry carries no
    /// duration.
    pub duration: Option<String>,
    /// The row's description line (design D8): the Description column's fact,
    /// the episode's cleaned description. `None` when the entry carries none or
    /// it cleans to nothing, and every Feeds row, whose entries have no
    /// description.
    pub description: Option<String>,
    /// The row's played state, the shared media-list semantic state its
    /// provider's constructor derives: `Played` for an item Play would not
    /// resume, `Active` with the resume percent exactly when Play would
    /// resume a saved position, otherwise `Ordinary`.
    pub state: MediaSemanticState,
    /// The row's rail letter (design D6): the first letter of the entry's
    /// title, or `#` for a digit- or symbol-led title. `Some` exactly while
    /// the list's sort is a name sort, so a date-ordered list shows no rail.
    pub sort_letter: Option<char>,
    /// The row's art (gui-delineated-rows design D4).
    pub art: GuiRowArt,
    /// The media kind the row shows when it has no image (design D4).
    pub media: GuiRowMediaKind,
}

/// The collection-scoped entry-list projection a destination paints (rows 10.1,
/// 11.1): the destination's collection selector, the selection's entry rows,
/// the core's selected entry, and its Hero. No Workspace rides here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuiEntryListProjection<H> {
    /// The destination's collection selector (gui-collection-dropdown design
    /// D6): All, every scope in the destination's order with its checked
    /// flag, and the destination's noun.
    pub collections: GuiCollections,
    /// Whether the active view's content is still landing: the feed tab's
    /// fetch for Feeds, the show catalog's pages and the active view's own
    /// episode fetches for Podcasts.
    pub loading: bool,
    /// Whether the active view's fetch failed: always `false` for Feeds — the
    /// tab keeps no failure state, a failed subscription flashes the TUI's
    /// toast and keeps its previous entries — and the browse state's error
    /// for Podcasts, whose published episodes keep serving when they can.
    pub failed: bool,
    /// The selection's entry rows: All merges every scope's entries, and a
    /// checked set holds the checked scopes' — in the destination's list
    /// sort order.
    pub rows: Vec<GuiEntryRow>,
    /// The list's sort control (design D7): the target a press names, its
    /// active sort, and the choices the destination offers.
    pub sort: Option<GuiListSortFrame>,
    /// The core's selected entry (rows 10.1, 11.1), as the frame painted it:
    /// the pick the select command last named while the active list still
    /// carries it, else that list's first row — the Hero default, so the Hero
    /// paints as soon as a list lands. `None` while the list holds no row.
    pub selected: Option<String>,
    /// The selected entry's Hero facts; `None` while no entry is selected.
    pub hero: Option<H>,
}

impl<H> Default for GuiEntryListProjection<H> {
    /// The empty projection: All with no collections. The Feeds target is the
    /// one value the shared shape can carry — only a destination whose frame
    /// gate excludes it (a non-podcast library, a Feeds tab with no
    /// subscriptions) paints it, and no painter then reads the selector.
    fn default() -> Self {
        Self {
            collections: GuiCollections::new(
                GuiCollectionTarget::Feeds,
                &GuiCollectionSet::All,
                GuiCollectionNoun::Subscriptions,
                std::iter::empty::<(String, String)>(),
            ),
            loading: false,
            failed: false,
            rows: Vec::new(),
            sort: None,
            selected: None,
            hero: None,
        }
    }
}

/// The row the Hero shows (rows 9.1, 10.1, 11.1): the core's pick while the
/// list still carries it, else the list's first row — the Hero default, so
/// the Hero paints as soon as a list lands. `None` while the list holds no
/// row. `listed` is the list's membership test over a row id, and `first`
/// yields the list's first row's id.
pub(in crate::gui_core::gui_library) fn picked_or_first(
    picked: Option<String>,
    listed: impl Fn(&str) -> bool,
    first: impl FnOnce() -> Option<String>,
) -> Option<String> {
    picked.filter(|picked| listed(picked)).or_else(first)
}

/// One entry row's neutral frame (design D6, D8): a flat `Leaf` at depth zero
/// that carries the entry's played or resume state, its facts in the Fact
/// columns `columns` names — one cell per column, a column the row holds no
/// fact for staying empty — its description line, its art thumb, and the hover
/// controls an entry offers. No fact rides the trailing text: the columns are
/// the row's only gutter. The Podcasts and Feeds lists paint the same row, so
/// this is the one mapping both read; a press, a play, and an enqueue name the
/// row's stable identity.
pub(super) fn neutral_row(
    row: &GuiEntryRow,
    columns: &[GuiFactColumn],
) -> crate::bridge::frame::list::GuiListRowFrame {
    use crate::bridge::frame::library::{GuiRowArtFrame, GuiRowMediaKindFrame, row_thumb_frame};
    use crate::bridge::frame::list::{
        GuiHomeRowStateFrame, GuiListRowFrame, GuiRowActionId, GuiRowActionsFrame,
        GuiRowCellsFrame, GuiRowKey, GuiRowRole,
    };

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
            actions: vec![GuiRowActionId::Play, GuiRowActionId::Enqueue],
            toggle: false,
        },
    }
}

/// One Fact cell (design D8): the row's fact for `column` as the typed segment
/// the column paints, `None` where the row holds no fact for it — an empty cell
/// keeps its place, so a value never shifts into another column.
fn row_fact(row: &GuiEntryRow, column: GuiFactColumn) -> Option<GuiMetaSegmentFrame> {
    let (text, kind) = match column {
        GuiFactColumn::Date => (row.date.as_ref()?, GuiMetaKindFrame::Date),
        GuiFactColumn::Duration => (row.duration.as_ref()?, GuiMetaKindFrame::Time),
        GuiFactColumn::Description => (row.description.as_ref()?, GuiMetaKindFrame::Plain),
        GuiFactColumn::Year
        | GuiFactColumn::Runtime
        | GuiFactColumn::Genre
        | GuiFactColumn::Narrator
        | GuiFactColumn::Trailing => return None,
    };
    Some(GuiMetaSegmentFrame {
        text: text.clone(),
        kind,
    })
}
