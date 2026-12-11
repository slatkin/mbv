//! The Shows destination's Hero (add-gui-library-panel design D12, D14;
//! gui-collection-dropdown design D8; change `shows-hero-season-sections`
//! design D2, D8): the shared series producer's facts for the selected series,
//! the `Primary` poster arm this Client paints instead of the artwork policy's
//! landscape chain, one Workspace section per season, and the neighbour artwork
//! warm. The projection's own vocabulary and list rules live one level up.

use mbv_emby_model::EmbyItem;
use mbv_ui_model::library_hero::producers::{HeroContentData, hero_content_series_with_episode};
use mbv_ui_model::library_hero::{ArtworkShape, ArtworkSource};
use mbv_ui_model::ui_util::description_line;

use super::super::artwork::{GuiRowMediaKind, emby_row_source, row_art};
use super::super::hero_facts::hero_facts_series;
use super::super::home::artwork_shape;
use super::keys::season_section_row_id;
use super::{
    GuiShowsHero, GuiShowsProjection, GuiShowsSeasonSection, GuiShowsWorkspace, episode_row,
};
use crate::bridge::frame::hero::GuiSectionSeed;
use crate::bridge::frame::library::{GuiRowArtFrame, GuiRowMediaKindFrame, row_thumb_frame};
use crate::bridge::frame::list::{GuiRowKey, GuiRowThumbFrame};
use crate::gui_core::GuiCore;
use crate::gui_core::gui_client_state::GuiClientState;
use mbv_client_core::App;

/// The thumb a season's section header paints (change
/// `shows-hero-season-sections` design D2): the row source the tree's season
/// rows read, through the one thumb builder every Library row uses.
fn season_art(app: &App, season: &EmbyItem) -> GuiRowThumbFrame {
    // The tree offers no List layout, so its rows stay Compact.
    let art = row_art(app, None, emby_row_source(season).as_ref());
    row_thumb_frame(
        &GuiRowArtFrame::from(&art),
        GuiRowMediaKindFrame::from(GuiRowMediaKind::Video),
    )
}

/// The artwork source the Hero paints for `item_id`, from the same producer and
/// poster arm the Hero's own fetch reads. It reads only the core's library
/// state, so it is a core function the neighbour warm reaches through the App
/// it already has.
fn shows_hero_source(
    app: &App,
    gui: &GuiClientState,
    lib_idx: usize,
    item_id: &str,
) -> Option<ArtworkSource> {
    let item = super::items::shows_item(app, gui, lib_idx, item_id)?;
    hero_content_series_with_episode(&item, None, false, None)
        .facts
        .artwork
        .source
}

/// The series Hero's artwork: the series' `Primary` image, as the Music Hero
/// paints its album's, instead of the artwork policy's landscape chain. A
/// series keeps its `:ser:` cache key family under the `Primary` chain and
/// declares the portrait arm its poster paints. A Hero with no declared source
/// keeps none, so the placeholder paints, and the fetched image re-arms the
/// shape by its own pixels either way.
fn primary_poster(mut content: HeroContentData) -> HeroContentData {
    if let Some(ArtworkSource::Emby {
        item_id,
        image_types,
        cache_key,
        ..
    }) = content.facts.artwork.source.as_mut()
    {
        *image_types = vec!["Primary".to_owned()];
        *cache_key = mbv_images::series_image_cache_key(item_id, &["Primary"]);
        content.facts.artwork.shape = ArtworkShape::Portrait;
    }
    content
}

impl GuiCore {
    /// The selected series' Hero (design D12): the shared series producer's
    /// facts, the series' `Primary` poster, and the Workspace the series detail
    /// holds.
    pub(super) fn shows_hero(&mut self, lib_idx: usize, selected: &str) -> Option<GuiShowsHero> {
        let series = super::items::shows_item(&self.app, &self.gui, lib_idx, selected)?;
        let seasons = self
            .app
            .series_detail(selected)
            .map(|detail| detail.seasons.len());
        let workspace = self.gui_shows_workspace(lib_idx, selected);
        Some(self.gui_shows_series_hero_facts(&series, seasons, workspace))
    }

    /// The TUI series producer's artwork for one series (design D14), with
    /// the D1 series builder's facts: the genre, the show's year range (else
    /// the release date), the season count, and the network. The producer
    /// names the artwork source — the `Primary` poster arm this Client
    /// paints — and the season count comes from the cached detail, so the
    /// season count appears as soon as the detail lands.
    fn gui_shows_series_hero_facts(
        &mut self,
        series: &EmbyItem,
        seasons: Option<usize>,
        workspace: Option<GuiShowsWorkspace>,
    ) -> GuiShowsHero {
        let content = primary_poster(hero_content_series_with_episode(
            series, None, false, seasons,
        ));
        let art = super::super::artwork::emby_hero_art(
            &mut self.app,
            content.facts.artwork.source.as_ref(),
        );
        GuiShowsHero {
            title: content.facts.title.clone(),
            parent: None,
            facts: hero_facts_series(series, seasons),
            overview: content.overview.clone(),
            art_shape: artwork_shape(super::super::artwork::hero_shape(
                &self.app,
                content.facts.artwork.shape,
                art.as_ref(),
            )),
            art,
            workspace,
            heart: super::super::emby_projection::GuiHeroHeart::of_item(series),
        }
    }

    /// A series Hero's Workspace (change `shows-hero-season-sections` design
    /// D2): one section per season of the cached detail, in the detail's order,
    /// each carrying the season's header facts and its episodes, plus the
    /// section a tree season press left for this series' body (design D9).
    /// `None` while the series detail has not landed — the projection's
    /// `workspace_loading` names that load.
    fn gui_shows_workspace(&self, lib_idx: usize, series_id: &str) -> Option<GuiShowsWorkspace> {
        let detail = self.app.series_detail(series_id)?;
        let seasons = detail
            .seasons
            .iter()
            .map(|season| GuiShowsSeasonSection {
                season_id: season.id.clone(),
                // The Service's own name, because no static `Season` label
                // leads the section header (design D2).
                name: season.name.clone(),
                episode_count: detail
                    .episodes
                    .get(&season.id)
                    .map(Vec::len)
                    .or_else(|| super::listed_child_count(season)),
                overview: description_line(&season.overview),
                art: Some(season_art(&self.app, season)),
                episodes: detail
                    .episodes
                    .get(&season.id)
                    .map(|episodes| {
                        episodes
                            .iter()
                            .enumerate()
                            .map(|(position, episode)| episode_row(episode, position))
                            .collect()
                    })
                    .unwrap_or_default(),
                landed: self.app.series_season_landed(series_id, &season.id),
            })
            .collect();
        Some(GuiShowsWorkspace {
            seasons,
            section_seed: self.shows_section_seed(lib_idx, series_id),
        })
    }

    /// The section seed this series' body carries (change
    /// `shows-hero-season-sections` design D9): the press the Shows library
    /// stored, while it names this series. Every other series' body, and every
    /// build before a tree season press, carries none, and the read never
    /// writes the stored seed.
    fn shows_section_seed(&self, lib_idx: usize, series_id: &str) -> Option<GuiSectionSeed> {
        let seed = self.gui.tv_shows.get(&lib_idx)?.section_seed.as_ref()?;
        (seed.series_id == series_id).then(|| GuiSectionSeed {
            key: GuiRowKey::new(season_section_row_id(&seed.season_id)),
            press: seed.press,
        })
    }

    /// Whether the Workspace's loads have not landed yet (design D12, change
    /// `shows-hero-season-sections` design D8): the selected series' detail
    /// fetch, or any season's episode fetch — the in-flight marks and the
    /// landed lists the shared fetch helpers keep.
    pub(super) fn shows_workspace_loading(&self, series_id: &str) -> bool {
        if self.app.series_detail_loading(series_id) {
            return true;
        }
        self.app.series_detail(series_id).is_none_or(|detail| {
            detail
                .seasons
                .iter()
                .any(|season| !self.app.series_season_landed(series_id, &season.id))
        })
    }

    /// Warm the Hero artwork of the entries neighbouring the picked one in the
    /// painted series list's order, through the shared navigation-idle gate.
    /// The pick's own art is the Hero's fetch, so the picked entry is never
    /// warmed here.
    pub(super) fn warm_shows_hero_neighbours(
        &mut self,
        lib_idx: usize,
        projection: &GuiShowsProjection,
    ) {
        let Some(picked) = projection.selected.as_deref() else {
            return;
        };
        let ids: Vec<&str> = projection
            .series
            .iter()
            .map(|series| series.id.as_str())
            .collect();
        let Some(picked_index) = ids.iter().position(|id| *id == picked) else {
            return;
        };
        let gui = &self.gui;
        super::super::artwork::warm_hero_neighbours(
            &mut self.app,
            &ids,
            picked_index,
            |app, id| shows_hero_source(app, gui, lib_idx, id),
        );
    }
}
