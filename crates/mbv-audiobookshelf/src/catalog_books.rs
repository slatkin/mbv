use super::catalog::ProgressResponse;
use super::{AudiobookshelfClient, AudiobookshelfError, display};
use serde::Deserialize;
use std::collections::HashMap;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq)]
pub struct AudiobookshelfChapter {
    pub id: usize,
    pub start: f64,
    pub end: f64,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudiobookshelfAudioFile {
    pub index: usize,
    pub ino: String,
    pub duration: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudiobookshelfBook {
    pub library_item_id: String,
    /// The library item's last update time, in epoch milliseconds (the
    /// library item DTO's `updatedAt`; 0 when the server sends none). A cover
    /// upload updates the item, so the row cache key carries this value and
    /// changed art never reuses old bytes.
    pub updated_at_ms: u64,
    /// The library item's creation time, in epoch milliseconds (the library
    /// item DTO's `addedAt`; `None` when the server sends none or sends 0).
    /// The Newest and Oldest list sorts order by this value, and a book with
    /// none sorts last in both.
    pub added_at_ms: Option<u64>,
    pub title: String,
    /// Raw author credit (full, possibly multi-author) for display.
    pub author_display: Option<String>,
    /// Surname of the first-listed author; the raw credit on parse failure.
    pub author_sort_key: String,
    pub cover_path: Option<String>,
    /// Total book duration in seconds (`media.duration`).
    pub duration_seconds: f64,
    /// Narrator name (`media.metadata.narratorName`).
    pub narrator: Option<String>,
    /// Publication year (`media.metadata.publishedYear`).
    pub published_year: Option<String>,
    /// Genre tags (`media.metadata.genres`).
    pub genres: Vec<String>,
    /// Description/synopsis (`media.metadata.description`).
    pub description: Option<String>,
    /// Series name (`media.metadata.seriesName`).
    pub series_name: Option<String>,
    pub chapters: Vec<AudiobookshelfChapter>,
    pub audio_files: Vec<AudiobookshelfAudioFile>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudiobookshelfBookPage {
    pub page: usize,
    pub limit: usize,
    pub total: usize,
    pub items: Vec<AudiobookshelfBook>,
}

/// Book listening progress, keyed by `libraryItemId` only (no episode identity).
#[derive(Debug, Clone, PartialEq)]
pub struct AudiobookshelfBookProgress {
    pub library_item_id: String,
    pub current_time_seconds: f64,
    pub is_finished: bool,
}

/// Surname of the first-listed author: the final title-cased whitespace token,
/// falling back to the raw credit when nothing can be extracted.
#[must_use]
pub fn audiobook_author_sort_key(name: &str) -> String {
    let Some(token) = name.split_whitespace().next_back() else {
        return name.to_string();
    };
    let first = token.chars().next().unwrap_or(' ');
    first.to_uppercase().collect::<String>() + &token[first.len_utf8()..]
}

/// The full raw author credit for display: the joined `authors` list (object
/// form from the detail endpoint), else the `author`/`authorName` string.
pub fn book_author_display(author: Option<&str>, authors: Option<&[AuthorWire]>) -> Option<String> {
    if let Some(authors) = authors.filter(|list| !list.is_empty()) {
        return Some(
            authors
                .iter()
                .map(|a| display(&a.name))
                .collect::<Vec<_>>()
                .join(", "),
        );
    }
    author.map(str::trim).filter(|s| !s.is_empty()).map(display)
}

/// Sort key from the raw credit: only the first-listed author participates.
#[must_use]
pub fn first_listed_author_sort_key(credit: &str) -> String {
    let first = credit.split(',').next().unwrap_or_default().trim();
    if first.is_empty() {
        credit.to_string()
    } else {
        audiobook_author_sort_key(first)
    }
}

#[derive(Debug, Deserialize)]
pub struct BooksResponse {
    pub page: usize,
    pub limit: usize,
    pub total: usize,
    #[serde(alias = "items")]
    pub results: Vec<BookWire>,
}
#[derive(Debug, Deserialize)]
pub struct BookWire {
    #[serde(rename = "id", alias = "libraryItemId")]
    pub library_item_id: String,
    #[serde(rename = "updatedAt", default)]
    pub updated_at_ms: Option<u64>,
    #[serde(rename = "addedAt", default)]
    pub added_at_ms: Option<u64>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(rename = "coverPath", default)]
    pub cover_path: Option<String>,
    #[serde(default)]
    pub media: Option<BookMediaWire>,
}
#[derive(Debug, Deserialize, Default)]
pub struct BookMediaWire {
    #[serde(rename = "coverPath", default)]
    pub cover_path: Option<String>,
    #[serde(default)]
    pub duration: Option<f64>,
    #[serde(default)]
    pub metadata: Option<BookMetadataWire>,
    #[serde(default)]
    pub(crate) chapters: Option<Vec<ChapterWire>>,
    #[serde(rename = "audioFiles", default)]
    pub(crate) audio_files: Option<Vec<AudioFileWire>>,
}
#[derive(Debug, Deserialize)]
pub struct BookMetadataWire {
    pub title: Option<String>,
    /// List endpoint uses `authorName` (string); detail endpoint uses
    /// `author` (string) and/or `authors` (list of `{id,name}` objects).
    /// All three resolve to the same display string via [`book_author_display`].
    #[serde(default, alias = "authorName")]
    pub author: Option<String>,
    #[serde(default, alias = "narratorName")]
    pub narrator: Option<String>,
    #[serde(default, alias = "authors")]
    pub authors: Option<Vec<AuthorWire>>,
    #[serde(default, alias = "publishedYear")]
    pub published_year: Option<String>,
    #[serde(default)]
    pub genres: Option<Vec<String>>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default, alias = "seriesName")]
    pub series_name: Option<String>,
}
#[derive(Debug, Deserialize)]
pub struct AuthorWire {
    pub name: String,
}
#[derive(Debug, Deserialize)]
pub(crate) struct ChapterWire {
    pub(crate) id: usize,
    pub(crate) start: f64,
    pub(crate) end: f64,
    pub(crate) title: String,
}
#[derive(Debug, Deserialize)]
pub(crate) struct AudioFileWire {
    pub(crate) index: usize,
    pub(crate) ino: String,
    pub(crate) duration: f64,
}
#[derive(Debug, Deserialize)]
struct BookDetailWire {
    id: String,
    media: Option<BookMediaWire>,
}

impl AudiobookshelfClient {
    pub fn books_bounded(
        &self,
        key: &str,
        library_id: &str,
        page: usize,
        limit: usize,
        bound: Duration,
    ) -> Result<AudiobookshelfBookPage, AudiobookshelfError> {
        let key = key.to_owned();
        let library_id = library_id.to_owned();
        let limit = limit.clamp(1, 100);
        self.bounded(bound, move |client| {
            client.books(&key, &library_id, page, limit)
        })
    }
    pub fn book_detail_bounded(
        &self,
        key: &str,
        library_item_id: &str,
        bound: Duration,
    ) -> Result<(Vec<AudiobookshelfChapter>, Vec<AudiobookshelfAudioFile>), AudiobookshelfError>
    {
        let key = key.to_owned();
        let id = library_item_id.to_owned();
        self.bounded(bound, move |client| client.book_detail(&key, &id))
    }
    pub fn book_progress_bounded(
        &self,
        key: &str,
        bound: Duration,
    ) -> Result<HashMap<String, AudiobookshelfBookProgress>, AudiobookshelfError> {
        let key = key.to_owned();
        self.bounded(bound, move |client| client.book_progress(&key))
    }

    fn books(
        &self,
        key: &str,
        id: &str,
        page: usize,
        limit: usize,
    ) -> Result<AudiobookshelfBookPage, AudiobookshelfError> {
        let path = format!(
            "/api/libraries/{}/items?page={page}&limit={limit}",
            mbv_net::encode_path_segment(id)
        );
        let response: BooksResponse =
            self.get(key, &path)?
                .body_mut()
                .read_json()
                .map_err(|error| {
                    tracing::debug!(name: "audiobookshelf.book_catalog.response_invalid", target: "audiobookshelf", error = %error, "invalid book catalog response");
                    AudiobookshelfError::malformed()
                })?;
        if response.limit == 0 {
            return Err(AudiobookshelfError::protocol());
        }
        Ok(AudiobookshelfBookPage {
            page: response.page,
            limit: response.limit,
            total: response.total,
            items: response
                .results
                .into_iter()
                .map(|x| {
                    let metadata = x.media.as_ref().and_then(|media| media.metadata.as_ref());
                    let author_display = book_author_display(
                        metadata.and_then(|value| value.author.as_deref()),
                        metadata.and_then(|value| value.authors.as_deref()),
                    );
                    AudiobookshelfBook {
                        updated_at_ms: x.updated_at_ms.unwrap_or(0),
                        added_at_ms: x.added_at_ms.filter(|ms| *ms > 0),
                        author_sort_key: author_display
                            .as_deref()
                            .map(first_listed_author_sort_key)
                            .unwrap_or_default(),
                        title: x
                            .title
                            .or_else(|| metadata.and_then(|value| value.title.clone()))
                            .map(|t| display(&t))
                            .unwrap_or_default(),
                        cover_path: x.cover_path.or_else(|| {
                            x.media.as_ref().and_then(|media| media.cover_path.clone())
                        }),
                        library_item_id: x.library_item_id,
                        author_display,
                        duration_seconds: x
                            .media
                            .as_ref()
                            .and_then(|media| media.duration)
                            .unwrap_or(0.0),
                        narrator: metadata
                            .and_then(|value| value.narrator.clone())
                            .map(|n| display(&n)),
                        published_year: metadata.and_then(|value| value.published_year.clone()),
                        genres: metadata
                            .and_then(|value| value.genres.as_deref())
                            .unwrap_or_default()
                            .iter()
                            .map(|g| display(g))
                            .collect(),
                        description: metadata
                            .and_then(|value| value.description.clone())
                            .map(|d| display(&d)),
                        series_name: metadata
                            .and_then(|value| value.series_name.clone())
                            .map(|n| display(&n)),
                        chapters: Vec::new(),
                        audio_files: Vec::new(),
                    }
                })
                .collect(),
        })
    }
    fn book_detail(
        &self,
        key: &str,
        id: &str,
    ) -> Result<(Vec<AudiobookshelfChapter>, Vec<AudiobookshelfAudioFile>), AudiobookshelfError>
    {
        let response: BookDetailWire = self
            .get(
                key,
                &format!("/api/items/{}?expanded=1", mbv_net::encode_path_segment(id)),
            )?
            .body_mut()
            .read_json()
            .map_err(|error| {
                tracing::debug!(name: "audiobookshelf.book_detail.response_invalid", target: "audiobookshelf", error = %error, "invalid book detail response");
                AudiobookshelfError::malformed()
            })?;
        if response.id != id {
            return Err(AudiobookshelfError::protocol());
        }
        let media = response.media.unwrap_or_default();
        let chapters = media
            .chapters
            .unwrap_or_default()
            .into_iter()
            .map(|x| AudiobookshelfChapter {
                id: x.id,
                start: x.start,
                end: x.end,
                title: display(&x.title),
            })
            .collect();
        let audio_files = media
            .audio_files
            .unwrap_or_default()
            .into_iter()
            .map(|x| AudiobookshelfAudioFile {
                index: x.index,
                ino: x.ino,
                duration: x.duration,
            })
            .collect();
        Ok((chapters, audio_files))
    }
    fn book_progress(
        &self,
        key: &str,
    ) -> Result<HashMap<String, AudiobookshelfBookProgress>, AudiobookshelfError> {
        let response: ProgressResponse = self
            .get(key, "/api/me/progress")?
            .body_mut()
            .read_json()
            .map_err(|error| {
                tracing::debug!(name: "audiobookshelf.book_progress.response_invalid", target: "audiobookshelf", error = %error, "invalid book progress response");
                AudiobookshelfError::malformed()
            })?;
        Ok(response
            .media_progress
            .into_iter()
            .filter(|x| x.episode_id.is_none())
            .map(|x| {
                let value = AudiobookshelfBookProgress {
                    current_time_seconds: x.current_time.unwrap_or(0.0).max(0.0),
                    is_finished: x.is_finished.unwrap_or(false),
                    library_item_id: x.library_item_id.clone(),
                };
                (x.library_item_id, value)
            })
            .collect())
    }
}
