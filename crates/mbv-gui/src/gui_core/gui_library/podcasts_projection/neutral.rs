//! The Podcasts destination's neutral frames (design D6 and D5 of
//! `gui-component-architecture`): the selected shows' episode list as one
//! [`GuiListFrame`], and the selected episode's Hero as one [`GuiHeroFrame`].
//! The window paints these frames and sends a `GuiListAct` or a `GuiHeroAct`
//! back (design D7); the core resolves each act to the command the destination
//! runs today.
//!
//! The frame carries every row the projection builds. The window's filter text
//! picks the rows it paints (design D11), so the frame carries no filtered
//! subset.
//!
//! ## The old per-destination frame's facts, and the neutral field each one
//! ## goes to
//!
//! [`GuiPodcastsList`] → [`GuiListFrame`]:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `lib_idx` | the list's `GuiListId`, `podcasts:{lib_idx}`; the index itself is the core's |
//! | `collections` | the header's one `GuiChoiceFrame` (id `collections`, the selector's own label as its trigger, and the All row plus every show with its checked flag) |
//! | `loading` | the list's one notice, `Loading` |
//! | `failed` | the notice, `Failed`, with `Couldn’t load this library.` |
//! | `rows` | `Heading` rows under a name sort, keyed `podcasts-letter:{letter}`, and flat `Leaf` rows at depth zero keyed by the encoded `(library_item_id, episode_id)` identity |
//! | `sort` | the header's `sort` |
//! | the List layout | the header's `layout` |
//! | the destination's Fact columns (design D8) | the header's `columns`: `Date, Duration, Description` |
//! | a landed list holding no row | the notice, `Empty` with `No episodes` |
//! | the header's Audiobookshelf mark | the header's `Mark(Audiobookshelf)` heading |
//! | the selection label and its paint hook | the collection choice's trigger label; the hook is the window's paint detail |
//! | the header's Refresh control | the header's `refresh` |
//! | the view dropdown and the tree controls (Podcasts paints none) | no view `GuiChoiceFrame`, no Expand all and Collapse all |
//! | the A to Z rail | the list's `letters`, present exactly while a painted row carries a letter |
//! | the list's filter text | no neutral field: it is window list state (design D11) |
//!
//! [`GuiEntryRowFrame`] → one flat `Leaf` row: the shared entry-list mapping,
//! which carries the row's title and subtitle cells — the show's name stays
//! under the title — its facts in the `Date, Duration, Description` Fact
//! columns, its description line, its played or resume state, its art thumb,
//! and the hover controls an entry offers. The Feeds list paints the same
//! mapping over its own columns.
//!
//! [`GuiPodcastsDetail`] → [`GuiHeroFrame`]:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `selected` | the list frame's `selected` key, which the window fills the picked row from; the Hero carries the selected episode's own facts |
//! | `hero` (`None`) | no Hero frame |
//!
//! [`GuiPodcastsHeroFrame`] → the Hero's bands:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `title` | the Hero's `title`: the episode's own name; no title is a link |
//! | `parent` | the meta line's first entry, the show's name, when the episode belongs to one |
//! | `facts.pills` | the meta line's remaining entries, in their old order |
//! | `facts.rows` | the Hero's labelled fact rows |
//! | `overview` | the Hero's `overview` |
//! | `art_shape` | the Hero's `art_shape`, the episode policy's Square |
//! | `art` | the Hero's `art`, the parent show's cover |
//! | the action row | `Play` and `Enqueue`, as `GuiHeroActionFrame`s with stable ids |
//! | the backdrop | no neutral field can carry it: the baked width is the window's pane width, so the Hero mints it |
//! | the cast, the favourite heart, and the body band | none on Podcasts: empty, `None`, and `None` |

use std::sync::Arc;

use crate::bridge::frame::hero::{
    GuiHeroActionFrame, GuiHeroBodyFrame, GuiHeroFactsFrame, GuiHeroFrame, GuiHeroMetaFrame,
};
use crate::bridge::frame::list::{
    GuiFactColumn, GuiListFilterFrame, GuiListFrame, GuiListHeaderFrame, GuiListId,
    GuiListNoticeFrame, GuiListRefreshFrame, GuiListShape, GuiRowKey, GuiServiceMarkFrame,
};
use crate::gui_core::gui_library::list_layout::{GuiLayoutList, list_layout};
use crate::gui_core::gui_library::list_notice::{NoticeTexts, list_notice as notice};
use crate::gui_core::gui_library::neutral_common::heading_mark;
use crate::gui_core::gui_library::neutral_common::hero_actions as actions_of;
use crate::gui_core::gui_library::neutral_common::{meta_entries, meta_entry};

use crate::bridge::frame::library::{GuiArtShapeFrame, GuiLibrarySection, lettered_list_rows};
use crate::gui_core::{GuiCore, GuiListLayout, GuiPodcastsHero, GuiPodcastsProjection};

use super::super::entry_list::neutral_row;
use crate::bridge::frame::library::collections::{GuiCollectionsFrame as _, collections_choice};

/// The choice id the header's collection selector carries (design D7): the
/// `Choose` act names it, and the core resolves it to the Podcasts library's
/// own selector.
pub(super) const COLLECTIONS_CHOICE_ID: &str = "collections";

/// The heading key prefix of the list's letter headings (design D6): the hook
/// the episode list's headings keep today.
const HEADING_KEY: &str = "podcasts-letter";

/// The Fact columns the Podcasts list names (design D8), in priority order: the
/// publish date, the episode's duration (the time left while it resumes), and
/// the description. The show's name stays under the title, not in a column.
const PODCAST_COLUMNS: [GuiFactColumn; 3] = [
    GuiFactColumn::Date,
    GuiFactColumn::Duration,
    GuiFactColumn::Description,
];

/// The Hero's action ids (design D5, D7): the resolver matches these strings,
/// so the id the frame mints and the command it means cannot drift.
pub(super) const HERO_PLAY: &str = "play";
pub(super) const HERO_ENQUEUE: &str = "enqueue";

/// The Hero's actions, in paint order (design D5): the stable id the core
/// resolves and the label the control paints.
const HERO_ACTIONS: [(&str, &str); 2] = [(HERO_PLAY, "Play"), (HERO_ENQUEUE, "Enqueue")];

/// The word the list paints while its rows have not landed.
const LOADING_TEXT: &str = "Loading…";

/// The word the list paints while its fetch failed.
const FAILED_TEXT: &str = "Couldn’t load this library.";

/// The word the list paints while it landed holding no row.
const EMPTY_TEXT: &str = "No episodes";

const TEXTS: NoticeTexts = NoticeTexts {
    loading: LOADING_TEXT,
    failed: FAILED_TEXT,
    empty: EMPTY_TEXT,
};

/// The Podcasts destination's section frames (design D6, D5): the selection's
/// episode list, the selected episode's Hero, and the Status bar's location
/// segments. The section's chrome is the Library's, not one destination's, so
/// the caller fills it.
pub(in crate::gui_core::gui_library) fn section(
    core: &mut GuiCore,
    lib_idx: usize,
    label: Option<&str>,
) -> GuiLibrarySection {
    let projection: GuiPodcastsProjection = core.gui_podcasts_projection(lib_idx);
    let layout = list_layout(&core.app, &core.gui, GuiLayoutList::Podcasts(lib_idx));
    GuiLibrarySection {
        list: list_frame(lib_idx, &projection, layout, label),
        hero: projection.hero.as_ref().map(hero_frame),
        tabs: Vec::new(),
        current_tab: None,
        home_active: false,
        location: location(&projection, label),
    }
}

/// The Podcasts list's neutral frame (design D6): the selection's episode list
/// with its header facts, its letter headings, and its one notice.
fn list_frame(
    lib_idx: usize,
    projection: &GuiPodcastsProjection,
    layout: Option<GuiListLayout>,
    label: Option<&str>,
) -> GuiListFrame {
    let (rows, letters) = lettered_list_rows(
        HEADING_KEY,
        projection
            .rows
            .iter()
            .map(|row| (row.sort_letter, neutral_row(row, &PODCAST_COLUMNS))),
    );
    GuiListFrame {
        id: GuiListId::new(format!("podcasts:{lib_idx}")),
        shape: GuiListShape::Flat,
        selected: projection.selected.as_deref().map(GuiRowKey::new),
        header: Box::new(list_header(
            &projection.collections,
            projection.sort.as_ref(),
            layout,
            label,
        )),
        rows: Arc::from(rows),
        letters,
        notice: list_notice(projection),
    }
}

/// The Status bar's location segments (design D10): the destination's tab
/// label, the checked show names, and the selected episode's title.
fn location(projection: &GuiPodcastsProjection, label: Option<&str>) -> Vec<String> {
    let mut segments = Vec::new();
    segments.extend(label.map(ToOwned::to_owned));
    segments.extend(projection.collections.selected_names());
    let selected = projection.selected.as_deref();
    if let Some(title) = selected
        .and_then(|selected| projection.rows.iter().find(|row| row.id == selected))
        .map(|row| row.title.clone())
    {
        segments.push(title);
    }
    segments
}

/// The list header's facts (design D6): the Audiobookshelf mark, the show
/// selector, the sort control, the refresh control, and the `/` filter field,
/// whose placeholder names the selected show. Podcasts paints no view dropdown
/// and no tree, so it carries no tree control.
fn list_header(
    collections: &crate::gui_core::GuiCollections,
    sort: Option<&crate::gui_core::GuiListSortFrame>,
    layout: Option<GuiListLayout>,
    label: Option<&str>,
) -> GuiListHeaderFrame {
    GuiListHeaderFrame {
        heading: heading_mark(GuiServiceMarkFrame::Audiobookshelf, label),
        sort: sort.cloned(),
        layout,
        columns: PODCAST_COLUMNS.to_vec(),
        choices: vec![collections_choice(COLLECTIONS_CHOICE_ID, collections)],
        filter: Some(GuiListFilterFrame {
            placeholder: format!("Filter {}", collections.label()),
            label: "Filter episodes".to_owned(),
        }),
        refresh: GuiListRefreshFrame::Idle,
        expand_all: false,
        collapse_all: false,
    }
}

/// The one notice the list paints (design D6): the load line while the list
/// has not landed, else the failure line, else the empty line over a landed
/// list holding no row.
fn list_notice(list: &GuiPodcastsProjection) -> Option<GuiListNoticeFrame> {
    notice(list.loading, list.failed, list.rows.is_empty(), &TEXTS)
}

/// The episode Hero's neutral frame (design D3, D5): the episode's own name as
/// the title, its meta line, and its labelled rows. Podcasts paints no list
/// band.
fn hero_frame(hero: &GuiPodcastsHero) -> GuiHeroFrame {
    GuiHeroFrame {
        // The picked episode's own name titles the Hero (design D3).
        title: hero.title.clone(),
        // The Podcasts Hero is already at the episode's place.
        title_link: false,
        meta: hero_meta(hero),
        rows: GuiHeroFactsFrame::from(&hero.facts).rows,
        art_shape: GuiArtShapeFrame::from(hero.art_shape),
        art: hero.art.as_ref().map(crate::art::GuiArtRef::from),
        overview: hero.overview.clone(),
        // No Podcasts item carries a cast (design D6).
        cast: Vec::new(),
        actions: hero_actions(),
        menu: Vec::new(),
        favourite: None,
        body: GuiHeroBodyFrame::None,
    }
}

/// The Hero's meta line (design D3, D6): the show's name first when the
/// episode belongs to one, then the episode's own short facts in their old
/// order.
fn hero_meta(hero: &GuiPodcastsHero) -> Vec<GuiHeroMetaFrame> {
    let mut meta = parent_name(hero).map_or_else(Vec::new, |parent| vec![meta_entry(parent)]);
    meta.extend(meta_entries(GuiHeroFactsFrame::from(&hero.facts).pills));
    meta
}

/// The largest unit's name, when the episode belongs to one: `None` for an
/// episode with no show name.
fn parent_name(hero: &GuiPodcastsHero) -> Option<&str> {
    hero.parent.as_deref().filter(|parent| !parent.is_empty())
}

/// The Hero's action row (design D5): Play, then Enqueue, in paint order.
fn hero_actions() -> Vec<GuiHeroActionFrame> {
    actions_of(&HERO_ACTIONS)
}

#[cfg(test)]
mod tests;
