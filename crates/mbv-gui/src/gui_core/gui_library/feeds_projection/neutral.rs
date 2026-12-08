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
//! | the List layout | the header's `layout`, present on the entry list and on no Hero body |
//! | the destination's Fact columns (design D8) | the header's `columns`: `Date, Duration` on the entry list, none on a Hero body |
//! | a landed list holding no row | the notice, `Empty` with `No entries` |
//! | the selection label and its paint hook | the collection choice's trigger label; the hook is the window's paint detail |
//! | the header's Refresh control | the header's `refresh` |
//! | the view dropdown and the tree controls (Feeds paints none) | no view `GuiChoiceFrame`, no Expand all and Collapse all |
//! | the A to Z rail | the list's `letters`, present exactly while a painted row carries a letter |
//! | the list's filter text | no neutral field: it is window list state (design D11) |
//!
//! [`GuiEntryRowFrame`] → one flat `Leaf` row: the shared entry-list mapping,
//! which carries the row's title and subtitle cells — the subscription's name
//! stays under the title — its facts in the `Date, Duration` Fact columns, its
//! played or resume state, its art thumb, and the hover controls an entry
//! offers. The Podcasts list paints the same mapping over its own columns.
//!
//! [`GuiFeedsDetail`] → [`GuiHeroFrame`]:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `selected` | the list frame's `selected` key, which the window fills the picked row from; the Hero carries the selected entry's own facts |
//! | `hero` (`None`) | no Hero frame |
//! | `playing_entry_id` | `playing` on the body row whose entry id it names: the playing Workspace row keeps its own mark |
//!
//! [`GuiFeedsHeroFrame`] → the Hero's bands:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `title` | the Hero's `title`: the entry's own name; no title is a link |
//! | `parent` | the meta line's first entry, the feed's name, when the entry belongs to one, and the body's row filter: the entries of the entry's own subscription |
//! | `facts.pills` | the meta line's remaining entries, in their old order |
//! | `facts.rows` | the Hero's labelled fact rows |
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
//! trailing segment typed as a date. The body is no main list, so its header
//! names no Fact column and its rows keep the date in that trailing cell. A
//! press selects, a double-click plays, and the hover offers `Play` and
//! `Enqueue`. The Workspace band paints no thumb, so a body row carries no art
//! even where the lettered list's row does.

use std::sync::Arc;

use crate::bridge::frame::hero::{
    GuiHeroActionFrame, GuiHeroBodyFrame, GuiHeroFactsFrame, GuiHeroFrame, GuiHeroMetaFrame,
};
use crate::bridge::frame::list::{
    GuiFactColumn, GuiListFilterFrame, GuiListFrame, GuiListHeaderFrame, GuiListHeadingFrame,
    GuiListId, GuiListNoticeFrame, GuiListRefreshFrame, GuiListRowFrame, GuiListShape,
    GuiMetaKindFrame, GuiMetaSegmentFrame, GuiRowKey, GuiServiceMarkFrame,
};
use crate::gui_core::gui_library::list_layout::{GuiLayoutList, list_layout, offered_layout};
use crate::gui_core::gui_library::list_notice::{NoticeTexts, list_notice as notice};
use crate::gui_core::gui_library::neutral_common::hero_actions as actions_of;
use crate::gui_core::gui_library::neutral_common::{meta_entries, meta_entry};

use crate::bridge::frame::library::{GuiArtShapeFrame, GuiLibrarySection, lettered_list_rows};
use crate::gui_core::{GuiCore, GuiEntryRow, GuiFeedsHero, GuiFeedsProjection, GuiListLayout};

use super::super::entry_list::neutral_row;
use crate::bridge::frame::library::collections::{GuiCollectionsFrame as _, collections_choice};

/// The choice id the header's collection selector carries (design D7): the
/// `Choose` act names it, and the core resolves it to the Feeds tab's own
/// selector.
pub(super) const COLLECTIONS_CHOICE_ID: &str = "collections";

/// The heading key prefix of the list's letter headings (design D6): the hook
/// the entry list's headings keep today.
const HEADING_KEY: &str = "feeds-letter";

/// The Fact columns the Feeds list names (design D8), in priority order: the
/// publish date and the entry's total duration. The subscription's name stays
/// under the title, not in a column.
const ENTRY_COLUMNS: [GuiFactColumn; 2] = [GuiFactColumn::Date, GuiFactColumn::Duration];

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

const TEXTS: NoticeTexts = NoticeTexts {
    loading: LOADING_TEXT,
    failed: FAILED_TEXT,
    empty: EMPTY_TEXT,
};

/// The Feeds destination's section frames (design D6, D5): the selection's
/// entry list, the selected entry's Hero with its entries body, and the Status
/// bar's location segments. The section's chrome is the Library's, not one
/// destination's, so the caller fills it.
pub(in crate::gui_core::gui_library) fn section(
    core: &mut GuiCore,
    label: Option<&str>,
) -> GuiLibrarySection {
    let projection = core.gui_feeds_projection();
    let list = list_frame(
        &projection,
        list_layout(&core.app, &core.gui, GuiLayoutList::Feeds),
    );
    GuiLibrarySection {
        hero: hero_frame(&projection),
        location: location(&projection, label),
        list,
        tabs: Vec::new(),
        current_tab: None,
        home_active: false,
    }
}

/// The entry Hero's neutral frame (design D3, D5): the entry's own name as the
/// title, its meta line, its labelled rows, and its entries body, which narrows
/// the projection's rows to the entry's own subscription. `None` while no entry
/// is selected, which is an empty list.
fn hero_frame(projection: &GuiFeedsProjection) -> Option<GuiHeroFrame> {
    {
        let hero = projection.list.hero.as_ref()?;
        Some(GuiHeroFrame {
            // The picked entry's own name titles the Hero (design D3).
            title: hero.title.clone(),
            // The Feeds Hero is already at the entry's place.
            title_link: false,
            meta: hero_meta(hero),
            rows: GuiHeroFactsFrame::from(&hero.facts).rows,
            art_shape: GuiArtShapeFrame::from(hero.art_shape),
            // A feed entry has no artwork source, so the Hero paints its own
            // placeholder for the shape.
            art: None,
            overview: None,
            // No Feeds item carries a cast (design D6).
            cast: Vec::new(),
            actions: hero_actions(),
            menu: Vec::new(),
            favourite: None,
            body: GuiHeroBodyFrame::Workspace(hero_body(hero, projection)),
        })
    }
}

/// The Hero's meta line (design D3, D6): the feed's name first when the entry
/// belongs to one, then the entry's own short facts in their old order.
fn hero_meta(hero: &GuiFeedsHero) -> Vec<GuiHeroMetaFrame> {
    let mut meta = parent_name(hero).map_or_else(Vec::new, |parent| vec![meta_entry(parent)]);
    meta.extend(meta_entries(GuiHeroFactsFrame::from(&hero.facts).pills));
    meta
}

/// The Feeds list's neutral frame (design D6): the selection's entry list with
/// its header facts, its letter headings, and its one notice.
fn list_frame(projection: &GuiFeedsProjection, layout: Option<GuiListLayout>) -> GuiListFrame {
    let (rows, letters) = lettered_list_rows(
        HEADING_KEY,
        projection
            .list
            .rows
            .iter()
            .map(|row| (row.sort_letter, neutral_row(row, &ENTRY_COLUMNS))),
    );
    GuiListFrame {
        // The id carries the `library:` prefix because the list marker's value
        // is the id itself: a bare `feeds` collides with the Emby feed
        // destination's own token space.
        id: GuiListId::new("library:feeds"),
        shape: GuiListShape::Flat,
        selected: projection.list.selected.as_deref().map(GuiRowKey::new),
        header: Box::new(list_header(projection, layout)),
        rows: Arc::from(rows),
        letters,
        notice: list_notice(projection),
    }
}

/// The Status bar's location segments (design D10): the destination's tab
/// label, the checked subscription names, and the selected entry's title.
fn location(projection: &GuiFeedsProjection, label: Option<&str>) -> Vec<String> {
    let mut segments = Vec::new();
    segments.extend(label.map(ToOwned::to_owned));
    segments.extend(projection.list.collections.selected_names());
    let selected = projection.list.selected.as_deref();
    if let Some(title) = selected
        .and_then(|selected| projection.list.rows.iter().find(|row| row.id == selected))
        .map(|row| row.title.clone())
    {
        segments.push(title);
    }
    segments
}

/// The list header's facts (design D6): the Feed mark the checked set decides,
/// the subscription selector, the sort control, the refresh control, and the
/// `/` filter field, whose placeholder names the selected subscription. Feeds
/// paints no view dropdown and no tree, so it carries no tree control.
fn list_header(list: &GuiFeedsProjection, layout: Option<GuiListLayout>) -> GuiListHeaderFrame {
    GuiListHeaderFrame {
        heading: GuiListHeadingFrame::Mark {
            mark: mark(list),
            name: None,
        },
        sort: list.list.sort.clone(),
        layout,
        columns: ENTRY_COLUMNS.to_vec(),
        choices: vec![collections_choice(
            COLLECTIONS_CHOICE_ID,
            &list.list.collections,
        )],
        filter: Some(GuiListFilterFrame {
            placeholder: format!("Filter {}", list.list.collections.label()),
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
fn mark(list: &GuiFeedsProjection) -> GuiServiceMarkFrame {
    match list.platform {
        Some(platform) => GuiServiceMarkFrame::Feed(platform),
        None => GuiServiceMarkFrame::Rss,
    }
}

/// The one notice the list paints (design D6): the load line while the list
/// has not landed, else the failure line, else the empty line over a landed
/// list holding no row.
fn list_notice(list: &GuiFeedsProjection) -> Option<GuiListNoticeFrame> {
    notice(
        list.list.loading,
        list.list.failed,
        list.list.rows.is_empty(),
        &TEXTS,
    )
}

/// The largest unit's name, when the entry belongs to one: `None` for an entry
/// with no subscription name.
fn parent_name(hero: &GuiFeedsHero) -> Option<&str> {
    hero.parent.as_deref().filter(|parent| !parent.is_empty())
}

/// The Hero's action row (design D5): Play, then Enqueue, in paint order.
fn hero_actions() -> Vec<GuiHeroActionFrame> {
    actions_of(&HERO_ACTIONS)
}

/// The Hero's body band (design D5): the subscription's entry rows as one
/// Workspace list, numbered by their place in it, with the playing row marked.
/// An entry with no subscription name narrows to no row, and the band still
/// paints its header.
fn hero_body(hero: &GuiFeedsHero, projection: &GuiFeedsProjection) -> GuiListFrame {
    let parent = parent_name(hero);
    let playing = projection.playing_entry_id.as_deref();
    let rows = projection
        .list
        .rows
        .iter()
        .filter(|row| parent.is_some() && row.subtitle.as_deref() == parent)
        .enumerate()
        .map(|(index, row)| body_row(index, row, playing))
        .collect::<Vec<_>>();
    GuiListFrame {
        id: body_id(parent),
        shape: GuiListShape::Flat,
        // A Hero body paints no pick: the rows it marks are the ones the
        // playhead plays.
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
/// subscription's list, and whose gutter date paints the trailing cell — the
/// body is no main list, so it carries no Fact column and keeps its date in
/// the trailing text. The row that plays at the playhead keeps its own mark.
/// The body band paints no thumb, so the row carries no art, unlike the
/// lettered list's row.
fn body_row(index: usize, row: &GuiEntryRow, playing: Option<&str>) -> GuiListRowFrame {
    let mut neutral = neutral_row(row, &[]);
    neutral.cells.number = Some((index + 1).to_string());
    neutral.cells.trailing = row.date.as_ref().map(|date| GuiMetaSegmentFrame {
        text: date.clone(),
        kind: GuiMetaKindFrame::Date,
    });
    neutral.playing = playing == Some(row.id.as_str());
    neutral.art = None;
    neutral
}

#[cfg(test)]
mod tests;
