//! The Home destination's neutral frames (design D6 and D5 of
//! `gui-component-architecture`): the flat list's two sections as one
//! [`GuiListFrame`], and the selected row's Hero as one [`GuiHeroFrame`]. The
//! window paints these frames and sends a `GuiListAct` or a `GuiHeroAct` back
//! (design D7); the core resolves each act to the command the destination runs
//! today.
//!
//! The frame carries every row the projection builds. The window's filter text
//! picks the rows it paints (design D11), so the frame carries no filtered
//! subset.
//!
//! ## The old per-destination frame's facts, and the neutral field each one
//! ## goes to
//!
//! [`GuiHomeList`] → [`GuiListFrame`]:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `loading` | the list's one notice, `Loading` |
//! | `rows` (`Heading { text }`) | a `Heading` row, keyed `home-heading:{text}`, with the section's name as its title cell |
//! | `rows` (`Spacer`) | a `Spacer` row, keyed by the heading it precedes: the gap between two sections, with no cell, no press, and no art |
//! | `rows` (`Item`) | a flat `Leaf` row at depth zero |
//! | a landed list holding no row | the notice, `Empty` with `Nothing to play` |
//! | the list's title | the header's `Title("Home")` heading |
//! | the header's Refresh control | the header's `refresh` |
//! | the list's filter text | no neutral field: it is window list state (design D11) |
//! | the A to Z rail (Home paints none) | `letters: None` |
//!
//! [`GuiHomeItemRowFrame`] → one `Leaf` row:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `id` | the row's key, `home_row_key(id)` (`home-continue:{item_id}` / `home-recent:{provider}:{value}`) |
//! | `title` | the row's title cell |
//! | `subtitle` | the row's subtitle cell |
//! | `trailing` | the row's trailing segment, typed by the row's section: `Time` on a `Continue` watching row (the time left), `Date` on a `Recently added` row; `None` while the row carries no text |
//! | `kind` | the hover controls: `Play` and `Enqueue` on every row, and `Shuffle` on a `Collection` row alone |
//! | `state` | the row's `play` state, with the Continue Watching resume progress |
//! | `art` | the row's `art` thumb, with the image's fit and its loading state |
//! | `media` | the thumb frame's media kind, which the thumb paints in place of a missing image |
//! | the playing row (Home paints none) | `playing: false` |
//!
//! [`GuiHomeDetail`] → [`GuiHeroFrame`]:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `selected` | no neutral field: the Hero carries the selected row's own facts, and the window's selection is list state (design D11) |
//! | `hero` (`None`) | no Hero frame |
//!
//! [`GuiHomeHeroFrame`] → the Hero's bands:
//!
//! | old fact | neutral field |
//! | --- | --- |
//! | `title` | the detail's label, and the header's title while no parent took it |
//! | `parent` | the header's title, and the detail's name line (which also makes it an episode line) |
//! | `facts.pills` | the header's pills |
//! | `facts.rows` | the detail's labelled fact rows |
//! | `overview` | the Hero's `overview` |
//! | `art_shape` | the Hero's `art_shape` |
//! | `art` | the Hero's `art` |
//! | `cast` | the Hero's `cast` |
//! | `heart` | the Hero's `favourite`, with the item's key and its state |
//! | the header band's backdrop | no neutral field: the baked width is the window's pane width, so the Hero mints it |
//! | the Hero's list band (Home paints none) | `body: None` |

use std::sync::Arc;

use crate::bridge::frame::hero::{
    GuiHeroActionFrame, GuiHeroActionId, GuiHeroBodyFrame, GuiHeroDetailFrame,
    GuiHeroFavouriteFrame, GuiHeroFrame, GuiHeroHeaderFrame,
};
use crate::bridge::frame::list::{
    GuiListFilterFrame, GuiListFrame, GuiListHeaderFrame, GuiListHeadingFrame, GuiListId,
    GuiListNoticeFrame, GuiListNoticeKind, GuiListRefreshFrame, GuiListRowFrame, GuiListShape,
    GuiMetaKindFrame, GuiMetaSegmentFrame, GuiRowActionId, GuiRowActionsFrame, GuiRowCellsFrame,
    GuiRowKey, GuiRowRole,
};
use crate::gui_core::GuiHeroHeart;

use super::super::row_thumb_frame;
use super::{
    GuiHomeDetail, GuiHomeHeroFrame, GuiHomeItemRowFrame, GuiHomeList, GuiHomeRowFrame,
    GuiHomeRowIdFrame, GuiHomeRowKindFrame, home_row_key,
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

impl GuiHomeList {
    /// The Home list's neutral frame (design D6): the two sections' heading
    /// rows, the gap between them, and the item rows, with the list's one
    /// notice.
    #[must_use]
    pub fn list_frame(&self) -> GuiListFrame {
        GuiListFrame {
            // The id carries the `library:` prefix because the list marker's
            // value is the id itself: a bare `home` is also the old
            // per-destination list token, which the pointer walk reads first
            // (design D8), so the two would collide until task 9.1 retires
            // those tokens.
            id: GuiListId::new("library:home"),
            shape: GuiListShape::Flat,
            header: Box::new(GuiListHeaderFrame {
                heading: GuiListHeadingFrame::Title(LIST_HEADING.to_owned()),
                sort: None,
                choices: Vec::new(),
                filter: Some(GuiListFilterFrame {
                    placeholder: "Filter home".to_owned(),
                    label: "Filter home".to_owned(),
                }),
                refresh: GuiListRefreshFrame::Idle,
                expand_all: false,
                collapse_all: false,
            }),
            rows: Arc::from(home_rows(&self.rows)),
            letters: None,
            notice: list_notice(self),
        }
    }
}

impl GuiHomeDetail {
    /// The Home Hero's neutral frame (design D5): the selected row's Hero.
    /// `None` while no row is selected, which is the loading list and an
    /// all-empty one.
    #[must_use]
    pub fn hero_frame(&self) -> Option<GuiHeroFrame> {
        let hero = self.hero.as_ref()?;
        Some(hero_frame(hero))
    }
}

/// The list's rows in paint order (design D6): the section headings, the gap
/// between two sections, and the item rows.
fn home_rows(rows: &[GuiHomeRowFrame]) -> Vec<GuiListRowFrame> {
    rows.iter()
        .enumerate()
        .map(|(index, row)| match row {
            GuiHomeRowFrame::Heading { text } => heading_row(text),
            GuiHomeRowFrame::Spacer => spacer_row(next_heading(rows, index)),
            GuiHomeRowFrame::Item(item) => item_row(item),
        })
        .collect()
}

/// The section heading the spacer at `index` opens (design D6): the projection
/// builds the spacer only between two non-empty sections, so the next heading
/// is the section the gap precedes, and its name is the spacer's stable key.
fn next_heading(rows: &[GuiHomeRowFrame], index: usize) -> &str {
    rows.iter()
        .skip(index + 1)
        .find_map(|row| match row {
            GuiHomeRowFrame::Heading { text } => Some(text.as_str()),
            GuiHomeRowFrame::Spacer | GuiHomeRowFrame::Item(_) => None,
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
        play: None,
        playing: false,
        span: None,
        art: None,
        expandable: false,
        hover_actions: no_actions(),
    }
}

/// One item row: a flat leaf whose trailing text is typed by its section and
/// whose hover offers play and enqueue, plus shuffle on a collection.
fn item_row(item: &GuiHomeItemRowFrame) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(home_row_key(&item.id)),
        role: GuiRowRole::Leaf,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: item.title.clone(),
            subtitle: item.subtitle.clone(),
            facts: Vec::new(),
            trailing: trailing_segment(item),
        },
        play: Some(item.state.clone()),
        playing: false,
        span: None,
        art: Some(row_thumb_frame(&item.art, item.media)),
        expandable: false,
        hover_actions: GuiRowActionsFrame {
            actions: item_actions(item),
            toggle: false,
        },
    }
}

/// The row's trailing text and its data type (design D6): the time left on a
/// `Continue watching` row, and the gutter date on a `Recently added` one.
fn trailing_segment(item: &GuiHomeItemRowFrame) -> Option<GuiMetaSegmentFrame> {
    let kind = match item.id {
        GuiHomeRowIdFrame::Continue(_) => GuiMetaKindFrame::Time,
        GuiHomeRowIdFrame::Recent(_) => GuiMetaKindFrame::Date,
    };
    item.trailing.as_ref().map(|text| GuiMetaSegmentFrame {
        text: text.clone(),
        kind,
    })
}

/// The hover controls a Home row offers (design D3, D7): play and enqueue on
/// every row, and shuffle on a collection row alone, whose menu carries the
/// shuffle entry.
fn item_actions(item: &GuiHomeItemRowFrame) -> Vec<GuiRowActionId> {
    let mut actions = vec![GuiRowActionId::Play, GuiRowActionId::Enqueue];
    if item.kind == GuiHomeRowKindFrame::Collection {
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
fn list_notice(list: &GuiHomeList) -> Option<GuiListNoticeFrame> {
    if list.loading {
        return Some(GuiListNoticeFrame {
            kind: GuiListNoticeKind::Loading,
            text: LOADING_TEXT.to_owned(),
        });
    }
    list.rows.is_empty().then(|| GuiListNoticeFrame {
        kind: GuiListNoticeKind::Empty,
        text: EMPTY_TEXT.to_owned(),
    })
}

/// The Home Hero's bands (design D5): the split title's parent titles the
/// header and the item's own name paints in the detail's name line, one step
/// smaller.
fn hero_frame(hero: &GuiHomeHeroFrame) -> GuiHeroFrame {
    let parent = hero.parent.as_deref().filter(|parent| !parent.is_empty());
    GuiHeroFrame {
        header: GuiHeroHeaderFrame {
            title: parent.map_or_else(|| hero.title.clone(), ToString::to_string),
            pills: hero.facts.pills.clone(),
        },
        detail: GuiHeroDetailFrame {
            label: hero.title.clone(),
            eyebrow: None,
            name: parent.map(|_| hero.title.clone()),
            name_episode: parent.is_some(),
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
