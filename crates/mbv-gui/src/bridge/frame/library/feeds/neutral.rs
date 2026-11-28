//! The Feeds destination's neutral frames (design D6 and D5 of
//! `gui-component-architecture`): the selected subscriptions' entry list as one
//! [`GuiListFrame`], and the selected entry's Hero with its entries Workspace
//! body as one [`GuiHeroFrame`]. The window paints these frames and sends a
//! `GuiListAct` or a `GuiHeroAct` back (design D7); the core resolves each act
//! to the command the destination runs today.
//!
//! The frame carries every row the projection builds. The window's filter text
//! picks the rows it paints (design D11), so the frame carries no filtered
//! subset. The Hero's body narrows the same rows to the selected entry's own
//! subscription, which is why the Hero frame reads the list it belongs to.
//!
//! ## The old per-destination frame's facts, and the neutral field each one
//! ## goes to
//!
//! [`GuiFeedsList`] → [`GuiListFrame`]:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `collections` | the header's one `GuiChoiceFrame` (id `collections`, the selector's own label as its trigger, and the All row plus every subscription with its checked flag) |
//! | `loading` | the list's one notice, `Loading` |
//! | `failed` | the notice, `Failed`, with `Couldn’t load this destination.`; the tab keeps no failure state, so the line never paints today |
//! | `platform` | the header's mark: `Feed(platform)` for the one platform the checked set shares, and `Rss` for All, a mixed set, and a generic one |
//! | `rows` | `Heading` rows under a name sort, keyed `feeds-letter:{letter}`, and flat `Leaf` rows at depth zero keyed by the encoded `(subscription url, guid)` identity |
//! | `sort` | the header's `sort` |
//! | a landed list holding no row | the notice, `Empty` with `No entries` |
//! | the selection label and its paint hook | the collection choice's trigger label; the hook is the window's paint detail |
//! | the header's Refresh control | the header's `refresh` |
//! | the view dropdown and the tree controls (Feeds paints none) | no view `GuiChoiceFrame`, no Expand all and Collapse all |
//! | the A to Z rail | the list's `letters`, present exactly while a painted row carries a letter |
//! | the list's filter text | no neutral field: it is window list state (design D11) |
//!
//! [`GuiEntryRowFrame`] → one flat `Leaf` row: the shared entry-list mapping,
//! which carries the row's title and subtitle cells, its gutter date as typed
//! trailing text, its played or resume state, its art thumb, and the hover
//! controls an entry offers. The Podcasts list paints the same mapping.
//!
//! [`GuiFeedsDetail`] → [`GuiHeroFrame`]:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `selected` | no neutral field: the Hero carries the selected entry's own facts, and the window's selection is list state (design D11) |
//! | `hero` (`None`) | no Hero frame |
//! | `playing_entry_id` | `playing` on the body row whose entry id it names: the playing Workspace row keeps its own mark |
//!
//! [`GuiFeedsHeroFrame`] → the Hero's bands:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `title` | the detail's label, and the header's title while no parent took it |
//! | `parent` | the header's title, the detail's name line, which is an episode line, and the body's row filter: the entries of the entry's own subscription |
//! | `facts.pills` | the header's pills |
//! | `facts.rows` | the detail's labelled fact rows |
//! | `art_shape` | the Hero's `art_shape`: Square for a podcast feed, Landscape otherwise |
//! | the artwork (a feed entry has no source) | `art: None`, and the Hero paints its placeholder for the shape |
//! | the overview (a feed entry carries none) | `overview: None` |
//! | the entries list band | the body's `Workspace` list: the subscription's entry rows |
//! | the action row | `Play` and `Enqueue`, as `GuiHeroActionFrame`s with stable ids |
//! | the backdrop | no neutral field can carry it: the baked width is the window's pane width, so the Hero mints it |
//! | the cast and the favourite heart | none on Feeds: empty, and `None` |
//!
//! The body's rows are the entry rows the list carries, numbered by their
//! place in the subscription's own list: `id` is the row's key, the ordinal is
//! the number cell, the title is the title cell, and the gutter date is the
//! trailing segment typed as a date. A press selects, a double-click plays, and
//! the hover offers `Play` and `Enqueue`. The Workspace band paints no thumb, so
//! a body row carries no art even where the lettered list's row does.

use std::sync::Arc;

use crate::bridge::frame::hero::{
    GuiHeroActionFrame, GuiHeroActionId, GuiHeroBodyFrame, GuiHeroDetailFrame, GuiHeroFrame,
    GuiHeroHeaderFrame,
};
use crate::bridge::frame::list::{
    GuiListFilterFrame, GuiListFrame, GuiListHeaderFrame, GuiListHeadingFrame, GuiListId,
    GuiListNoticeFrame, GuiListNoticeKind, GuiListRefreshFrame, GuiListRowFrame, GuiListShape,
    GuiServiceMarkFrame,
};

use super::super::collections::{GuiCollectionsFrame as _, collections_choice};
use super::super::entry_list::GuiEntryRowFrame;
use super::super::lettered_list_rows;
use super::{GuiFeedsDetail, GuiFeedsHeroFrame, GuiFeedsList};

/// The choice id the header's collection selector carries (design D7): the
/// `Choose` act names it, and the core resolves it to the Feeds tab's own
/// selector.
pub(super) const COLLECTIONS_CHOICE_ID: &str = "collections";

/// The heading key prefix of the list's letter headings (design D6): the hook
/// the entry list's headings keep today.
const HEADING_KEY: &str = "feeds-letter";

/// The Hero's action ids (design D5, D7): the resolver matches these strings,
/// so the id the frame mints and the command it means cannot drift.
pub(super) const HERO_PLAY: &str = "play";
pub(super) const HERO_ENQUEUE: &str = "enqueue";

/// The Hero's actions, in paint order (design D5): the stable id the core
/// resolves and the label the control paints.
const HERO_ACTIONS: [(&str, &str); 2] = [(HERO_PLAY, "Play"), (HERO_ENQUEUE, "Enqueue")];

/// The word the body list's header names (design D4): the table's accessible
/// name today.
const WORKSPACE_HEADING: &str = "Entries";

/// The word the list paints while its rows have not landed.
const LOADING_TEXT: &str = "Loading…";

/// The word the list paints while its fetch failed.
const FAILED_TEXT: &str = "Couldn’t load this destination.";

/// The word the list paints while it landed holding no row.
const EMPTY_TEXT: &str = "No entries";

impl GuiFeedsList {
    /// The Feeds list's neutral frame (design D6): the selection's entry list
    /// with its header facts, its letter headings, and its one notice.
    #[must_use]
    pub fn list_frame(&self) -> GuiListFrame {
        let (rows, letters) = lettered_list_rows(
            HEADING_KEY,
            self.rows
                .iter()
                .map(|row| (row.sort_letter, row.neutral_row())),
        );
        GuiListFrame {
            // The id carries the `library:` prefix because the list marker's
            // value is the id itself: a bare `feeds` is also the old
            // per-destination list token, which the pointer walk reads first
            // (design D8), so the two would collide until task 9.1 retires
            // those tokens.
            id: GuiListId::new("library:feeds"),
            shape: GuiListShape::Flat,
            header: Box::new(list_header(self)),
            rows: Arc::from(rows),
            letters,
            notice: list_notice(self),
        }
    }
}

impl GuiFeedsDetail {
    /// The entry Hero's neutral frame (design D5): the selected entry's Hero
    /// with its entries body, which narrows `list`'s rows to the entry's own
    /// subscription. `None` while no entry is selected, which is an empty
    /// list.
    #[must_use]
    pub fn hero_frame(&self, list: &GuiFeedsList) -> Option<GuiHeroFrame> {
        let hero = self.hero.as_ref()?;
        Some(GuiHeroFrame {
            header: GuiHeroHeaderFrame {
                title: header_title(hero),
                pills: hero.facts.pills.clone(),
            },
            detail: GuiHeroDetailFrame {
                label: hero.title.clone(),
                eyebrow: None,
                name: parent_name(hero).map(|_| hero.title.clone()),
                // A Feeds Hero's item is an entry, which paints as an episode
                // does.
                name_episode: true,
                pills: Vec::new(),
                rows: hero.facts.rows.clone(),
            },
            art_shape: hero.art_shape,
            // A feed entry has no artwork source, so the Hero paints its own
            // placeholder for the shape.
            art: None,
            overview: None,
            cast: Vec::new(),
            actions: hero_actions(),
            menu: Vec::new(),
            favourite: None,
            backdrop: None,
            body: GuiHeroBodyFrame::Workspace(hero_body(hero, list, self)),
        })
    }
}

/// The list header's facts (design D6): the Feed mark the checked set decides,
/// the subscription selector, the sort control, the refresh control, and the
/// `/` filter field, whose placeholder names the selected subscription. Feeds
/// paints no view dropdown and no tree, so it carries no tree control.
fn list_header(list: &GuiFeedsList) -> GuiListHeaderFrame {
    GuiListHeaderFrame {
        heading: GuiListHeadingFrame::Mark(mark(list)),
        sort: list.sort.clone(),
        choices: vec![collections_choice(COLLECTIONS_CHOICE_ID, &list.collections)],
        filter: Some(GuiListFilterFrame {
            placeholder: format!("Filter {}", list.collections.label()),
            label: "Filter entries".to_owned(),
        }),
        refresh: GuiListRefreshFrame::Idle,
        expand_all: false,
        collapse_all: false,
    }
}

/// The header's mark (design D6): the one Feed platform the checked
/// subscriptions share, and the generic RSS mark for All, a mixed set, and a
/// generic one.
fn mark(list: &GuiFeedsList) -> GuiServiceMarkFrame {
    match list.platform {
        Some(platform) => GuiServiceMarkFrame::Feed(platform),
        None => GuiServiceMarkFrame::Rss,
    }
}

/// The one notice the list paints (design D6): the load line while the list
/// has not landed, else the failure line, else the empty line over a landed
/// list holding no row.
fn list_notice(list: &GuiFeedsList) -> Option<GuiListNoticeFrame> {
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

/// The Hero's header title: the subscription's name when the entry belongs to
/// one, else the entry's own title — the invariant 30 header title rule.
fn header_title(hero: &GuiFeedsHeroFrame) -> String {
    parent_name(hero).map_or_else(|| hero.title.clone(), ToString::to_string)
}

/// The largest unit's name, when the entry belongs to one: `None` for an entry
/// with no subscription name.
fn parent_name(hero: &GuiFeedsHeroFrame) -> Option<&str> {
    hero.parent.as_deref().filter(|parent| !parent.is_empty())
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

/// The Hero's body band (design D5): the subscription's entry rows as one
/// Workspace list, numbered by their place in it, with the playing row marked.
/// An entry with no subscription name narrows to no row, and the band still
/// paints its header.
fn hero_body(
    hero: &GuiFeedsHeroFrame,
    list: &GuiFeedsList,
    detail: &GuiFeedsDetail,
) -> GuiListFrame {
    let parent = parent_name(hero);
    let playing = detail.playing_entry_id.as_deref();
    let rows = list
        .rows
        .iter()
        .filter(|row| parent.is_some() && row.subtitle.as_deref() == parent)
        .enumerate()
        .map(|(index, row)| body_row(index, row, playing))
        .collect::<Vec<_>>();
    GuiListFrame {
        id: body_id(parent),
        shape: GuiListShape::Flat,
        header: Box::new(GuiListHeaderFrame {
            heading: GuiListHeadingFrame::Title(WORKSPACE_HEADING.to_owned()),
            sort: None,
            choices: Vec::new(),
            filter: None,
            refresh: GuiListRefreshFrame::None,
            expand_all: false,
            collapse_all: false,
        }),
        rows: Arc::from(rows),
        letters: None,
        notice: None,
    }
}

/// The body list's identity (design D6): one instance per subscription, so the
/// window's scroll survives an entry switch within it.
fn body_id(parent: Option<&str>) -> GuiListId {
    match parent {
        Some(parent) => GuiListId::new(format!("feeds-hero:{parent}")),
        None => GuiListId::new("feeds-hero"),
    }
}

/// One entry row of the Hero's body (design D5): a leaf whose key is the
/// entry's own stable identity, whose number cell is its place in the
/// subscription's list, and whose gutter date paints the trailing cell. The
/// row that plays at the playhead keeps its own mark. The body band paints no
/// thumb, so the row carries no art, unlike the lettered list's row.
fn body_row(index: usize, row: &GuiEntryRowFrame, playing: Option<&str>) -> GuiListRowFrame {
    let mut neutral = row.neutral_row();
    neutral.cells.number = Some((index + 1).to_string());
    neutral.playing = playing == Some(row.id.as_str());
    neutral.art = None;
    neutral
}
