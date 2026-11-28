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
//! | `collections` | the header's one `GuiChoiceFrame` (id `collections`, the selector's own label, the checkbox its entries paint, the filter row that narrows them, and the All entry plus every root folder with its checked flag), present exactly in the feed-group mode |
//! | `collection_names` | no neutral field: the Library Status bar's location reads it, not the list |
//! | `feed_group` | no neutral field: the rows' own subtitles, gutter dates, and letters carry the mode's difference |
//! | `view` | the id's view segment and the header's one view `GuiChoiceFrame` (id `view`, the active view's label, and every choice the destination offers with its checked flag); the Favourites view mints no list frame |
//! | `loading` | the list's one notice, `Loading` |
//! | `failed` | the notice, `Failed`, with `Couldn’t load this library.` |
//! | `rows` | `Heading` rows under a name sort, keyed `emby-letter:{letter}`, and flat `Leaf` rows at depth zero keyed by the row's stable Service id |
//! | `sort` | the header's `sort`, present on the All view |
//! | a landed list holding no row | the notice, `Empty` with `No items` |
//! | `favourites` | no neutral field here: the Favourites view paints the favourites list, which [`GuiFavouritesList`](super::super::GuiFavouritesList) mints |
//! | the A to Z rail | the list's `letters`, present exactly while a painted row carries a letter |
//!
//! [`GuiEmbyRowFrame`] → one flat `Leaf` row:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `id` | the row's key, the stable Service id |
//! | `title` | the row's title cell, with its folder count decoration |
//! | `subtitle` | the row's subtitle cell: the plain mode's year or runtime, and the feed-group mode's programme |
//! | `date` | the row's trailing segment, typed as a date (the feed-group mode's year gutter) |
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
//! | `selected` | no neutral field: the Hero carries the selected row's own facts, and the window's selection is list state (design D11) |
//! | `hero` (`None`) | no Hero frame |
//!
//! [`GuiEmbyHeroFrame`] → the Hero's bands:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `title` | the header's title and the detail's label: the item is its own largest unit, so no name line paints |
//! | `facts.pills` | the header's pills |
//! | `facts.rows` | the detail's labelled fact rows |
//! | `overview` | the Hero's `overview` |
//! | `art_shape` | the Hero's `art_shape` |
//! | `art` | the Hero's `art` |
//! | `cast` | the Hero's `cast` |
//! | `heart` | the Hero's `favourite`, with the item's key and its state |
//! | the header band's backdrop | no neutral field: the baked width is the window's pane width, so the Hero mints it |
//! | the Hero's list band (the plain library paints none) | `body: None` |

use std::sync::Arc;

use crate::bridge::frame::hero::{
    GuiHeroActionFrame, GuiHeroActionId, GuiHeroBodyFrame, GuiHeroDetailFrame,
    GuiHeroFavouriteFrame, GuiHeroFrame, GuiHeroHeaderFrame,
};
use crate::bridge::frame::library::collections::collections_choice;
use crate::bridge::frame::list::{
    GUI_RAIL_LETTERS, GuiChoiceEntryFrame, GuiChoiceFrame, GuiChoiceId, GuiChoiceKey,
    GuiChoiceMarkFrame, GuiLetterFrame, GuiLettersFrame, GuiListFilterFrame, GuiListFrame,
    GuiListHeaderFrame, GuiListHeadingFrame, GuiListId, GuiListNoticeFrame, GuiListNoticeKind,
    GuiListRefreshFrame, GuiListRowFrame, GuiListShape, GuiMetaKindFrame, GuiMetaSegmentFrame,
    GuiRowActionId, GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey, GuiRowRole,
    GuiServiceMarkFrame,
};
use crate::gui_core::{GuiDestinationKind, GuiHeroHeart, GuiLibraryView};

use super::super::row_thumb_frame;
use super::{GuiEmbyDetail, GuiEmbyHeroFrame, GuiEmbyList, GuiEmbyRowFrame, GuiEmbyRowKindFrame};

/// The choice id the header's view dropdown carries (design D7): the `Choose`
/// act names it, and the core resolves it to the destination's own view.
pub(in crate::bridge::frame::library) const VIEW_CHOICE_ID: &str = "view";

/// The choice id the header's collection selector carries (design D7): the
/// `Choose` act names it, and the core resolves it to the folder selection.
pub(super) const COLLECTIONS_CHOICE_ID: &str = "collections";

/// The heading key prefix of the list's letter headings (design D6): the hook
/// the plain library's headings keep today.
const HEADING_KEY: &str = "emby-letter";

/// The Hero's action ids (design D5, D7): the resolver matches these strings,
/// so the id the frame mints and the command it means cannot drift. The
/// Favourites Hero paints this same frame, so its resolver reads them too.
pub(in crate::bridge::frame::library) const HERO_PLAY: &str = "play";
pub(in crate::bridge::frame::library) const HERO_ENQUEUE: &str = "enqueue";

/// The Hero's actions, in paint order (design D5): the stable id the core
/// resolves and the label the control paints.
const HERO_ACTIONS: [(&str, &str); 2] = [(HERO_PLAY, "Play"), (HERO_ENQUEUE, "Enqueue")];

/// The word the list paints while its rows have not landed.
const LOADING_TEXT: &str = "Loading…";

/// The word the list paints while its fetch failed.
const FAILED_TEXT: &str = "Couldn’t load this library.";

/// The word the list paints while it landed holding no row.
const EMPTY_TEXT: &str = "No items";

impl GuiEmbyList {
    /// The plain Emby list's neutral frame (design D6): the active list with
    /// its header facts, its letter headings, and its one notice. `None` on
    /// the Favourites view, whose list the favourites part mints.
    #[must_use]
    pub fn list_frame(&self) -> Option<GuiListFrame> {
        if self.view == GuiLibraryView::Favourites {
            return None;
        }
        let (rows, letters) = lettered_rows(&self.rows);
        Some(GuiListFrame {
            id: GuiListId::new(format!("emby:{}:{}", self.lib_idx, self.view.key())),
            shape: GuiListShape::Flat,
            header: Box::new(list_header(self)),
            rows: Arc::from(rows),
            letters,
            notice: list_notice(self),
        })
    }
}

impl GuiEmbyDetail {
    /// The plain Emby Hero's neutral frame (design D5): the selected row's
    /// Hero, with no body band. `None` while no row is selected, and on a row
    /// the TUI's Hero gate excludes (a folder, a boxset).
    #[must_use]
    pub fn hero_frame(&self) -> Option<GuiHeroFrame> {
        self.hero.as_ref().map(emby_hero_frame)
    }
}

/// The list header's facts (design D6): the Emby mark, the collection
/// selector, the view dropdown, the All view's sort control, the refresh
/// control, and the `/` filter field, whose placeholder names the selected
/// collections.
fn list_header(list: &GuiEmbyList) -> GuiListHeaderFrame {
    GuiListHeaderFrame {
        heading: GuiListHeadingFrame::Mark(GuiServiceMarkFrame::Emby),
        sort: if list.view == GuiLibraryView::All {
            list.sort.clone()
        } else {
            None
        },
        choices: list
            .collections
            .as_ref()
            .map(|collections| collections_choice(COLLECTIONS_CHOICE_ID, collections))
            .into_iter()
            .chain(std::iter::once(view_choice(
                GuiDestinationKind::Library {
                    lib_idx: list.lib_idx,
                },
                list.view,
            )))
            .collect(),
        filter: Some(GuiListFilterFrame {
            placeholder: filter_placeholder(&list.collection_names),
            label: "Filter items".to_owned(),
        }),
        refresh: GuiListRefreshFrame::Idle,
        expand_all: false,
        collapse_all: false,
    }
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
pub(in crate::bridge::frame::library) fn view_choice(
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
fn list_notice(list: &GuiEmbyList) -> Option<GuiListNoticeFrame> {
    let (kind, text) = if list.loading {
        (GuiListNoticeKind::Loading, LOADING_TEXT)
    } else if list.failed {
        (GuiListNoticeKind::Failed, FAILED_TEXT)
    } else if list.rows.is_empty() {
        (GuiListNoticeKind::Empty, EMPTY_TEXT)
    } else {
        return None;
    };
    Some(GuiListNoticeFrame {
        kind,
        text: text.to_owned(),
    })
}

/// The list's rows in paint order (design D6): one letter heading per run of
/// rows of the same sort letter, then the rows themselves. A list whose rows
/// carry no letter paints its rows flat, with no heading and no rail.
fn lettered_rows(rows: &[GuiEmbyRowFrame]) -> (Vec<GuiListRowFrame>, Option<GuiLettersFrame>) {
    let mut built = Vec::with_capacity(rows.len());
    let mut heading: Option<char> = None;
    for row in rows {
        if let Some(letter) = row.sort_letter
            && heading != Some(letter)
        {
            heading = Some(letter);
            built.push(heading_row(letter));
        }
        built.push(item_row(row));
    }
    let letters = carries_letters(rows).then(|| rail(rows));
    (built, letters)
}

/// One letter heading: a `Heading` row that paints no press.
fn heading_row(letter: char) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(format!("{HEADING_KEY}:{letter}")),
        role: GuiRowRole::Heading,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: letter.to_string(),
            subtitle: None,
            facts: Vec::new(),
            trailing: None,
        },
        play: None,
        playing: false,
        span: None,
        art: None,
        expandable: false,
        hover_actions: no_actions(),
    }
}

/// Whether any row carries a rail letter: a name sort paints the rail, and a
/// date sort paints none.
fn carries_letters(rows: &[GuiEmbyRowFrame]) -> bool {
    rows.iter().any(|row| row.sort_letter.is_some())
}

/// The rail over the list (design D6): A to Z, each letter anchored on the
/// first row under it, so a letter with no row is disabled.
fn rail(rows: &[GuiEmbyRowFrame]) -> GuiLettersFrame {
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

/// One item row (design D6): a flat leaf that carries the shared Emby play
/// state in both modes, its gutter date as typed trailing text, and the hover
/// controls its kind offers. The Favourites list paints the same row frame, so
/// this mapping is the one both lists read.
pub(in crate::bridge::frame::library) fn item_row(row: &GuiEmbyRowFrame) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(row.id.clone()),
        role: GuiRowRole::Leaf,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: row.title.clone(),
            subtitle: row.subtitle.clone(),
            facts: Vec::new(),
            trailing: row.date.as_ref().map(|date| GuiMetaSegmentFrame {
                text: date.clone(),
                kind: GuiMetaKindFrame::Date,
            }),
        },
        play: Some(row.state.clone()),
        playing: false,
        span: None,
        art: Some(row_thumb_frame(&row.art, row.media)),
        expandable: false,
        hover_actions: GuiRowActionsFrame {
            actions: item_actions(row.kind),
            toggle: false,
        },
    }
}

/// The hover controls an Emby row offers (design D3, D7): play and enqueue on
/// every row, and shuffle on a collection row alone, whose menu carries the
/// shuffle entry.
fn item_actions(kind: GuiEmbyRowKindFrame) -> Vec<GuiRowActionId> {
    let mut actions = vec![GuiRowActionId::Play, GuiRowActionId::Enqueue];
    if kind == GuiEmbyRowKindFrame::Collection {
        actions.push(GuiRowActionId::Shuffle);
    }
    actions
}

/// The hover controls of a structural row: none, and no open control.
fn no_actions() -> GuiRowActionsFrame {
    GuiRowActionsFrame {
        actions: Vec::new(),
        toggle: false,
    }
}

/// The plain Emby Hero's bands (design D5): the item is its own largest unit,
/// so it titles the header and the detail's label, and no name line paints.
/// The Favourites Hero paints the same bands over the same frame.
pub(in crate::bridge::frame::library) fn emby_hero_frame(hero: &GuiEmbyHeroFrame) -> GuiHeroFrame {
    GuiHeroFrame {
        header: GuiHeroHeaderFrame {
            title: hero.title.clone(),
            pills: hero.facts.pills.clone(),
        },
        detail: GuiHeroDetailFrame {
            label: hero.title.clone(),
            eyebrow: None,
            name: None,
            name_episode: false,
            pills: Vec::new(),
            rows: hero.facts.rows.clone(),
        },
        art_shape: hero.art_shape,
        art: hero.art.clone(),
        overview: hero.overview.clone(),
        cast: hero.cast.clone(),
        actions: hero_actions(),
        menu: Vec::new(),
        favourite: hero.heart.as_ref().map(hero_favourite),
        backdrop: None,
        body: GuiHeroBodyFrame::None,
    }
}

/// The Hero's action row (design D5): Play, then Enqueue, in paint order.
fn hero_actions() -> Vec<GuiHeroActionFrame> {
    HERO_ACTIONS
        .iter()
        .map(|(id, label)| GuiHeroActionFrame {
            id: GuiHeroActionId::new(*id),
            label: (*label).to_owned(),
        })
        .collect()
}

/// The Hero's favourite heart (design D5): the item the toggle addresses and
/// its state, `None` while the item supports no favourite.
fn hero_favourite(heart: &GuiHeroHeart) -> GuiHeroFavouriteFrame {
    GuiHeroFavouriteFrame {
        item: GuiRowKey::new(heart.item_id.clone()),
        favourite: heart.favourite,
    }
}
