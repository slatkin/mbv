//! Library browsing over the Service clients (design D6).
//!
//! Kotlin sends one [`BrowseRequest`] as JSON and gets one [`BrowsePage`] back.
//! The request names a Service and optionally one of its libraries: with no
//! library the page lists the Service's own libraries, with one it lists that
//! library's items. Every page has the same shape whichever Service fills it,
//! so the Client paints one grid for all of them, and no Service HTTP protocol
//! is duplicated in Kotlin.
//!
//! Each Service is reached through the client of the crate that owns its
//! protocol, built from the setup `config.toml` holds plus the Service secret
//! Settings stored. Nothing here invents a request: the provider crate decides
//! the wire, and this module only maps its answer into rows. A Service that
//! lists everything in one call (Subsonic's folder, a feed's entries) answers
//! with the whole list, so `start` is 0 and `total` is that list's length.
//!
//! A row carries artwork only when the Service hands out a URL that
//! authenticates itself (Subsonic's cover art embeds the token and salt).
//! Emby's and Audiobookshelf's artwork needs a credential header, which a URL
//! in JSON cannot carry, so those rows leave `imageUrl` empty until a later row
//! serves the bytes over the bridge.

use mbv_emby_model::EmbyItem;
use mbv_queue::FeedKind;

use crate::error::BridgeError;
use crate::service::Service;

/// The items one page holds when the request names no limit.
const DEFAULT_LIMIT: usize = 50;

/// The most items one page returns, however large a limit the request asks for.
const MAX_LIMIT: usize = 200;

/// The artwork width a Subsonic cover URL asks for: the 2x row tile.
const COVER_WIDTH: u32 = 400;

/// The browse request Kotlin sends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BrowseRequest {
    /// The Service to browse.
    pub service: Service,
    /// The library to list the items of; `None` lists the Service's libraries.
    pub library: Option<String>,
    /// The index of the page's first item within the whole list.
    pub start: usize,
    /// The most items the page may hold.
    pub limit: usize,
}

/// The request as it arrives: the Service is a name until it is checked.
#[derive(Debug, serde::Deserialize)]
struct BrowseWire {
    service: String,
    #[serde(default)]
    library: Option<String>,
    #[serde(default)]
    start: Option<usize>,
    #[serde(default)]
    limit: Option<usize>,
}

/// One page of a Service's Library, as Kotlin receives it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BrowsePage {
    /// The Service's DTO spelling.
    pub service: &'static str,
    /// The index of the page's first item within the whole list.
    pub start: usize,
    /// How many items the whole list holds, of which this page is one slice.
    pub total: usize,
    /// The page's items, in the Service's own order.
    pub items: Vec<ServiceItem>,
}

/// One Library row: a library, a folder, or a playable item.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ServiceItem {
    /// The Service's own id for the item, which every later call names.
    pub id: String,
    /// The row's first line, as the Service spells it.
    pub title: String,
    /// The row's second line: an episode name, an author, or an album. Empty
    /// when the Service offers none.
    pub subtitle: String,
    /// What the item is, from this module's closed set of kinds.
    pub kind: &'static str,
    /// Whether selecting the row opens another page instead of playing it.
    pub is_folder: bool,
    /// A self-authenticating artwork URL, or empty (see the module docs).
    pub image_url: String,
}

/// The item kinds a row can carry. Kotlin switches on these, so the set is
/// closed and each Service's own taxonomy maps into it.
const KIND_FOLDER: &str = "folder";
const KIND_MOVIE: &str = "movie";
const KIND_SERIES: &str = "series";
const KIND_SEASON: &str = "season";
const KIND_EPISODE: &str = "episode";
const KIND_TRACK: &str = "track";
const KIND_ALBUM: &str = "album";
const KIND_ARTIST: &str = "artist";
const KIND_VIDEO: &str = "video";
const KIND_AUDIO: &str = "audio";
const KIND_BOOK: &str = "book";
const KIND_PODCAST: &str = "podcast";
const KIND_FEED: &str = "feed";
const KIND_ITEM: &str = "item";

/// Runs one browse call, returning the page JSON or the error envelope.
pub(crate) fn browse_json(text: &str) -> String {
    match BrowseRequest::parse(text).and_then(|request| page(&request)) {
        Ok(page) => page.to_json(),
        Err(error) => error.to_json(),
    }
}

impl BrowseRequest {
    /// Reads one request, or says why the text is not one.
    pub(crate) fn parse(text: &str) -> Result<Self, BridgeError> {
        let wire: BrowseWire = serde_json::from_str(text)
            .map_err(|error| BridgeError::request(format!("browse request: {error}")))?;
        let service = Service::parse(&wire.service).ok_or_else(|| {
            BridgeError::request(format!(
                "browse request: unknown Service {:?}",
                wire.service
            ))
        })?;
        Ok(Self {
            service,
            library: wire.library.filter(|library| !library.trim().is_empty()),
            start: wire.start.unwrap_or(0),
            limit: wire.limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT),
        })
    }
}

impl BrowsePage {
    /// The page as the UTF-8 JSON string the JNI method returns.
    pub(crate) fn to_json(&self) -> String {
        serde_json::to_string(self)
            // A record of a string, counts, and records of strings cannot fail.
            .unwrap_or_else(|_| String::from("{}"))
    }
}

/// The page one request asks for.
fn page(request: &BrowseRequest) -> Result<BrowsePage, BridgeError> {
    match request.service {
        Service::Emby => emby(request),
        Service::Audiobookshelf => audiobookshelf(request),
        Service::Subsonic => subsonic(request),
        Service::Feeds => feeds(request),
    }
}

/// One Service's stored secret, which every call to that Service carries.
fn secret(service: Service) -> Result<String, BridgeError> {
    service
        .secret_kind()
        .and_then(mbv_config::load_service_secret)
        .ok_or_else(|| BridgeError::unconfigured(service.name()))
}

/// A page of `items` that starts at item `start` of the whole list.
fn page_of(service: Service, start: usize, total: usize, items: Vec<ServiceItem>) -> BrowsePage {
    BrowsePage {
        service: service.name(),
        start,
        total,
        items,
    }
}

/// The Service's libraries when the request names none, else that library's
/// items.
fn emby(request: &BrowseRequest) -> Result<BrowsePage, BridgeError> {
    let config = mbv_config::load_config()?;
    let setup = config
        .emby_setup
        .clone()
        .ok_or_else(|| BridgeError::unconfigured(Service::Emby.name()))?;
    let token = secret(Service::Emby)?;
    let client = mbv_emby::EmbyClient::new(config).authenticate_service_setup_bounded(
        token,
        &setup,
        mbv_emby::EmbyClient::AUTHENTICATE_HARD_BOUND,
    )?;
    let Some(library) = request.library.as_deref() else {
        let views = client.get_views()?;
        let total = views.len();
        return Ok(page_of(
            Service::Emby,
            0,
            total,
            views.iter().map(item_of_emby).collect(),
        ));
    };
    let (items, total) = client.get_items_sorted(
        library,
        None,
        false,
        request.start,
        request.limit,
        "SortName",
        "Ascending",
    )?;
    Ok(page_of(
        Service::Emby,
        request.start,
        total,
        items.iter().map(item_of_emby).collect(),
    ))
}

/// One Emby library, folder, or item as a row.
fn item_of_emby(item: &EmbyItem) -> ServiceItem {
    let (title, second) = item.display_name_parts();
    ServiceItem {
        id: item.id.clone(),
        title,
        subtitle: second.unwrap_or_else(|| emby_subtitle(item)),
        kind: emby_kind(item),
        is_folder: item.is_folder,
        image_url: String::new(),
    }
}

/// The second line of an Emby row that has no second name: its album, then its
/// year, then its library kind.
fn emby_subtitle(item: &EmbyItem) -> String {
    if !item.album.is_empty() {
        return item.album.clone();
    }
    if item.production_year > 0 {
        return item.production_year.to_string();
    }
    item.collection_type.clone()
}

/// What one Emby item is, from the closed set of kinds.
fn emby_kind(item: &EmbyItem) -> &'static str {
    match item.item_type.as_str() {
        "Movie" => KIND_MOVIE,
        "Series" => KIND_SERIES,
        "Season" => KIND_SEASON,
        "Episode" => KIND_EPISODE,
        "Audio" => KIND_TRACK,
        "MusicAlbum" => KIND_ALBUM,
        "MusicArtist" => KIND_ARTIST,
        "Video" => KIND_VIDEO,
        "Book" => KIND_BOOK,
        _ if item.is_folder => KIND_FOLDER,
        _ => KIND_ITEM,
    }
}

/// The Audiobookshelf libraries, or the books or podcasts of one library.
///
/// The libraries come first either way: the library a request names decides
/// whether its items are books or podcasts, which are two separate endpoints.
/// Audiobookshelf also pages by page number, so the request's start index
/// divided by its limit names the page to fetch.
fn audiobookshelf(request: &BrowseRequest) -> Result<BrowsePage, BridgeError> {
    let config = mbv_config::load_config()?;
    let setup = config
        .audiobookshelf_setup
        .clone()
        .ok_or_else(|| BridgeError::unconfigured(Service::Audiobookshelf.name()))?;
    let key = secret(Service::Audiobookshelf)?;
    let client = mbv_audiobookshelf::AudiobookshelfClient::new(&setup.server_url)?;
    let bound = mbv_audiobookshelf::AudiobookshelfClient::REQUEST_HARD_BOUND;
    let libraries = client.libraries_bounded(&key, bound)?;
    let Some(library) = request.library.as_deref() else {
        let total = libraries.len();
        return Ok(page_of(
            Service::Audiobookshelf,
            0,
            total,
            libraries.into_iter().map(item_of_library).collect(),
        ));
    };
    let page = request.start / request.limit;
    let start = page * request.limit;
    let media_type = libraries
        .iter()
        .find(|candidate| candidate.id == library)
        .map(|candidate| candidate.media_type.clone())
        .unwrap_or_default();
    if media_type == "podcast" {
        let shows = client.podcast_shows_bounded(&key, library, page, request.limit, bound)?;
        return Ok(page_of(
            Service::Audiobookshelf,
            start,
            shows.total,
            shows.items.into_iter().map(item_of_show).collect(),
        ));
    }
    let books = client.books_bounded(&key, library, page, request.limit, bound)?;
    Ok(page_of(
        Service::Audiobookshelf,
        start,
        books.total,
        books.items.into_iter().map(item_of_book).collect(),
    ))
}

/// One Audiobookshelf library as a row.
fn item_of_library(library: mbv_audiobookshelf::AudiobookshelfLibrary) -> ServiceItem {
    ServiceItem {
        id: library.id,
        title: library.name,
        subtitle: library.media_type,
        kind: KIND_FOLDER,
        is_folder: true,
        image_url: String::new(),
    }
}

/// One Audiobookshelf podcast as a row.
fn item_of_show(show: mbv_audiobookshelf::AudiobookshelfShow) -> ServiceItem {
    ServiceItem {
        id: show.library_item_id,
        title: show.title,
        subtitle: show.author.unwrap_or_default(),
        kind: KIND_PODCAST,
        is_folder: true,
        image_url: String::new(),
    }
}

/// One Audiobookshelf book as a row.
fn item_of_book(book: mbv_audiobookshelf::AudiobookshelfBook) -> ServiceItem {
    ServiceItem {
        id: book.library_item_id,
        title: book.title,
        subtitle: book.author_display.unwrap_or_default(),
        kind: KIND_BOOK,
        is_folder: true,
        image_url: String::new(),
    }
}

/// The Subsonic Music folders, or the folders and tracks of one of them.
fn subsonic(request: &BrowseRequest) -> Result<BrowsePage, BridgeError> {
    let config = mbv_config::load_config()?;
    let setup = config
        .subsonic_setup
        .clone()
        .ok_or_else(|| BridgeError::unconfigured(Service::Subsonic.name()))?;
    let password = secret(Service::Subsonic)?;
    let auth = mbv_subsonic::SubsonicAuth::Password(password);
    let client = mbv_subsonic::SubsonicClient::new(&setup.server_url, &setup.username, &auth)?;
    let Some(library) = request.library.as_deref() else {
        let folders = client.music_folders()?;
        let total = folders.len();
        return Ok(page_of(
            Service::Subsonic,
            0,
            total,
            folders.into_iter().map(item_of_folder).collect(),
        ));
    };
    let children = client.directory(library)?;
    let total = children.len();
    Ok(page_of(
        Service::Subsonic,
        0,
        total,
        children
            .into_iter()
            .map(|child| item_of_child(&setup.server_url, &setup.username, &auth, child))
            .collect(),
    ))
}

/// One Subsonic Music folder as a row.
fn item_of_folder(folder: mbv_subsonic::MusicFolder) -> ServiceItem {
    ServiceItem {
        id: folder.id,
        title: folder.name.unwrap_or_default(),
        subtitle: String::new(),
        kind: KIND_FOLDER,
        is_folder: true,
        image_url: String::new(),
    }
}

/// One Subsonic folder child — a nested folder or a track — as a row.
fn item_of_child(
    server_url: &str,
    username: &str,
    auth: &mbv_subsonic::SubsonicAuth,
    child: mbv_subsonic::DirectoryChild,
) -> ServiceItem {
    let image_url = child
        .cover_art
        .as_deref()
        .map(|cover| mbv_subsonic::cover_art_url(server_url, username, auth, cover, COVER_WIDTH))
        .unwrap_or_default();
    ServiceItem {
        id: child.id,
        title: child.title.unwrap_or_default(),
        subtitle: child.artist.unwrap_or_default(),
        kind: if child.is_dir {
            KIND_FOLDER
        } else {
            KIND_TRACK
        },
        is_folder: child.is_dir,
        image_url,
    }
}

/// The configured Feed subscriptions, or the entries of one of them.
fn feeds(request: &BrowseRequest) -> Result<BrowsePage, BridgeError> {
    let config = mbv_config::load_config()?;
    let Some(url) = request.library.as_deref() else {
        let total = config.feeds.len();
        return Ok(page_of(
            Service::Feeds,
            0,
            total,
            config.feeds.iter().map(item_of_subscription).collect(),
        ));
    };
    let kind = config
        .feeds
        .iter()
        .find(|feed| feed.url == url)
        .map_or(KIND_VIDEO, |feed| feed_kind(feed.kind));
    let entries = mbv_feed::fetch_and_parse_rss(url)?;
    let total = entries.len();
    Ok(page_of(
        Service::Feeds,
        0,
        total,
        entries
            .into_iter()
            .map(|entry| item_of_entry(entry, kind))
            .collect(),
    ))
}

/// One Feed subscription as a row whose id is the feed's URL.
fn item_of_subscription(feed: &mbv_config::FeedSubscription) -> ServiceItem {
    ServiceItem {
        id: feed.url.clone(),
        title: feed.name.clone(),
        subtitle: feed_kind(feed.kind).to_string(),
        kind: KIND_FEED,
        is_folder: true,
        image_url: String::new(),
    }
}

/// What one Feed subscription's entries play as, in this module's kinds.
fn feed_kind(kind: FeedKind) -> &'static str {
    match kind {
        FeedKind::Audio => KIND_AUDIO,
        FeedKind::Video => KIND_VIDEO,
    }
}

/// One feed entry as a playable row. Its id is its link, which is what a later
/// call names it by; an entry without one falls back to its title.
fn item_of_entry(entry: mbv_feed::IdleFeedItem, kind: &'static str) -> ServiceItem {
    let id = entry.link.unwrap_or_else(|| entry.title.clone());
    ServiceItem {
        id,
        title: entry.title,
        subtitle: String::new(),
        kind,
        is_folder: false,
        image_url: String::new(),
    }
}

#[cfg(test)]
mod tests;
