//! Image cache, loading, and pixel processing.
//!
//! The `ImageCache` and per-Service cache-key helpers live here. It decodes and
//! caches pixels; the terminal image protocol and its placement live in
//! `mbv-tui-support`, and the Library and Queue panels own painting.

pub mod cache;
pub mod row;
pub mod title_overlay;
pub const QUEUE_CARD_PLACEHOLDER_KEY: &str = "__power_card_placeholder__";
pub static QUEUE_CARD_PLACEHOLDER_BYTES: &[u8] =
    include_bytes!("../../../assets/power-card-placeholder.webp");

#[must_use]
pub fn mem_key(cache_key: &str, suffix: &str) -> String {
    format!("{cache_key}@{suffix}")
}

/// A decoded image's pixel identity: an FNV-1a hash over its dimensions and
/// bytes, so a caller can tell a re-encode of the same pixels from a new one
/// without holding the pixels themselves.
#[must_use]
pub fn hash_image_bytes(img: &image::DynamicImage) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in img
        .width()
        .to_le_bytes()
        .iter()
        .chain(&img.height().to_le_bytes())
    {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    for byte in img.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Prefix shared by every Audiobookshelf-sourced cache key, used to filter
/// or clear Audiobookshelf entries from the image caches.
pub const AUDIOBOOKSHELF_CACHE_KEY_PREFIX: &str = "audiobookshelf:";

/// A cache key without its Audiobookshelf protocol suffix; other keys are
/// already identities.
pub(crate) fn cache_identity(key: &str) -> &str {
    if key.starts_with(AUDIOBOOKSHELF_CACHE_KEY_PREFIX) {
        key.rsplit_once(':').map_or(key, |(base, _)| base)
    } else {
        key
    }
}

/// Cache key for an Audiobookshelf cover under `server`, keyed by the
/// library item's `id` and the active protocol `suffix`.
#[must_use]
pub fn audiobookshelf_cover_cache_key(server: &str, id: &str, suffix: &str) -> String {
    format!("{AUDIOBOOKSHELF_CACHE_KEY_PREFIX}{server}:cover:{id}:{suffix}")
}

/// Cache key for an Audiobookshelf book cover. Distinct from the podcast
/// cover key (`:book:`, not `:cover:`) so a book and a podcast sharing an
/// id never share artwork state (book-browsing spec).
#[must_use]
pub fn audiobookshelf_book_cover_cache_key(server: &str, id: &str, suffix: &str) -> String {
    format!("{AUDIOBOOKSHELF_CACHE_KEY_PREFIX}{server}:bookcover:{id}:{suffix}")
}

/// Cache key for an Audiobookshelf cover as the Library hero draws it:
/// `{server}:hero:cover:{id}:{suffix}`, the plain cover key under a hero
/// scope.
///
/// The hero re-encodes the entry's protocol from a cover-fit crop of its
/// artwork box (`ensure_hero_cover_protocol`), so one entry can carry either
/// the hero's crop or a plain consumer's `Resize::Scale` — never both. Sharing
/// one key (the queue card paints the same show cover for a playing episode)
/// made each consumer take the other's `ThreadProtocol` on every frame, so the
/// hero fell back to the placeholder block and flashed. Emby's hero and card
/// keys are already distinct for the same reason (`{id}:Backdrop,Primary` vs
/// `{id}:P`).
#[must_use]
pub fn audiobookshelf_hero_cover_cache_key(server: &str, id: &str, suffix: &str) -> String {
    format!("{AUDIOBOOKSHELF_CACHE_KEY_PREFIX}{server}:hero:cover:{id}:{suffix}")
}

/// Hero-scoped sibling of [`audiobookshelf_book_cover_cache_key`], with the
/// same crop-vs-plain isolation as [`audiobookshelf_hero_cover_cache_key`].
#[must_use]
pub fn audiobookshelf_hero_book_cover_cache_key(server: &str, id: &str, suffix: &str) -> String {
    format!("{AUDIOBOOKSHELF_CACHE_KEY_PREFIX}{server}:hero:bookcover:{id}:{suffix}")
}

/// Cache key for an Emby card's primary image: the album key when `album_id`
/// is non-empty (audio tracks on the same album share one cache entry keyed
/// by album id), else the item key. Shared by the queue-card projection
/// (`src/app/state/projection/card.rs`) and MPRIS (`mbv-desktop::mpris`) so their
/// `mpris:artUrl` lookup can never drift from what the card projection
/// actually wrote to disk (issue #833).
#[must_use]
pub fn emby_card_cache_key(item_id: &str, album_id: &str) -> String {
    if album_id.is_empty() {
        format!("{item_id}:P")
    } else {
        format!("{album_id}:P")
    }
}

/// Cache key for landscape Emby queue-card artwork, isolated from Primary art
/// shared by MPRIS and other consumers.
#[must_use]
pub fn emby_queue_landscape_cache_key(item_id: &str) -> String {
    format!("{item_id}:QB")
}

/// Prefix of every `Snapcast` artwork cache key.
pub const SNAPCAST_CACHE_KEY_PREFIX: &str = "snapcast:";

/// Cache key for `Snapcast` artwork: `snapcast:{url_hash}`, where `{url_hash}`
/// is the identity of the absolute artwork URL the Snapserver reports for the
/// playing stream. The URL is its own identity (a new track reports a new
/// URL), so changed artwork never reuses old bytes, and hashing keeps the key
/// short and free of the URL's own separators.
#[must_use]
pub fn snapcast_art_cache_key(art_url: &str) -> String {
    format!("{SNAPCAST_CACHE_KEY_PREFIX}{:016x}", url_hash(art_url))
}

/// Prefix of every RSS/Atom feed artwork cache key.
pub const FEED_CACHE_KEY_PREFIX: &str = "feed:";

/// Cache key for a feed entry's thumbnail or channel cover: `feed:{url_hash}`,
/// where `{url_hash}` is the identity of the absolute HTTP(S) image URL the
/// feed declared. Hashing keeps the key short and free of URL separators, and
/// a feed whose URL carries a revision query (such as `?ts=...`) busts the
/// cache automatically.
#[must_use]
pub fn feed_art_cache_key(image_url: &str) -> String {
    format!("{FEED_CACHE_KEY_PREFIX}{:016x}", url_hash(image_url))
}

/// Prefix of every `Subsonic` artwork cache key, so a Service setup change can
/// drop them with the other Subsonic entries.
pub const SUBSONIC_CACHE_KEY_PREFIX: &str = "subsonic:";

/// The pixel size a `Subsonic` cover fetch asks for in a `Row` rendition: the
/// row width the other Services' square row covers ask for.
pub const SUBSONIC_ROW_COVER_SIZE: u32 = 128;

/// The pixel size a `Subsonic` cover fetch asks for in a `Hero` rendition: a
/// square large enough for the Hero artwork box at 2x, and still a cheap
/// transfer.
pub const SUBSONIC_HERO_COVER_SIZE: u32 = 600;

/// The `size` a `Subsonic` cover fetch asks for in one rendition (design D13).
#[must_use]
pub fn subsonic_cover_size(rendition: &ImageRendition) -> u32 {
    match rendition {
        ImageRendition::Row(_) => SUBSONIC_ROW_COVER_SIZE,
        ImageRendition::Hero => SUBSONIC_HERO_COVER_SIZE,
    }
}

/// Cache key for a `Subsonic` cover: `subsonic:{library_id}:{cover_id}:{size}`
/// (design D13). Only the server's own ids and the requested size enter, so no
/// credential, token, or salt reaches the key or a log that names it.
#[must_use]
pub fn subsonic_cover_cache_key(library_id: &str, cover_id: &str, size: u32) -> String {
    format!("{SUBSONIC_CACHE_KEY_PREFIX}{library_id}:{cover_id}:{size}")
}

/// Prefix of every OPDS cover cache key, so a Service setup change can drop
/// them with the entries of the catalog they came from.
pub const OPDS_CACHE_KEY_PREFIX: &str = "opds:";

/// Cache key for an OPDS book's cover: `opds:{url_hash}`, where `{url_hash}` is
/// the identity of the absolute cover URL the feed resolved (change
/// `add-opds-ebook-reader`, design D4). The URL is its own identity, so a
/// re-hosted cover never reuses the old bytes, and hashing keeps the key short
/// and free of the URL's own separators. No credential reaches the key.
#[must_use]
pub fn opds_cover_cache_key(cover_href: &str) -> String {
    format!("{OPDS_CACHE_KEY_PREFIX}{:016x}", url_hash(cover_href))
}

/// Prefix of every Filesystem cover cache key, so the entries of a folder that
/// left the configuration can be dropped together.
pub const FILESYSTEM_CACHE_KEY_PREFIX: &str = "fs:";

/// The pixel size a Filesystem cover request asks for in a `Row` rendition: the
/// row width the other Services' square row covers ask for. The file is read
/// whole and resized by the shared decode path, so the size separates one
/// rendition's entry from another's.
pub const FILESYSTEM_ROW_COVER_SIZE: u32 = 128;

/// The pixel size a Filesystem cover request asks for in a `Hero` rendition.
pub const FILESYSTEM_HERO_COVER_SIZE: u32 = 600;

/// The `size` a Filesystem cover request asks for in one rendition (change
/// `add-filesystem-service`, design D4).
#[must_use]
pub fn filesystem_cover_size(rendition: &ImageRendition) -> u32 {
    match rendition {
        ImageRendition::Row(_) => FILESYSTEM_ROW_COVER_SIZE,
        ImageRendition::Hero => FILESYSTEM_HERO_COVER_SIZE,
    }
}

/// Cache key for a Filesystem cover: `fs:{absolute path}:{size}` (change
/// `add-filesystem-service`, design D4). The path is the file the loader reads —
/// an album folder's image or the track whose tags carry the picture — so a
/// replaced image is a new key only when its path changes.
#[must_use]
pub fn filesystem_cover_cache_key(path: &str, size: u32) -> String {
    format!("{FILESYSTEM_CACHE_KEY_PREFIX}{path}:{size}")
}

/// The infix opening a Series artwork key: `{id}{SERIES_IMAGE_CACHE_KEY_INFIX}{types}`.
/// No other cache-key namespace uses it, which is what lets the image-completion
/// gate recognise the whole Series family from the key alone.
///
/// Owned by `mbv-ui-model` (the hero policy formats the same key), re-exported
/// here so the shell's image layer keeps importing it from the image crate.
pub use mbv_ui_model::library_hero::producers::SERIES_IMAGE_CACHE_KEY_INFIX;

/// Cache key for Series artwork under the `{id}:ser:{types}` scheme.
/// Shared by the panel's Emby artwork projection and shell-side
/// prefetch/loading lookups so they cannot format the key differently and
/// silently miss each other's cache entries. Formats only;
/// chain ownership stays with the callers. Owned by `mbv-ui-model`.
pub use mbv_ui_model::library_hero::producers::series_image_cache_key;
pub struct CachedImage {
    /// The decoded image. `None` for a fetch that resolved without artwork,
    /// and for every fetch a [`ImageDecode::SourceOnly`] Client keeps (design
    /// D14): such an entry holds only `source`. Read it only where pixels are
    /// needed; readiness and size go through [`CachedImage::has_art`] and
    /// [`CachedImage::dimensions`].
    pub img: Option<image::DynamicImage>,
    /// The bytes `img` decoded from, as the server sent them. `Some` for a
    /// fetched image, `None` for an entry the app derived itself (a composed
    /// title overlay, the bundled placeholder) or a fetch with no artwork.
    pub source: Option<SourceImage>,
    /// The hero artwork box (cells) the current protocols were built from
    /// (task 5.10, design D5's cover fit): the panel hero projection
    /// `resize_to_fill`s the source to the box's pixel size before encoding,
    /// keyed by the box, so a box change rebuilds the protocol at the new
    /// size. `None` for every non-hero cache entry (plain `Resize::Scale`).
    pub cover_box: Option<(u16, u16)>,
    /// Cache identity of the Logo applied to the current hero protocols.
    /// `None` means the base-only protocol is valid (including pending/failed
    /// Logo fetches).
    pub applied_logo_key: Option<String>,
}

impl CachedImage {
    /// An entry for a fetch that resolved with no image.
    #[cfg(any(test, feature = "test"))]
    #[must_use]
    pub fn empty() -> Self {
        Self {
            img: None,
            source: None,
            cover_box: None,
            applied_logo_key: None,
        }
    }

    /// Whether the entry holds art a surface can show: the decoded image in a
    /// pixel Client, the source bytes in a source-only Client (design D14). A
    /// fetch that resolved without art holds neither.
    #[must_use]
    pub fn has_art(&self) -> bool {
        self.img.is_some() || self.source.is_some()
    }

    /// The art's pixel size: the decoded image's, else the size the source
    /// header declares. `None` when the entry holds no art.
    #[must_use]
    pub fn dimensions(&self) -> Option<(u32, u32)> {
        self.img
            .as_ref()
            .map(image::GenericImageView::dimensions)
            .or_else(|| self.source.as_ref().map(|source| source.dimensions))
    }
}

/// What a fetched image keeps (design D14). A Client chooses it once, when it
/// builds its `App`, and the image fetch path applies it to every fetch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageDecode {
    /// Decode the bytes to pixels. The TUI paints them through its terminal
    /// protocols, which need the pixels.
    Pixels,
    /// Keep the source bytes and read the size from the header; decode no
    /// pixels. The GUI paints the server's bytes, so it holds no decoded
    /// image.
    SourceOnly,
}

/// An image exactly as the server sent it: its bytes, the MIME type those
/// bytes declare, and the size the header declares. A Client that paints no
/// terminal protocol hands these to its own image pipeline unchanged, so the
/// pixels it shows are the pixels the terminal protocols decode.
///
/// The bytes are shared, so cloning a source — the cache hands one out on every
/// `mbv-art` load, and a Hero projection clones its own per frame — costs a
/// refcount and copies no image.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceImage {
    pub bytes: std::sync::Arc<[u8]>,
    pub mime: &'static str,
    /// The pixel size the header of `bytes` declares, read without decoding
    /// the pixels.
    pub dimensions: (u32, u32),
}

impl SourceImage {
    /// The image `bytes` hold, or `None` when they are not a recognised image
    /// format or their header declares no size. Reads the header only.
    #[must_use]
    pub fn sniff(bytes: impl Into<std::sync::Arc<[u8]>>) -> Option<Self> {
        let bytes: std::sync::Arc<[u8]> = bytes.into();
        let reader = image::ImageReader::new(std::io::Cursor::new(&bytes))
            .with_guessed_format()
            .ok()?;
        let mime = reader.format()?.to_mime_type();
        let dimensions = reader.into_dimensions().ok()?;
        Some(Self {
            bytes,
            mime,
            dimensions,
        })
    }
}

/// What a card-image fetch concluded (invariant 27).
#[derive(Debug)]
pub enum ImageFetchOutcome {
    Image {
        /// The decoded image, `None` when the fetch kept the source only
        /// ([`ImageDecode::SourceOnly`]).
        img: Option<image::DynamicImage>,
        source: SourceImage,
    },
    /// The server answered and no usable image exists. Final.
    Empty,
    /// No answer: a timeout, a transport failure, or no client yet. This says
    /// nothing about whether art exists, so the key stays open to a retry.
    Interrupted,
}

/// Prefix of every row-rendition cache key (design D6): row images have their
/// own memory LRU and their own pending queue.
pub const ROW_IMAGE_CACHE_KEY_PREFIX: &str = "row:";

/// Whether `key` names a row-rendition image.
#[must_use]
pub fn is_row_cache_key(key: &str) -> bool {
    key.starts_with(ROW_IMAGE_CACHE_KEY_PREFIX)
}

/// Cache key for an Emby row image (design D6, D10):
/// `row:{item_id}:{type}:{tag}`, or `row:{item_id}:untagged` when the item
/// declares no tag in the row chain, with the size class's suffix when it is
/// not Compact.
#[must_use]
pub fn emby_row_cache_key(item_id: &str, image: Option<&RowEmbyImage>, size: RowSize) -> String {
    let suffix = size.cache_key_suffix();
    image.map_or_else(
        || format!("{ROW_IMAGE_CACHE_KEY_PREFIX}{item_id}:untagged{suffix}"),
        |image| {
            format!(
                "{ROW_IMAGE_CACHE_KEY_PREFIX}{item_id}:{}:{}{suffix}",
                image.kind, image.tag
            )
        },
    )
}

/// Prefix of every Audiobookshelf row cache key (design D6), so a Service
/// setup change can drop them with the other Audiobookshelf entries.
pub const ABS_ROW_CACHE_KEY_PREFIX: &str = "row:abs:";

/// Cache key for an Audiobookshelf row cover (design D6, D10):
/// `row:abs:{server_hash}:{library_item_id}:{updated_at}`, where
/// `{updated_at}` is the library item's update time in milliseconds (`0` when
/// the catalog has none), followed by the size class's suffix when it is not
/// Compact. A cover upload updates the item, so a new update time makes a new
/// key and changed art never reuses old bytes.
#[must_use]
pub fn abs_row_cache_key(
    server_url: &str,
    library_item_id: &str,
    updated_at_ms: u64,
    size: RowSize,
) -> String {
    format!(
        "{ABS_ROW_CACHE_KEY_PREFIX}{:016x}:{library_item_id}:{updated_at_ms}{}",
        url_hash(server_url),
        size.cache_key_suffix()
    )
}

/// A stable, compact URL identity for a cache key (design D6's `server_hash`):
/// FNV-1a over the URL, so the key stays short and holds none of the URL's own
/// separators.
fn url_hash(url: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in url.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// A pending card-image fetch, queued when the in-flight limit is reached.
pub struct ImageFetchReq {
    pub cache_key: String,
    pub item_id: String,
    pub series_id: String,
    pub types: Vec<String>,
    pub source: ImageSource,
    /// The size and cache namespace the request asks for (design D6).
    pub rendition: ImageRendition,
}

/// The size and cache namespace one fetch asks for (design D6). A `Hero`
/// request fetches the large shared image under its source's own key; a `Row`
/// request fetches the small row image under a `row:` key.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum ImageRendition {
    #[default]
    Hero,
    Row(RowRendition),
}

/// The painted size class of a `Row` request (design D10): the width its image
/// is requested at, and the cache-key suffix that keeps one class's bytes out
/// of another's.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RowSize {
    /// The Compact layout's row box: the smallest request, and the key suffix
    /// none, so its requests and keys stay as they were before the class
    /// existed.
    #[default]
    Compact,
    /// The Large layout's row box.
    Large,
    /// A Thumbnails grid tile's art box.
    Tile,
}

impl RowSize {
    /// The cache-key suffix that isolates one size class's entries from
    /// another's: none for Compact, `:L` for Large, and `:T` for Tile.
    #[must_use]
    pub fn cache_key_suffix(self) -> &'static str {
        match self {
            Self::Compact => "",
            Self::Large => ":L",
            Self::Tile => ":T",
        }
    }
}

/// The resolved data of one `Row` request (design D6, D10): the painted size
/// class and declared artwork arm that size the request, and the Emby image
/// kind the item declares a tag for, when it declares one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowRendition {
    /// The painted size class the request serves (design D10).
    pub size: RowSize,
    /// Whether the item's declared artwork arm is Square. The request asks for
    /// a square image (the painted row box's 2x on both sides) instead of the
    /// landscape/portrait 2x width.
    pub square: bool,
    /// The one Emby image kind to request with its declared tag. `None`
    /// requests the whole `types` chain untagged.
    pub emby: Option<RowEmbyImage>,
}

/// One Emby image kind and the tag the item declares for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowEmbyImage {
    pub kind: String,
    pub tag: String,
}

#[derive(Clone)]
pub enum ImageSource {
    Emby,
    Audiobookshelf {
        server_url: String,
        api_key: String,
    },
    /// Artwork a `Snapcast` stream reports as an absolute URL: a plain,
    /// unauthenticated GET, keyed by [`snapcast_art_cache_key`].
    Snapcast {
        art_url: String,
    },
    /// Artwork or thumbnail an RSS/Atom feed declares as an absolute HTTP(S)
    /// URL: a plain, unauthenticated GET, keyed by [`feed_art_cache_key`].
    Feed {
        image_url: String,
    },
    /// A `Subsonic` cover (`getCoverArt`, design D13): the Service credential
    /// travels in-process, as the Audiobookshelf key does, and reaches no cache
    /// key and no log line.
    Subsonic {
        server_url: String,
        username: String,
        password: String,
    },
    /// An OPDS book's cover (change `add-opds-ebook-reader`, design D4): the
    /// `cover_href` the feed resolved is an ordinary authenticated GET on the
    /// catalog's own client, so the request's `item_id` carries that absolute
    /// URL and the fetch rides the committed `OpdsClient`, whose credential
    /// stays in-process with it.
    Opds,
    /// A Filesystem album folder's cover image (change
    /// `add-filesystem-service`, design D4): the coordinator's `album_cover`
    /// answered this path, so the loader reads the file's bytes as they are.
    /// The read runs on the fetch's worker thread, never on the core thread.
    File {
        path: String,
    },
    /// The picture embedded in a Filesystem track's tags (change
    /// `add-filesystem-service`, design D4): the loader opens `track` and takes
    /// the `CoverFront` picture first and the first picture otherwise, so the
    /// source carries the path alone and the choice stays in one place.
    EmbeddedPicture {
        track: String,
    },
}

/// The word a credential renders as.
const REDACTED: &str = "<redacted>";

/// No credential renders: the `Subsonic` password and the Audiobookshelf key
/// print as [`REDACTED`], as the Service clients' own `Debug` renderings do.
impl std::fmt::Debug for ImageSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Emby => f.write_str("Emby"),
            Self::Audiobookshelf { server_url, .. } => f
                .debug_struct("Audiobookshelf")
                .field("server_url", server_url)
                .field("api_key", &REDACTED)
                .finish_non_exhaustive(),
            Self::Snapcast { art_url } => f
                .debug_struct("Snapcast")
                .field("art_url", art_url)
                .finish(),
            Self::Feed { image_url } => f
                .debug_struct("Feed")
                .field("image_url", image_url)
                .finish(),
            Self::Subsonic {
                server_url,
                username,
                ..
            } => f
                .debug_struct("Subsonic")
                .field("server_url", server_url)
                .field("username", username)
                .field("password", &REDACTED)
                .finish_non_exhaustive(),
            Self::Opds => f.write_str("Opds"),
            Self::File { path } => f.debug_struct("File").field("path", path).finish(),
            Self::EmbeddedPicture { track } => f
                .debug_struct("EmbeddedPicture")
                .field("track", track)
                .finish(),
        }
    }
}

/// Cover fit for a hero artwork box (design D5, task 5.4): the decoded
/// source image is scaled to cover the box's pixel size and centre-cropped,
/// so the box shows no margin; painting then uses the existing
/// `Resize::Scale`. The box's size comes from the panel's paint-free
/// `hero_artwork_box` (task 5.5); the shell projection that calls this is
/// keyed by the box (task 5.10, the hero protocol projection).
#[must_use]
pub fn cover_fill_hero_box(
    source: &image::DynamicImage,
    box_w: u32,
    box_h: u32,
) -> image::DynamicImage {
    let (w, h) = (box_w.max(1), box_h.max(1));
    source.resize_to_fill(w, h, image::imageops::FilterType::Lanczos3)
}

/// Logo decoration geometry, as percentages of the landscape hero bitmap
/// (design D3): contain-fit within 60% width / 20% height, then placed at a 5%
/// top-left inset clamped so the resized Logo stays inside the artwork.
const LOGO_MAX_WIDTH_PERCENT: u32 = 60;
const LOGO_MAX_HEIGHT_PERCENT: u32 = 20;
const LOGO_INSET_PERCENT: f32 = 5.0;

fn rounded_dimension(value: f32) -> u32 {
    value.to_string().parse().unwrap_or(u32::MAX)
}

/// Decorate an already cover-fitted landscape bitmap with a transparent Logo.
/// The Logo is contain-fitted into the prescribed bounds, then source-over
/// composited at the rounded, clamped inset.
#[must_use]
pub fn composite_landscape_logo(
    base: &image::DynamicImage,
    logo: &image::DynamicImage,
) -> image::DynamicImage {
    use image::GenericImageView;
    let mut base = base.to_rgba8();
    let (base_w, base_h) = base.dimensions();
    let max_w = ((base_w * LOGO_MAX_WIDTH_PERCENT) / 100).max(1);
    let max_h = ((base_h * LOGO_MAX_HEIGHT_PERCENT) / 100).max(1);
    let logo = logo.resize(max_w, max_h, image::imageops::FilterType::Lanczos3);
    let (logo_w, logo_h) = logo.dimensions();
    let inset_percent = LOGO_INSET_PERCENT / 100.0;
    let base_width_f32 = f32::from(u16::try_from(base_w).unwrap_or(u16::MAX));
    let base_height_f32 = f32::from(u16::try_from(base_h).unwrap_or(u16::MAX));
    let inset_x = rounded_dimension((base_width_f32 * inset_percent).round())
        .min(base_w.saturating_sub(logo_w));
    let inset_y = rounded_dimension((base_height_f32 * inset_percent).round())
        .min(base_h.saturating_sub(logo_h));
    image::imageops::overlay(
        &mut base,
        &logo.to_rgba8(),
        i64::from(inset_x),
        i64::from(inset_y),
    );
    image::DynamicImage::ImageRgba8(base)
}

impl std::fmt::Debug for CachedImage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CachedImage").finish_non_exhaustive()
    }
}

impl std::fmt::Debug for ImageFetchReq {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ImageFetchReq").finish_non_exhaustive()
    }
}
