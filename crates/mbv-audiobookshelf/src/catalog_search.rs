//! Library search (`GET /api/libraries/{id}/search`).
//!
//! Audiobookshelf answers one query with per-media-type hit lists whose hits
//! wrap the library item (and, for an episode hint, the episode) a search UI
//! paints. Only the three hit kinds mbv can show are mapped; the `series`,
//! `authors`, and `narrators` lists are ignored.

use super::catalog::{EpisodeWire, ShowWire, episode_from_wire, show_from_wire};
use super::catalog_books::{BookWire, book_from_wire};
use super::{
    AudiobookshelfBook, AudiobookshelfClient, AudiobookshelfDownloadedEpisode, AudiobookshelfError,
    AudiobookshelfShow,
};
use serde::Deserialize;
use std::time::Duration;

/// One library search's hits, split by the media type each row paints. Every
/// list is empty when the server matched nothing of that kind.
#[derive(Debug, Clone, PartialEq)]
pub struct AudiobookshelfSearchResults {
    pub books: Vec<AudiobookshelfBook>,
    pub podcasts: Vec<AudiobookshelfShow>,
    pub episodes: Vec<AudiobookshelfDownloadedEpisode>,
}

/// The search response's hit lists. Older and newer servers differ in which
/// kinds they return, so every list defaults to empty when absent.
#[derive(Debug, Deserialize)]
pub struct SearchResponseWire {
    #[serde(default)]
    pub book: Vec<BookSearchHitWire>,
    #[serde(default)]
    pub podcast: Vec<PodcastSearchHitWire>,
    #[serde(default)]
    pub episodes: Vec<EpisodeSearchHitWire>,
}

/// A book hit: the matched library item plus which field matched.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookSearchHitWire {
    pub library_item: BookWire,
    /// The library item field the query matched (`title`, `authorName`, ...).
    /// mbv paints every hit the same way, so it is parsed and not used.
    #[serde(default)]
    pub match_key: Option<String>,
    /// The matched text as the server highlights it (parsed, not painted).
    #[serde(default)]
    pub match_text: Option<String>,
}

/// A podcast (show) hit: the matched library item plus which field matched.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PodcastSearchHitWire {
    pub library_item: ShowWire,
    /// The library item field the query matched (parsed, not painted).
    #[serde(default)]
    pub match_key: Option<String>,
    /// The matched text as the server highlights it (parsed, not painted).
    #[serde(default)]
    pub match_text: Option<String>,
}

/// An episode hit: the podcast library item that owns the matched episode, and
/// the episode itself.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EpisodeSearchHitWire {
    pub library_item: ShowWire,
    pub episode: EpisodeWire,
}

impl AudiobookshelfClient {
    /// One library's search for `query`, bounded by `bound` on a worker thread.
    /// `limit` caps each hit list (`books`, `podcasts`, `episodes`) separately.
    pub fn search_library_bounded(
        &self,
        key: &str,
        library_id: &str,
        query: &str,
        limit: usize,
        bound: Duration,
    ) -> Result<AudiobookshelfSearchResults, AudiobookshelfError> {
        let key = key.to_owned();
        let library_id = library_id.to_owned();
        let query = query.to_owned();
        self.bounded(bound, move |client| {
            client.search_library(&key, &library_id, &query, limit)
        })
    }

    fn search_library(
        &self,
        key: &str,
        id: &str,
        query: &str,
        limit: usize,
    ) -> Result<AudiobookshelfSearchResults, AudiobookshelfError> {
        let path = format!(
            "/api/libraries/{}/search?q={}&limit={limit}",
            mbv_net::encode_path_segment(id),
            mbv_net::encode_path_segment(query)
        );
        let response: SearchResponseWire =
            self.get(key, &path)?
                .body_mut()
                .read_json()
                .map_err(|error| {
                    tracing::debug!(name: "audiobookshelf.search.response_invalid", target: "audiobookshelf", error = %error, "invalid search response");
                    AudiobookshelfError::malformed()
                })?;
        Ok(AudiobookshelfSearchResults {
            books: response
                .book
                .into_iter()
                .map(|hit| book_from_wire(hit.library_item))
                .collect(),
            podcasts: response
                .podcast
                .into_iter()
                .map(|hit| show_from_wire(hit.library_item))
                .collect(),
            episodes: response
                .episodes
                .into_iter()
                .map(|hit| episode_from_wire(&hit.library_item.library_item_id, hit.episode))
                .collect(),
        })
    }
}
