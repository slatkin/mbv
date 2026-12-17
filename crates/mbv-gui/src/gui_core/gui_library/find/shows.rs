//! Find in Library settlement for the Shows (TV) tree destination.
//!
//! Resolves a Series, Season, or Episode against the live Shows catalog and
//! series detail cache, fetching `SeriesDetail` and the owning season's
//! episodes as needed so the exact target row exists in the tree and the Hero
//! opens on the show with the owning season expanded.

use crate::bridge::frame::list::GuiRowKey;
use crate::gui_core::gui_client_state::GuiClientState;
use crate::gui_core::gui_library::letter_group::GuiLetterGroup;
use crate::gui_core::gui_library::projection::sort_letter;
use crate::gui_core::gui_library::shows_projection::items::{
    shows_list_loading, shows_root_needs_load, shows_root_series,
};
use crate::gui_core::gui_library::shows_projection::keys::{
    GuiShowsSection, ShowsBranch, episode_row_id, season_row_id, series_row_id,
};
use crate::gui_core::gui_library::tv::GuiTvSectionSeed;
use mbv_client_core::App;
use mbv_client_core::state::events::LibraryFindTarget;
use mbv_ui_model::sort_filter::effective_sort_str;

use super::{FindStep, PendingFind};

/// Settle a Shows target against `lead`.
pub(super) fn settle(
    app: &mut App,
    gui: &mut GuiClientState,
    lead: usize,
    pending: &mut PendingFind,
) -> FindStep {
    let LibraryFindTarget::EmbyTv {
        lib_idx,
        series_id,
        season_id,
        episode_id,
    } = pending.target.clone()
    else {
        return FindStep::Failed("Item does not belong to Shows".into());
    };

    if shows_root_needs_load(app, lib_idx) || shows_list_loading(app, gui, lead) {
        return FindStep::Waiting;
    }

    let Some(series_letter) = shows_root_series(app, gui, lead)
        .into_iter()
        .find(|item| item.id == series_id)
        .map(|item| sort_letter(effective_sort_str(item)))
    else {
        return FindStep::Failed("Show is no longer in this library".into());
    };

    // Keep the series selected while we fetch its seasons/episodes if needed.
    gui.shows_open_sections.insert(
        lead,
        Some(GuiShowsSection::Group(GuiLetterGroup::of(series_letter))),
    );

    if season_id.is_some() || episode_id.is_some() {
        return settle_series_child(
            app,
            gui,
            lead,
            &series_id,
            season_id.as_deref(),
            episode_id.as_deref(),
            pending,
        );
    }

    let row_key = series_row_id(ShowsBranch::Letter, &series_id);
    let entry = gui.tv_shows.entry(lead).or_default();
    entry.series_id.set(series_id);
    entry.episode_id = None;
    entry.row.set(row_key.clone());
    FindStep::Ready {
        key: GuiRowKey::new(row_key),
        expand: true,
    }
}

fn settle_series_child(
    app: &mut App,
    gui: &mut GuiClientState,
    lead: usize,
    series_id: &str,
    season_id: Option<&str>,
    episode_id: Option<&str>,
    pending: &mut PendingFind,
) -> FindStep {
    // Stage 1: ensure SeriesDetail has landed.
    if app.series_detail(series_id).is_none() {
        if pending.started_loads.insert(format!("series:{series_id}")) {
            app.fetch_series_detail_quiet(series_id);
        }
        if app.series_detail_loading(series_id) {
            return FindStep::Waiting;
        }
        return land_on_series_fallback(gui, lead, series_id);
    }

    let resolved_season = resolve_season_id(app, series_id, season_id, episode_id);
    let single_season = app
        .series_detail(series_id)
        .is_some_and(|detail| detail.seasons.len() == 1);

    // Stage 2: when finding an Episode, ensure the owning season's episodes
    // have landed so the exact episode row is painted in the tree and Hero.
    if let (Some(ep_id), Some(sid)) = (episode_id, resolved_season.as_deref()) {
        let has_episodes = app
            .series_detail(series_id)
            .is_some_and(|detail| detail.episodes.contains_key(sid));
        if !has_episodes {
            if pending
                .started_loads
                .insert(format!("season:{series_id}:{sid}"))
            {
                app.fetch_series_season_episodes(series_id.to_owned(), sid.to_owned());
            }
            if app.series_season_loading(series_id, sid) {
                return FindStep::Waiting;
            }
        }
        let episode_present = app.series_detail(series_id).is_some_and(|detail| {
            detail
                .episodes
                .get(sid)
                .is_some_and(|eps| eps.iter().any(|ep| ep.id == ep_id))
        });
        if episode_present {
            let row_key = episode_row_id(ShowsBranch::Letter, ep_id);
            let entry = gui.tv_shows.entry(lead).or_default();
            entry.series_id.set(series_id.to_owned());
            entry.episode_id = Some(ep_id.to_owned());
            entry.row.set(row_key.clone());
            set_season_seed(entry, series_id, sid);
            return FindStep::Ready {
                key: GuiRowKey::new(row_key),
                expand: false,
            };
        }
    }

    // Season target (or Episode absent from season): open the season in the Hero
    // and reveal the season row (or flattened single-season series row).
    if let Some(sid) = resolved_season {
        let row_key = if single_season {
            series_row_id(ShowsBranch::Letter, series_id)
        } else {
            season_row_id(ShowsBranch::Letter, series_id, &sid)
        };
        let entry = gui.tv_shows.entry(lead).or_default();
        entry.series_id.set(series_id.to_owned());
        entry.episode_id = None;
        entry.row.set(row_key.clone());
        set_season_seed(entry, series_id, &sid);
        return FindStep::Ready {
            key: GuiRowKey::new(row_key),
            expand: true,
        };
    }

    land_on_series_fallback(gui, lead, series_id)
}

fn resolve_season_id(
    app: &App,
    series_id: &str,
    season_id: Option<&str>,
    episode_id: Option<&str>,
) -> Option<String> {
    let detail = app.series_detail(series_id)?;
    if let Some(sid) = season_id
        && detail.seasons.iter().any(|season| season.id == sid)
    {
        return Some(sid.to_owned());
    }
    if let Some(ep_id) = episode_id
        && let Some((sid, _)) = detail
            .episodes
            .iter()
            .find(|(_, eps)| eps.iter().any(|ep| ep.id == ep_id))
    {
        return Some(sid.clone());
    }
    if detail.seasons.len() == 1 {
        return Some(detail.seasons[0].id.clone());
    }
    None
}

fn set_season_seed(
    entry: &mut crate::gui_core::gui_library::tv::GuiTvShowsSelection,
    series_id: &str,
    season_id: &str,
) {
    let press = entry.section_seed.as_ref().map_or(1, |seed| seed.press + 1);
    entry.section_seed = Some(GuiTvSectionSeed {
        series_id: series_id.to_owned(),
        season_id: season_id.to_owned(),
        press,
    });
}

fn land_on_series_fallback(gui: &mut GuiClientState, lead: usize, series_id: &str) -> FindStep {
    let row_key = series_row_id(ShowsBranch::Letter, series_id);
    let entry = gui.tv_shows.entry(lead).or_default();
    entry.series_id.set(series_id.to_owned());
    entry.episode_id = None;
    entry.row.set(row_key.clone());
    FindStep::Ready {
        key: GuiRowKey::new(row_key),
        expand: true,
    }
}
