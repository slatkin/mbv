//! The Shows Hero and its seasons body (design D5 of
//! `gui-component-architecture`; change `shows-hero-season-sections` design
//! D3): the selected series' Hero with its season sections, or the selected
//! episode's Hero with no body.

use std::sync::Arc;

use crate::bridge::frame::hero::{
    GuiHeroActionFrame, GuiHeroBodyFrame, GuiHeroFavouriteFrame, GuiHeroFrame, GuiSectionRowsFrame,
};
use crate::bridge::frame::library::GuiArtShapeFrame;
use crate::bridge::frame::list::{
    GuiHomeRowStateFrame, GuiListFrame, GuiListHeaderFrame, GuiListHeadingFrame, GuiListId,
    GuiListRefreshFrame, GuiListRowFrame, GuiListShape, GuiRowActionId, GuiRowActionsFrame,
    GuiRowCellsFrame, GuiRowKey, GuiRowRole,
};
use crate::gui_core::gui_library::list_layout::{GuiLayoutList, offered_layout};
use crate::gui_core::gui_library::neutral_common::hero_actions as actions_of;
use crate::gui_core::gui_library::neutral_common::{
    child_count_text, duration_segment, fact_rows, hero_meta,
};
use crate::gui_core::gui_library::shows_projection::keys::season_section_row_id;
use crate::gui_core::{
    GuiHeroHeart, GuiShowsEpisodeRow, GuiShowsHero, GuiShowsProjection, GuiShowsSeasonSection,
    GuiShowsWorkspace,
};

use super::{HERO_ACTIONS, WORKSPACE_HERO_ACTIONS};

/// The Shows Hero's neutral frame (design D3, D6): the picked item's own name
/// as the title, the meta line, and the labelled rows, with the selected
/// series' seasons body or none. `None` while the destination holds neither a
/// series nor a recent episode.
pub(super) fn hero_frame(projection: &GuiShowsProjection) -> Option<GuiHeroFrame> {
    let hero = projection.hero.as_ref()?;
    Some(GuiHeroFrame {
        title: hero.title.clone(),
        // A Shows Hero is already at the series' place.
        title_link: false,
        title_caps: false,
        // The series' own short facts in their old order; a series is its own
        // largest unit, so nothing leads the line and no place entry opens.
        meta: hero_meta(hero.parent.as_deref(), false, &hero.facts),
        rows: fact_rows(&hero.facts),
        art_shape: GuiArtShapeFrame::from(hero.art_shape),
        art: hero.art.as_ref().map(crate::art::GuiArtRef::from),
        overview: hero.overview.clone(),
        // No Shows item carries a cast (design D6).
        cast: Vec::new(),
        actions: hero_actions(hero),
        menu: Vec::new(),
        favourite: hero.heart.as_ref().map(hero_favourite),
        body: hero_body(hero, projection),
    })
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

/// The Hero's body band (design D5; change `shows-hero-season-sections` design
/// D1, D3): the series Hero's one section per season over that season's
/// episodes, as the artist page's albums over their tracks. An episode Hero
/// paints no body.
///
/// The band carries no load notice. Its sections paint as their lists land, and
/// a season whose episodes have not landed paints its header with no rows
/// (design D3), so a load notice would cover the sections that already landed.
/// A band with no section paints nothing either: the Hero shows it only while
/// the series detail has landed, and a band that painted ahead of the detail
/// would decide the body's default section on no heading at all.
fn hero_body(hero: &GuiShowsHero, projection: &GuiShowsProjection) -> GuiHeroBodyFrame {
    let Some(workspace) = hero.workspace.as_ref() else {
        return GuiHeroBodyFrame::None;
    };
    GuiHeroBodyFrame::Tracklist {
        list: GuiListFrame {
            id: body_id(projection),
            shape: GuiListShape::Flat,
            selected: projection.picked_episode.as_deref().map(GuiRowKey::new),
            header: Box::new(body_header()),
            rows: Arc::from(season_rows(
                workspace,
                projection.playing_episode_id.as_deref(),
            )),
            letters: None,
            notice: None,
            open_seed: None,
            reveal: None,
        },
        // Every section has landed its own list, even a season that landed
        // with no episode (design D8).
        sections_landed: workspace
            .seasons
            .iter()
            .all(|season| season.episodes.is_some()),
        // The section a tree season press opened, while this is that press's
        // series (design D9). A build never changes or clears the stored seed.
        section_seed: workspace.section_seed.clone(),
        // A season's rows are its detailed episode rows (change
        // `shows-hero-season-sections` design D4, D6).
        section_rows: GuiSectionRowsFrame::Detailed,
        section_art: Vec::new(),
    }
}

/// The body list's identity (design D6): one instance per series, so the
/// window's scroll survives a season change.
fn body_id(projection: &GuiShowsProjection) -> GuiListId {
    match projection.selected.as_deref() {
        Some(series) => GuiListId::new(format!("shows-hero:{series}")),
        None => GuiListId::new("shows-hero"),
    }
}

/// A body list's header (design D4): an untitled heading, and no sort, choice,
/// List layout, filter, refresh, or tree control.
fn body_header() -> GuiListHeaderFrame {
    GuiListHeaderFrame {
        // An empty title paints the body bare, with no section label (user
        // direction 2026-12-07: the TV Hero carries no "Episodes" label rule,
        // as the Music Hero carries no "Tracklist" one).
        heading: GuiListHeadingFrame::Title(String::new()),
        sort: None,
        layout: offered_layout(GuiLayoutList::HeroBody),
        columns: Vec::new(),
        choices: Vec::new(),
        filter: None,
        refresh: GuiListRefreshFrame::None,
        view_switch: None,
    }
}

/// The body's rows (change `shows-hero-season-sections` design D3): one
/// heading per season, in the detail's order, over that season's episode rows
/// while its list has landed. A season whose list has not landed paints its
/// heading and no row.
fn season_rows(workspace: &GuiShowsWorkspace, playing: Option<&str>) -> Vec<GuiListRowFrame> {
    let mut rows = Vec::new();
    for season in &workspace.seasons {
        rows.push(season_heading_row(season));
        rows.extend(
            season
                .episodes
                .iter()
                .flatten()
                .map(|episode| season_episode_row(episode, playing)),
        );
    }
    rows
}

/// One season section of the body (change `shows-hero-season-sections` design
/// D3): an expandable `Heading` row that no press selects, titled by the
/// Service's season name, with the episode count as its subtitle while a count
/// is known, the season's overview, and the season's own Play,
/// Enqueue, and Shuffle as hover controls.
fn season_heading_row(season: &GuiShowsSeasonSection) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(season_section_row_id(&season.season_id)),
        role: GuiRowRole::Heading,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: season.name.clone(),
            subtitle: season
                .episode_count
                .map(|count| child_count_text(count, "episode")),
            facts: Vec::new(),
            trailing: None,
        },
        columns: Vec::new(),
        description: season.overview.clone(),
        play: None,
        playing: false,
        span: None,
        art: None,
        expandable: true,
        date_added: None,
        hover_actions: GuiRowActionsFrame {
            actions: vec![
                GuiRowActionId::Play,
                GuiRowActionId::Enqueue,
                GuiRowActionId::Shuffle,
            ],
            toggle: false,
        },
    }
}

/// One episode leaf of a season section (change `shows-hero-season-sections`
/// design D3): the episode's name, its runtime as the trailing value, its
/// overview as the description, and its played or resume state. Its key is the
/// bare episode id, the value the body's commands name.
fn season_episode_row(episode: &GuiShowsEpisodeRow, playing: Option<&str>) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(episode.episode_id.clone()),
        role: GuiRowRole::Leaf,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title: episode.name.clone(),
            subtitle: None,
            facts: Vec::new(),
            trailing: duration_segment(&episode.duration),
        },
        columns: Vec::new(),
        description: episode.overview.clone(),
        play: Some(GuiHomeRowStateFrame::from(&episode.state)),
        playing: playing == Some(episode.episode_id.as_str()),
        span: None,
        art: None,
        expandable: false,
        date_added: None,
        hover_actions: GuiRowActionsFrame {
            actions: vec![GuiRowActionId::Play, GuiRowActionId::Enqueue],
            toggle: false,
        },
    }
}
