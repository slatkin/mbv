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
//! | a landed list holding no row | the notice, `Empty` with `No episodes` |
//! | the header's Audiobookshelf mark | the header's `Mark(Audiobookshelf)` heading |
//! | the selection label and its paint hook | the collection choice's trigger label; the hook is the window's paint detail |
//! | the header's Refresh control | the header's `refresh` |
//! | the view dropdown and the tree controls (Podcasts paints none) | no view `GuiChoiceFrame`, no Expand all and Collapse all |
//! | the A to Z rail | the list's `letters`, present exactly while a painted row carries a letter |
//! | the list's filter text | no neutral field: it is window list state (design D11) |
//!
//! [`GuiEntryRowFrame`] → one flat `Leaf` row: the shared entry-list mapping,
//! which carries the row's title and subtitle cells, its gutter date as typed
//! trailing text, its played or resume state, its art thumb, and the hover
//! controls an entry offers. The Feeds list paints the same mapping.
//!
//! [`GuiPodcastsDetail`] → [`GuiHeroFrame`]:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `selected` | no neutral field: the Hero carries the selected episode's own facts, and the window's selection is list state (design D11) |
//! | `hero` (`None`) | no Hero frame |
//!
//! [`GuiPodcastsHeroFrame`] → the Hero's bands:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `title` | the detail's label, and the header's title while no parent took it |
//! | `parent` | the header's title, and the detail's name line, which is an episode line |
//! | `facts.pills` | the header's pills |
//! | `facts.rows` | the detail's labelled fact rows |
//! | `overview` | the Hero's `overview` |
//! | `art_shape` | the Hero's `art_shape`, the episode policy's Square |
//! | `art` | the Hero's `art`, the parent show's cover |
//! | the action row | `Play` and `Enqueue`, as `GuiHeroActionFrame`s with stable ids |
//! | the backdrop | no neutral field can carry it: the baked width is the window's pane width, so the Hero mints it |
//! | the cast, the favourite heart, and the body band | none on Podcasts: empty, `None`, and `None` |

use std::sync::Arc;

use crate::bridge::frame::hero::{
    GuiHeroActionFrame, GuiHeroActionId, GuiHeroBodyFrame, GuiHeroDetailFrame, GuiHeroFactsFrame,
    GuiHeroFrame, GuiHeroHeaderFrame,
};
use crate::bridge::frame::list::{
    GuiListFilterFrame, GuiListFrame, GuiListHeaderFrame, GuiListHeadingFrame, GuiListId,
    GuiListNoticeFrame, GuiListNoticeKind, GuiListRefreshFrame, GuiListShape, GuiServiceMarkFrame,
};

use crate::bridge::frame::library::{GuiArtShapeFrame, GuiLibrarySection, lettered_list_rows};
use crate::gui_core::{GuiCore, GuiPodcastsHero, GuiPodcastsProjection};

use super::super::entry_list::neutral_row;
use crate::bridge::frame::library::collections::{GuiCollectionsFrame as _, collections_choice};

/// The choice id the header's collection selector carries (design D7): the
/// `Choose` act names it, and the core resolves it to the Podcasts library's
/// own selector.
pub(super) const COLLECTIONS_CHOICE_ID: &str = "collections";

/// The heading key prefix of the list's letter headings (design D6): the hook
/// the episode list's headings keep today.
const HEADING_KEY: &str = "podcasts-letter";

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
    GuiLibrarySection {
        list: list_frame(lib_idx, &projection),
        hero: projection.hero.as_ref().map(hero_frame),
        tabs: Vec::new(),
        current_tab: None,
        home_active: false,
        location: location(&projection, label),
    }
}

/// The Podcasts list's neutral frame (design D6): the selection's episode list
/// with its header facts, its letter headings, and its one notice.
fn list_frame(lib_idx: usize, projection: &GuiPodcastsProjection) -> GuiListFrame {
    let (rows, letters) = lettered_list_rows(
        HEADING_KEY,
        projection
            .rows
            .iter()
            .map(|row| (row.sort_letter, neutral_row(row))),
    );
    GuiListFrame {
        id: GuiListId::new(format!("podcasts:{lib_idx}")),
        shape: GuiListShape::Flat,
        header: Box::new(list_header(
            &projection.collections,
            projection.sort.as_ref(),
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
) -> GuiListHeaderFrame {
    GuiListHeaderFrame {
        heading: GuiListHeadingFrame::Mark(GuiServiceMarkFrame::Audiobookshelf),
        sort: sort.cloned(),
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

/// The episode Hero's bands (design D5): the parent show titles the header and
/// the episode's own name paints in the detail's name line, one step smaller.
fn hero_frame(hero: &GuiPodcastsHero) -> GuiHeroFrame {
    let parent = hero.parent.as_deref().filter(|parent| !parent.is_empty());
    GuiHeroFrame {
        header: GuiHeroHeaderFrame {
            title: parent.map_or_else(|| hero.title.clone(), ToString::to_string),
            pills: GuiHeroFactsFrame::from(&hero.facts).pills,
        },
        detail: GuiHeroDetailFrame {
            label: hero.title.clone(),
            eyebrow: None,
            name: parent.map(|_| hero.title.clone()),
            // A Podcasts Hero's item is an episode, whose name line paints one
            // step smaller than a show's.
            name_episode: true,
            pills: Vec::new(),
            rows: GuiHeroFactsFrame::from(&hero.facts).rows,
        },
        art_shape: GuiArtShapeFrame::from(hero.art_shape),
        art: hero.art.as_ref().map(crate::art::GuiArtRef::from),
        overview: hero.overview.clone(),
        cast: Vec::new(),
        actions: hero_actions(),
        menu: Vec::new(),
        favourite: None,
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

#[cfg(test)]
mod tests;
