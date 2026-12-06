//! The Shows Hero and its Episodes body (design D5 of
//! `gui-component-architecture`): the selected series' Hero with its Workspace
//! list, or the selected episode's Hero with no body.

use std::sync::Arc;

use crate::bridge::frame::hero::{
    GuiHeroActionFrame, GuiHeroBodyFrame, GuiHeroDetailFrame, GuiHeroFactsFrame,
    GuiHeroFavouriteFrame, GuiHeroFrame, GuiHeroHeaderFrame, GuiHeroPillFrame,
};
use crate::bridge::frame::library::GuiArtShapeFrame;
use crate::bridge::frame::list::{
    GuiChoiceEntryFrame, GuiChoiceFilterFrame, GuiChoiceFrame, GuiChoiceId, GuiChoiceKey,
    GuiChoiceMarkFrame, GuiListFrame, GuiListHeaderFrame, GuiListHeadingFrame, GuiListId,
    GuiListNoticeFrame, GuiListNoticeKind, GuiListRefreshFrame, GuiListShape, GuiMetaKindFrame,
    GuiMetaSegmentFrame, GuiRowKey,
};
use crate::gui_core::gui_library::neutral_common::hero_actions as actions_of;
use crate::gui_core::{GuiHeroHeart, GuiShowsHero, GuiShowsProjection, GuiShowsWorkspace};

use super::list::workspace_episode_row;
use super::{
    EPISODES_LOADING_TEXT, HERO_ACTIONS, NO_SEASON_LABEL, SEASONS_CHOICE_ID, WORKSPACE_HEADING,
    WORKSPACE_HERO_ACTIONS,
};

/// The Shows Hero's neutral frame (design D5): the selected series' Hero with
/// its Episodes body, or the selected episode's Hero with no body. `None`
/// while no row is selected, which is the Upcoming view and an empty list.
pub(super) fn hero_frame(projection: &GuiShowsProjection) -> Option<GuiHeroFrame> {
    let hero = projection.hero.as_ref()?;
    Some(GuiHeroFrame {
        header: hero_header(hero),
        detail: hero_detail(hero, projection.workspace_loading),
        art_shape: GuiArtShapeFrame::from(hero.art_shape),
        art: hero.art.as_ref().map(crate::art::GuiArtRef::from),
        overview: hero.overview.clone(),
        cast: Vec::new(),
        actions: hero_actions(hero),
        menu: Vec::new(),
        favourite: hero.heart.as_ref().map(hero_favourite),
        body: hero_body(hero, projection),
    })
}

/// The Hero's header band (design D5): the series' name on a series Hero, and
/// the series' name on an episode Hero too, because the episode's own name
/// paints in the detail block.
fn hero_header(hero: &GuiShowsHero) -> GuiHeroHeaderFrame {
    GuiHeroHeaderFrame {
        title: header_title(hero),
        title_link: false, // A Shows Hero is already at the series' place.
        pills: GuiHeroFactsFrame::from(&hero.facts).pills,
    }
}

/// The header's title: the item's own title on a series Hero, and the parent
/// series' name on an episode Hero — the invariant 30 header title rule.
fn header_title(hero: &GuiShowsHero) -> String {
    if hero.workspace.is_some() {
        return hero.title.clone();
    }
    parent_name(hero).map_or_else(|| hero.title.clone(), ToString::to_string)
}

/// The largest unit's name, when the item belongs to one: `None` for a series,
/// which is its own largest unit, and for an episode with no series name.
fn parent_name(hero: &GuiShowsHero) -> Option<&str> {
    hero.parent.as_deref().filter(|parent| !parent.is_empty())
}

/// The Hero's detail block (design D5): the series' block over the selected
/// season and the season's episode count, and the episode's block over the
/// series that took the header.
fn hero_detail(hero: &GuiShowsHero, workspace_loading: bool) -> GuiHeroDetailFrame {
    let rows = GuiHeroFactsFrame::from(&hero.facts).rows;
    let Some(workspace) = hero.workspace.as_ref() else {
        return GuiHeroDetailFrame {
            label: hero.title.clone(),
            eyebrow: None,
            name: parent_name(hero).map(|_| hero.title.clone()),
            // A Latest Hero's item is an episode, whose name line paints one
            // step smaller than a season's.
            name_episode: true,
            pills: Vec::new(),
            rows,
        };
    };
    GuiHeroDetailFrame {
        label: hero.title.clone(),
        eyebrow: None,
        name: Some(selected_season_name(workspace)),
        name_episode: false,
        pills: season_pills(workspace_loading, workspace.episodes.len()),
        rows,
    }
}

/// The selected season's name, empty while the Workspace holds no season.
fn selected_season_name(workspace: &GuiShowsWorkspace) -> String {
    workspace
        .seasons
        .iter()
        .find(|season| season.selected)
        .map_or_else(String::new, |season| season.name.clone())
}

/// The selected season's episode count as one block pill: empty while the
/// season's episodes have not landed. The whole line is one plain segment, as
/// today, so the pill keeps its colour.
fn season_pills(workspace_loading: bool, count: usize) -> Vec<GuiHeroPillFrame> {
    if workspace_loading || count == 0 {
        return Vec::new();
    }
    vec![GuiHeroPillFrame {
        segments: vec![GuiMetaSegmentFrame {
            text: format!(
                "{count} {}",
                if count == 1 { "episode" } else { "episodes" }
            ),
            kind: GuiMetaKindFrame::Plain,
        }],
        link: None,
    }]
}

/// The Hero's action row (design D5), in paint order: Play, Shuffle, and
/// Enqueue on a series Hero (the Hero with a Workspace), and Play and Enqueue on
/// an episode Hero.
fn hero_actions(hero: &GuiShowsHero) -> Vec<GuiHeroActionFrame> {
    if hero.workspace.is_some() {
        actions_of(&WORKSPACE_HERO_ACTIONS)
    } else {
        actions_of(&HERO_ACTIONS)
    }
}

/// The Hero's favourite heart (design D5): the item the toggle addresses and
/// its state, `None` while the item supports no favourite.
fn hero_favourite(heart: &GuiHeroHeart) -> GuiHeroFavouriteFrame {
    GuiHeroFavouriteFrame {
        item: GuiRowKey::new(heart.item_id.clone()),
        favourite: heart.favourite,
    }
}

/// The Hero's body band (design D5): the selected season's episodes as one
/// Workspace list, whose header carries the season dropdown. An episode Hero
/// paints no body.
fn hero_body(hero: &GuiShowsHero, projection: &GuiShowsProjection) -> GuiHeroBodyFrame {
    let Some(workspace) = hero.workspace.as_ref() else {
        return GuiHeroBodyFrame::None;
    };
    let playing = projection.playing_episode_id.as_deref();
    GuiHeroBodyFrame::Workspace(GuiListFrame {
        id: body_id(projection),
        shape: GuiListShape::Flat,
        // A Hero body paints no pick: the rows it marks are the ones the
        // playhead plays.
        selected: None,
        header: Box::new(body_header(workspace)),
        rows: Arc::from(
            workspace
                .episodes
                .iter()
                .map(|episode| workspace_episode_row(episode, playing))
                .collect::<Vec<_>>(),
        ),
        letters: None,
        notice: projection.workspace_loading.then(|| GuiListNoticeFrame {
            kind: GuiListNoticeKind::Loading,
            text: EPISODES_LOADING_TEXT.to_owned(),
        }),
    })
}

/// The body list's identity (design D6): one instance per series, so the
/// window's scroll survives a season change.
fn body_id(projection: &GuiShowsProjection) -> GuiListId {
    match projection.selected.as_deref() {
        Some(series) => GuiListId::new(format!("shows-hero:{series}")),
        None => GuiListId::new("shows-hero"),
    }
}

/// A Workspace list's header (design D4): the table's name, the season
/// dropdown, and no sort, filter, refresh, or tree control.
fn body_header(workspace: &GuiShowsWorkspace) -> GuiListHeaderFrame {
    GuiListHeaderFrame {
        heading: GuiListHeadingFrame::Title(WORKSPACE_HEADING.to_owned()),
        sort: None,
        choices: vec![seasons_choice(workspace)],
        filter: None,
        refresh: GuiListRefreshFrame::None,
        expand_all: false,
        collapse_all: false,
    }
}

/// The season dropdown's data (design D6, D7): the selected season's name as
/// the trigger, one entry per season with its checked flag, the radio mark
/// that single choice paints, and the filter row the open popover mounts — a
/// series can hold many seasons, so the menu narrows by name.
fn seasons_choice(workspace: &GuiShowsWorkspace) -> GuiChoiceFrame {
    GuiChoiceFrame {
        id: GuiChoiceId::new(SEASONS_CHOICE_ID),
        mark: GuiChoiceMarkFrame::Radio,
        filter: Some(GuiChoiceFilterFrame {
            placeholder: "Find a season".to_owned(),
        }),
        label: workspace
            .seasons
            .iter()
            .find(|season| season.selected)
            .map_or_else(|| NO_SEASON_LABEL.to_owned(), |season| season.name.clone()),
        entries: workspace
            .seasons
            .iter()
            .map(|season| GuiChoiceEntryFrame {
                key: GuiChoiceKey::new(season.season_id.clone()),
                label: season.name.clone(),
                checked: season.selected,
            })
            .collect(),
    }
}
