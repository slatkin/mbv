//! The image fetch's transport and decode (`extract-client-core` design D3):
//! the per-Service byte reads and the shared pixel-or-source decode. The Emby
//! URL shapes live in `emby`.

use super::emby::fetch_emby_image;
use mbv_images::{
    ImageDecode, ImageFetchOutcome, ImageFetchReq, ImageRendition, ImageSource, RowRendition,
    RowSize, SourceImage,
};
use std::io::Read as IoRead;

/// The server bytes a fetch kept, with the decoded image when `decode` asks
/// for pixels (design D14), or `Empty` when the bytes are no image. A
/// source-only fetch reads the header alone, so its size and MIME type come
/// from the bytes without a pixel decode.
pub(in crate::app) fn decode_fetched(bytes: Vec<u8>, decode: ImageDecode) -> ImageFetchOutcome {
    match decode {
        ImageDecode::Pixels => {
            let Ok(img) = image::load_from_memory(&bytes) else {
                return ImageFetchOutcome::Empty;
            };
            SourceImage::sniff(bytes).map_or(ImageFetchOutcome::Empty, |source| {
                ImageFetchOutcome::Image {
                    img: Some(img),
                    source,
                }
            })
        }
        ImageDecode::SourceOnly => SourceImage::sniff(bytes)
            .map_or(ImageFetchOutcome::Empty, |source| {
                ImageFetchOutcome::Image { img: None, source }
            }),
    }
}

/// One image request's result (invariant 27).
#[derive(Debug, PartialEq)]
pub(in crate::app) enum FetchedBytes {
    Bytes(Vec<u8>),
    /// The server answered without an image: the next kind may have one.
    Missing,
    /// No answer. A later kind could be the series' art, so the chain stops.
    Interrupted,
}

pub(in crate::app) fn fetch_image_bytes(
    req: ImageFetchReq,
    emby_url: &str,
    token: &str,
    subsonic_client: Option<mbv_subsonic::SubsonicClient>,
    opds_client: Option<mbv_opds::OpdsClient>,
) -> FetchedBytes {
    let ImageFetchReq {
        cache_key,
        item_id,
        series_id,
        types,
        source,
        rendition,
    } = req;
    match source {
        ImageSource::Audiobookshelf {
            server_url,
            api_key,
        } => fetch_audiobookshelf_image(&cache_key, &server_url, &api_key, &item_id, &rendition),
        ImageSource::Snapcast { art_url } => fetch_snapcast_image(&cache_key, &art_url),
        ImageSource::Subsonic {
            server_url,
            username,
            password,
        } => fetch_subsonic_image(
            &cache_key,
            subsonic_client,
            &server_url,
            &username,
            &password,
            &item_id,
            &rendition,
        ),
        // The request's `item_id` is the resolved cover URL (design D4): the
        // feed already made it absolute against the entry's own URL.
        ImageSource::Opds => fetch_opds_image(&cache_key, opds_client, &item_id),
        // Both Filesystem arms read the disk on this worker, never on the core
        // thread (`add-filesystem-service`, design D4).
        ImageSource::File { path } => fetch_filesystem_file(&cache_key, &path),
        ImageSource::EmbeddedPicture { track } => fetch_filesystem_picture(&cache_key, &track),
        ImageSource::Emby => fetch_emby_image(
            &cache_key, &item_id, &series_id, &types, &rendition, emby_url, token,
        ),
    }
}

/// An album folder's cover image (change `add-filesystem-service`, design D4):
/// the file's own bytes, read whole, so the shared decode and resize path
/// settles the size the rendition asks for.
fn fetch_filesystem_file(cache_key: &str, path: &str) -> FetchedBytes {
    if let Some(cached) = mbv_config::read_image_disk_cache(cache_key) {
        return FetchedBytes::Bytes(cached);
    }
    let Ok(bytes) = std::fs::read(path) else {
        return FetchedBytes::Missing;
    };
    mbv_config::write_image_disk_cache(cache_key, &bytes);
    FetchedBytes::Bytes(bytes)
}

/// The picture embedded in a track's tags (change `add-filesystem-service`,
/// design D4): `mbv-filesystem` takes the `CoverFront` picture first and the
/// first picture otherwise, so this loader never picks one itself.
fn fetch_filesystem_picture(cache_key: &str, track: &str) -> FetchedBytes {
    if let Some(cached) = mbv_config::read_image_disk_cache(cache_key) {
        return FetchedBytes::Bytes(cached);
    }
    let Some(bytes) = mbv_filesystem::embedded_picture(std::path::Path::new(track)) else {
        return FetchedBytes::Missing;
    };
    mbv_config::write_image_disk_cache(cache_key, &bytes);
    FetchedBytes::Bytes(bytes)
}

/// An OPDS cover is the feed's own `cover_href`, fetched with the committed
/// client's credentials (change `add-opds-ebook-reader`, design D4). The bytes
/// land in the image disk cache under the URL-derived key, so a cover is
/// fetched once per catalog, and no shell type is involved.
fn fetch_opds_image(
    cache_key: &str,
    client: Option<mbv_opds::OpdsClient>,
    cover_href: &str,
) -> FetchedBytes {
    if let Some(cached) = mbv_config::read_image_disk_cache(cache_key) {
        return FetchedBytes::Bytes(cached);
    }
    let Some(client) = client else {
        return FetchedBytes::Missing;
    };
    match client.fetch_cover(cover_href) {
        Ok(bytes) => {
            mbv_config::write_image_disk_cache(cache_key, &bytes);
            FetchedBytes::Bytes(bytes)
        }
        Err(mbv_opds::OpdsError::Http { .. } | mbv_opds::OpdsError::ServiceUnavailable) => {
            FetchedBytes::Interrupted
        }
        Err(_) => FetchedBytes::Missing,
    }
}

/// The Audiobookshelf client every cover of `server_url` shares: one agent, one
/// TLS connector, and one connection pool from the first cover to the last,
/// rebuilt only when the configured server changes.
fn audiobookshelf_client(server_url: &str) -> Option<mbv_audiobookshelf::AudiobookshelfClient> {
    type Held = Option<(String, mbv_audiobookshelf::AudiobookshelfClient)>;
    static CLIENT: std::sync::Mutex<Held> = std::sync::Mutex::new(None);
    let mut held = CLIENT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((url, client)) = held.as_ref()
        && url == server_url
    {
        return Some(client.clone());
    }
    let client = mbv_audiobookshelf::AudiobookshelfClient::new(server_url).ok()?;
    *held = Some((server_url.to_owned(), client.clone()));
    Some(client)
}

fn fetch_audiobookshelf_image(
    cache_key: &str,
    server_url: &str,
    api_key: &str,
    item_id: &str,
    rendition: &ImageRendition,
) -> FetchedBytes {
    if let Some(cached) = mbv_config::read_image_disk_cache(cache_key) {
        return FetchedBytes::Bytes(cached);
    }
    let Some(client) = audiobookshelf_client(server_url) else {
        return FetchedBytes::Missing;
    };
    let bound = mbv_audiobookshelf::AudiobookshelfClient::REQUEST_HARD_BOUND;
    let result = match rendition {
        // Each size class asks its own row width (design D10).
        ImageRendition::Row(row) => {
            client.row_cover_bounded(api_key, item_id, abs_row_cover_width(row), bound)
        }
        ImageRendition::Hero => client.cover_bounded(api_key, item_id, bound),
    };
    match result {
        Ok(bytes) => {
            mbv_config::write_image_disk_cache(cache_key, &bytes);
            FetchedBytes::Bytes(bytes)
        }
        Err(error)
            if matches!(
                error.class,
                mbv_audiobookshelf::AudiobookshelfFailureClass::Connectivity
                    | mbv_audiobookshelf::AudiobookshelfFailureClass::Unavailable
            ) =>
        {
            FetchedBytes::Interrupted
        }
        Err(_) => FetchedBytes::Missing,
    }
}

/// The cover width an Audiobookshelf row request asks for (design D10): twice
/// the painted box its size class names. The Square arm is a podcast cover and
/// the landscape/portrait arm a book cover, and the two ask different widths.
pub(in crate::app) fn abs_row_cover_width(row: &RowRendition) -> u32 {
    match (row.size, row.square) {
        (RowSize::Compact, false) => mbv_audiobookshelf::ROW_BOOK_COVER_WIDTH,
        (RowSize::Compact, true) => mbv_audiobookshelf::ROW_PODCAST_COVER_WIDTH,
        (RowSize::Large, false) => mbv_audiobookshelf::ROW_LARGE_BOOK_COVER_WIDTH,
        (RowSize::Large, true) => mbv_audiobookshelf::ROW_LARGE_PODCAST_COVER_WIDTH,
        (RowSize::Tile, _) => mbv_audiobookshelf::ROW_TILE_COVER_WIDTH,
    }
}

/// One plain image GET's agent, built once for the process (design D6): an
/// `Agent` owns the connection pool and the TLS connector, so a thumbnail
/// reuses the handshake of the one before it. A fresh agent per request would
/// keep no connection alive and pay a full TLS handshake for every image.
fn image_agent() -> &'static ureq::Agent {
    static AGENT: std::sync::OnceLock<ureq::Agent> = std::sync::OnceLock::new();
    AGENT.get_or_init(|| {
        mbv_net::native_tls_agent(
            mbv_net::HttpService::Emby,
            None,
            Some(std::time::Duration::from_secs(10)),
        )
    })
}

pub(in crate::app) fn fetch_url(url: &str) -> FetchedBytes {
    let response = match image_agent().get(url).call() {
        Ok(response) => response,
        Err(error) => return request_failure(&error),
    };
    let mut bytes = Vec::new();
    match response
        .into_body()
        .into_reader()
        .take(10 * 1024 * 1024)
        .read_to_end(&mut bytes)
    {
        Ok(_) => FetchedBytes::Bytes(bytes),
        Err(_) => FetchedBytes::Interrupted,
    }
}

/// A `Snapcast` artwork URL is absolute and needs no credentials, so this is a
/// plain GET: one URL per stream, whatever rendition the caller asks for.
fn fetch_snapcast_image(cache_key: &str, art_url: &str) -> FetchedBytes {
    if let Some(cached) = mbv_config::read_image_disk_cache(cache_key) {
        return FetchedBytes::Bytes(cached);
    }
    let bytes = match fetch_url(art_url) {
        FetchedBytes::Bytes(bytes) => bytes,
        FetchedBytes::Missing => return FetchedBytes::Missing,
        FetchedBytes::Interrupted => return FetchedBytes::Interrupted,
    };
    mbv_config::write_image_disk_cache(cache_key, &bytes);
    FetchedBytes::Bytes(bytes)
}

/// A `Subsonic` cover is a `getCoverArt` call, whose `item_id` is the cover id
/// the server names on the album's folder entry (design D13). A committed
/// client in hand is used as it is, so the cover shares the connection pool and
/// the TLS connector of the other Subsonic requests; without one the client is
/// built from the credential the request carries. Either client makes a fresh
/// salt for every request, so one cover is never fetched under a replayed
/// token, and the credential stays in the client.
fn fetch_subsonic_image(
    cache_key: &str,
    client: Option<mbv_subsonic::SubsonicClient>,
    server_url: &str,
    username: &str,
    password: &str,
    cover_id: &str,
    rendition: &ImageRendition,
) -> FetchedBytes {
    if let Some(cached) = mbv_config::read_image_disk_cache(cache_key) {
        return FetchedBytes::Bytes(cached);
    }
    let client = if let Some(client) = client {
        client
    } else {
        let auth = mbv_subsonic::SubsonicAuth::Password(password.to_owned());
        let Ok(client) = mbv_subsonic::SubsonicClient::new(server_url, username, &auth) else {
            return FetchedBytes::Missing;
        };
        client
    };
    let size = mbv_images::subsonic_cover_size(rendition);
    match client.cover_art(cover_id, size) {
        Ok(bytes) => {
            mbv_config::write_image_disk_cache(cache_key, &bytes);
            FetchedBytes::Bytes(bytes)
        }
        Err(mbv_subsonic::SubsonicError::Unreachable) => FetchedBytes::Interrupted,
        Err(_) => FetchedBytes::Missing,
    }
}

/// A status code is the server's answer; every other failure is no answer.
pub(in crate::app) fn request_failure(error: &ureq::Error) -> FetchedBytes {
    if matches!(error, ureq::Error::StatusCode(_)) {
        FetchedBytes::Missing
    } else {
        FetchedBytes::Interrupted
    }
}
