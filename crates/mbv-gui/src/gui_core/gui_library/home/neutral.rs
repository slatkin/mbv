//! The Home destination's neutral frames (design D6 and D5 of
//! `gui-component-architecture`): the flat list's two sections as one
//! [`GuiListFrame`], the selected row's Hero as one [`GuiHeroFrame`], and the
//! Status bar's location line. The window paints these frames and sends a
//! `GuiListAct` or a `GuiHeroAct` back (design D7); this module resolves each
//! act to the command the destination runs today.
//!
//! ## The projection's facts, and the neutral field each one goes to
//!
//! [`GuiHomeProjection`] → [`GuiListFrame`]:
//!
//! | projection fact | neutral field |
//! | --- | --- |
//! | `loading` | the list's one notice, `Loading` |
//! | `rows` (`Heading { text }`) | a `Heading` row, keyed `home-heading:{text}`, with the section's name as its title cell |
//! | `rows` (`Spacer`) | a `Spacer` row, keyed by the heading it precedes: the gap between two sections, with no cell, no press, and no art |
//! | `rows` (`Item`) | a flat `Leaf` row at depth zero |
//! | a landed list holding no row | the notice, `Empty` with `Nothing to play` |
//! | the list's title | the header's `Mark(Home)` heading, the route mark the other destinations' Service marks sit beside |
//! | the header's Fact column (gui-library-first-layout design D8) | the header's `columns`: `Trailing` alone |
//! | the header's Refresh control | the header's `refresh` |
//! | the list's filter text | no neutral field: it is window list state (design D11) |
//! | the A to Z rail (Home paints none) | `letters: None` |
//!
//! [`GuiHomeItemRow`] → one `Leaf` row:
//!
//! | projection fact | neutral field |
//! | --- | --- |
//! | `id` | the row's key, `GuiHomeRowId::row_key` (`home-continue:{item_id}` / `home-recent:{provider}:{value}`) |
//! | `title` | the row's title cell |
//! | `subtitle` | the row's subtitle cell |
//! | `trailing` | the `Trailing` column's cell, typed by the row's section: `Time` on a `Continue` watching row (the time left), `Date` on a `Recently added` row; `None` while the row carries no text |
//! | `description` | the row's `description`, which the Large layout paints under the title |
//! | `kind` | the hover controls: `Play` and `Enqueue` on every row, and `Shuffle` on a `Collection` row alone |
//! | `state` | the row's `play` state, with the Continue Watching resume progress |
//! | `art` | the row's `art` thumb, with the image's fit and its loading state |
//! | `media` | the thumb frame's media kind, which the thumb paints in place of a missing image |
//! | the playing row (Home paints none) | `playing: false` |
//!
//! [`GuiHomeHero`] → the Hero's bands:
//!
//! | projection fact | neutral field |
//! | --- | --- |
//! | `title` | the Hero's title: the item's own name (design D3) |
//! | `parent` | the meta line's first entry: the larger unit's name |
//! | `facts.pills` | the meta entries after the larger unit's name, in their old order |
//! | `facts.rows` | the Hero's labelled fact rows |
//! | `overview` | the Hero's `overview` |
//! | `art_shape` | the Hero's `art_shape` |
//! | `art` | the Hero's `art` |
//! | `cast` | the Hero's `cast`: each member's name and role (design D6; user request 2026-12-08) |
//! | `heart` | the Hero's `favourite`, with the item's key and its state |
//! | `library_target` | `place` on the larger unit's meta entry: a press sends `GuiHeroAct::Title`, which the core resolves to the item's library navigation. The title links there instead while the item has no larger unit |
//! | the header band's backdrop | no neutral field: the baked width is the window's pane width, so the Hero mints it |
//! | the Hero's list band (Home paints none) | `body: None` |
//!
//! The location line is `Home`, then the Hero's title (design D10, D12).

use std::sync::Arc;

use crate::bridge::frame::hero::{
    GuiHeroActionFrame, GuiHeroBodyFrame, GuiHeroFactsFrame, GuiHeroFavouriteFrame, GuiHeroFrame,
    GuiHeroMetaFrame, GuiHeroPillFrame,
};
use crate::bridge::frame::library::{
    GuiArtShapeFrame, GuiLibrarySection, GuiRowArtFrame, GuiRowMediaKindFrame, row_thumb_frame,
};
use crate::bridge::frame::list::{
    GuiFactColumn, GuiHomeRowStateFrame, GuiListFilterFrame, GuiListFrame, GuiListHeaderFrame,
    GuiListHeadingFrame, GuiListId, GuiListNoticeFrame, GuiListNoticeKind, GuiListRefreshFrame,
    GuiListRowFrame, GuiListShape, GuiMetaKindFrame, GuiMetaSegmentFrame, GuiRowActionId,
    GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey, GuiRowRole, GuiServiceMarkFrame,
};
use crate::gui_core::gui_library::list_layout::{GuiLayoutList, list_layout};
use crate::gui_core::gui_library::neutral_common::hero_actions as actions_of;
use crate::gui_core::{
    GuiCore, GuiHomeHero, GuiHomeItemRow, GuiHomeProjection, GuiHomeRow, GuiHomeRowKind,
    GuiListLayout,
};

/// The Hero's action ids (design D5, D7): the resolver matches these strings,
/// so the id the frame mints and the command it means cannot drift.
pub(super) const HERO_PLAY: &str = "play";
pub(super) const HERO_ENQUEUE: &str = "enqueue";

/// The Hero's actions, in paint order (design D5): the stable id the core
/// resolves and the label the control paints.
const HERO_ACTIONS: [(&str, &str); 2] = [(HERO_PLAY, "Play"), (HERO_ENQUEUE, "Enqueue")];

/// The word the list's header names (design D5): Home's text title, which the
/// tab bar does not name in its own words.
const LIST_HEADING: &str = "Home";

/// The word the list paints while its rows have not landed.
const LOADING_TEXT: &str = "Loading…";

/// The word the list paints while it landed holding no row.
const EMPTY_TEXT: &str = "Nothing to play";

/// The Fact column Home names (gui-library-first-layout design D8): the row's
/// trailing text, which is the time left on a `Continue watching` row and the
/// date on a `Recently added` one.
const COLUMNS: [GuiFactColumn; 1] = [GuiFactColumn::Trailing];

/// The Home destination's section frames (design D6, D5): the list, the
/// selected row's Hero, and the Status bar's location segments.
pub(in crate::gui_core::gui_library) fn section(core: &mut GuiCore) -> GuiLibrarySection {
    let projection = core.gui_home_projection();
    let layout = list_layout(&core.app, &core.gui, GuiLayoutList::Home);
    GuiLibrarySection {
        list: list_frame(&projection, layout),
        hero: hero_frame(&projection),
        // The section's chrome (the tabs, the current tab, and the Home fact)
        // is the Library's, not one destination's, so the caller fills it.
        tabs: Vec::new(),
        current_tab: None,
        home_active: true,
        location: location(&projection),
    }
}

/// The Home list's neutral frame (design D6): the two sections' heading
/// rows, the gap between them, and the item rows, with the list's one
/// notice.
fn list_frame(projection: &GuiHomeProjection, layout: Option<GuiListLayout>) -> GuiListFrame {
    GuiListFrame {
        id: GuiListId::new("library:home"),
        shape: GuiListShape::Flat,
        selected: projection
            .selected
            .as_ref()
            .map(|row| GuiRowKey::new(row.row_key())),
        header: Box::new(GuiListHeaderFrame {
            heading: GuiListHeadingFrame::Mark {
                mark: GuiServiceMarkFrame::Home,
                name: None,
            },
            sort: None,
            layout,
            columns: COLUMNS.to_vec(),
            choices: Vec::new(),
            filter: Some(GuiListFilterFrame {
                placeholder: "Filter home".to_owned(),
                label: "Filter home".to_owned(),
            }),
            refresh: GuiListRefreshFrame::Idle,
            expand_all: false,
            collapse_all: false,
        }),
        rows: Arc::from(home_rows(&projection.rows)),
        letters: None,
        notice: list_notice(projection),
    }
}

/// The Home Hero's neutral frame (design D5): the selected row's Hero.
/// `None` while no row is selected, which is the loading list and an
/// all-empty one.
fn hero_frame(projection: &GuiHomeProjection) -> Option<GuiHeroFrame> {
    let hero = projection.hero.as_ref()?;
    Some(hero_bands(hero))
}

/// The Status bar's location segments (design D10): Home's own word, then the
/// selected row's Hero title. An unpicked Hero leaves the title out.
fn location(projection: &GuiHomeProjection) -> Vec<String> {
    let mut segments = vec![LIST_HEADING.to_owned()];
    if let Some(title) = projection.hero.as_ref().map(|hero| hero.title.clone()) {
        segments.push(title);
    }
    segments
}

/// The list's rows in paint order (design D6): the section headings, the gap
/// between two sections, and the item rows.
fn home_rows(rows: &[GuiHomeRow]) -> Vec<GuiListRowFrame> {
    rows.iter()
        .enumerate()
        .map(|(index, row)| match row {
            GuiHomeRow::Heading { text } => heading_row(text),
            GuiHomeRow::Spacer => spacer_row(next_heading(rows, index)),
            GuiHomeRow::Item(item) => item_row(item),
        })
        .collect()
}

/// The section heading the spacer at `index` opens (design D6): the projection
/// builds the spacer only between two non-empty sections, so the next heading
/// is the section the gap precedes, and its name is the spacer's stable key.
fn next_heading(rows: &[GuiHomeRow], index: usize) -> &str {
    rows.iter()
        .skip(index + 1)
        .find_map(|row| match row {
            GuiHomeRow::Heading { text } => Some(text.as_str()),
            GuiHomeRow::Spacer | GuiHomeRow::Item(_) => None,
        })
        .unwrap_or_default()
}

/// One section heading: a `Heading` row that paints no press and carries the
/// section's name as its title cell.
fn heading_row(text: &str) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(format!("home-heading:{text}")),
        role: GuiRowRole::Heading,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: text.to_owned(),
            subtitle: None,
            facts: Vec::new(),
            trailing: None,
        },
        columns: Vec::new(),
        description: None,
        play: None,
        playing: false,
        span: None,
        art: None,
        expandable: false,
        hover_actions: no_actions(),
    }
}

/// The gap between two sections: a `Spacer` row that paints no cell, no press,
/// and no art.
fn spacer_row(following_heading: &str) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(format!("home-spacer:{following_heading}")),
        role: GuiRowRole::Spacer,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: String::new(),
            subtitle: None,
            facts: Vec::new(),
            trailing: None,
        },
        columns: Vec::new(),
        description: None,
        play: None,
        playing: false,
        span: None,
        art: None,
        expandable: false,
        hover_actions: no_actions(),
    }
}

/// One item row: a flat leaf whose `Trailing` column is typed by its section —
/// the row's only gutter, so it rides no trailing text — and whose hover offers
/// play and enqueue, plus shuffle on a collection.
fn item_row(item: &GuiHomeItemRow) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(item.id.row_key()),
        role: GuiRowRole::Leaf,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: item.title.clone(),
            subtitle: item.subtitle.clone(),
            facts: Vec::new(),
            trailing: None,
        },
        columns: vec![trailing_segment(item)],
        description: item.description.clone(),
        play: Some(GuiHomeRowStateFrame::from(&item.state)),
        playing: false,
        span: None,
        art: Some(row_thumb_frame(
            &GuiRowArtFrame::from(&item.art),
            GuiRowMediaKindFrame::from(item.media),
        )),
        expandable: false,
        hover_actions: GuiRowActionsFrame {
            actions: item_actions(item),
            toggle: false,
        },
    }
}

/// The `Trailing` column's cell and its data type (design D6, D8): the time
/// left on a `Continue watching` row, and the gutter date on a `Recently added`
/// one.
fn trailing_segment(item: &GuiHomeItemRow) -> Option<GuiMetaSegmentFrame> {
    let kind = if item.id.is_continue() {
        GuiMetaKindFrame::Time
    } else {
        GuiMetaKindFrame::Date
    };
    item.trailing.as_ref().map(|text| GuiMetaSegmentFrame {
        text: text.clone(),
        kind,
    })
}

/// The hover controls a Home row offers (design D3, D7): play and enqueue on
/// every row, and shuffle on a collection row alone, whose menu carries the
/// shuffle entry.
fn item_actions(item: &GuiHomeItemRow) -> Vec<GuiRowActionId> {
    let mut actions = vec![GuiRowActionId::Play, GuiRowActionId::Enqueue];
    if item.kind == GuiHomeRowKind::Collection {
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

/// The one notice the list paints (design D6): the load line while the content
/// has not landed, else the empty line over a landed list holding no row.
fn list_notice(projection: &GuiHomeProjection) -> Option<GuiListNoticeFrame> {
    if projection.loading {
        return Some(GuiListNoticeFrame {
            kind: GuiListNoticeKind::Loading,
            text: LOADING_TEXT.to_owned(),
        });
    }
    projection.rows.is_empty().then(|| GuiListNoticeFrame {
        kind: GuiListNoticeKind::Empty,
        text: EMPTY_TEXT.to_owned(),
    })
}

/// The Home Hero's frame (design D3, D6): the selected item's own name as the
/// title, the larger unit's name as the meta line's first entry — the
/// library-place link while the row has one — then the item's short facts in
/// their old order, and its labelled rows.
fn hero_bands(hero: &GuiHomeHero) -> GuiHeroFrame {
    let parent = hero.parent.as_deref().filter(|parent| !parent.is_empty());
    let facts = GuiHeroFactsFrame::from(&hero.facts);
    GuiHeroFrame {
        title: hero.title.clone(),
        // The item's place in its library opens from the larger unit's name
        // while it has one (user request 2026-11-29), its own title otherwise.
        title_link: parent.is_none() && hero.library_target.is_some(),
        meta: hero_meta(parent, hero.library_target.is_some(), facts.pills),
        rows: facts.rows,
        art_shape: GuiArtShapeFrame::from(hero.art_shape),
        art: hero.art.as_ref().map(crate::art::GuiArtRef::from),
        overview: hero.overview.clone(),
        cast: hero.cast.iter().map(Into::into).collect(),
        actions: hero_actions(),
        menu: Vec::new(),
        favourite: hero.heart.as_ref().map(hero_favourite),
        body: GuiHeroBodyFrame::None,
    }
}

/// The Hero's meta line (design D3, D6): the larger unit's name first, as the
/// place entry while the item has a library place, then the item's own short
/// facts in their old order.
fn hero_meta(
    parent: Option<&str>,
    has_place: bool,
    pills: Vec<GuiHeroPillFrame>,
) -> Vec<GuiHeroMetaFrame> {
    let mut meta = Vec::new();
    if let Some(parent) = parent {
        meta.push(GuiHeroMetaFrame {
            segments: vec![GuiMetaSegmentFrame {
                text: parent.to_owned(),
                kind: GuiMetaKindFrame::Plain,
            }],
            link: None,
            place: has_place,
        });
    }
    meta.extend(meta_entries(pills));
    meta
}

/// The item's own short facts as meta entries (design D3): each pill's
/// segments and its external link, and no place entry.
fn meta_entries(pills: Vec<GuiHeroPillFrame>) -> Vec<GuiHeroMetaFrame> {
    pills
        .into_iter()
        .map(|pill| GuiHeroMetaFrame {
            segments: pill.segments,
            link: pill.link,
            place: false,
        })
        .collect()
}

/// The Hero's action row (design D5): Play, then Enqueue, in paint order.
fn hero_actions() -> Vec<GuiHeroActionFrame> {
    actions_of(&HERO_ACTIONS)
}

/// The Hero's favourite heart (design D5): the item the toggle addresses and
/// its state, `None` while the item supports no favourite.
fn hero_favourite(heart: &crate::gui_core::GuiHeroHeart) -> GuiHeroFavouriteFrame {
    GuiHeroFavouriteFrame {
        item: GuiRowKey::new(heart.item_id.clone()),
        favourite: heart.favourite,
    }
}

#[cfg(test)]
mod tests;
