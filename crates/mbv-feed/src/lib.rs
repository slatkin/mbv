//! Feed fetching, parsing, and entry state for the Feeds Service.
//!
//! RSS/Atom fetch-and-parse, `YouTube` channel URL resolution, and the keyed
//! `FeedEntryStore` live here. `FeedEntry` queue snapshots are defined in `mbv-queue`;
//! playback of entries belongs to the Player owner, not this crate.

use mbv_emby_model::TICKS_PER_SECOND;
use mbv_queue::FeedEntry;
use mbv_queue::FeedKind;
use mbv_text::html::decode_entities;

mod date;
mod error;
mod platform;
mod url;
#[doc(inline)]
pub use self::date::parse_pub_date_secs;
#[doc(inline)]
pub use self::error::FeedError;
#[doc(inline)]
pub use self::platform::FeedPlatform;

fn fetch_feed_body(url: &str) -> Result<String, FeedError> {
    tls_agent(None)
        .get(url)
        .call()
        .map_err(FeedError::http)?
        .body_mut()
        .read_to_string()
        .map_err(|e| FeedError::read_body("Failed to read response body", e))
}

/// ureq's TLS provider defaults to rustls and is never picked up
/// automatically from the `native-tls` feature flag — it must be selected
/// explicitly on the agent's config, or `https://` requests fail with "no
/// TLS backend is configured".
fn tls_agent(global_timeout: Option<std::time::Duration>) -> ureq::Agent {
    mbv_net::native_tls_agent(mbv_net::HttpService::Feeds, None, global_timeout)
}
pub fn normalize_feed_url(input: &str) -> Result<String, FeedError> {
    let Some((host, path_and_query)) = url::host_and_path(input) else {
        return Ok(input.to_string());
    };
    if !matches!(host, "youtube.com" | "www.youtube.com" | "m.youtube.com") {
        return Ok(input.to_string());
    }

    let (path, query) = url::split_query(path_and_query);
    if path == "/feeds/videos.xml"
        && query.split('&').any(|param| {
            param
                .strip_prefix("channel_id=")
                .is_some_and(|id| !id.is_empty())
        })
    {
        return Ok(input.to_string());
    }

    // Channel IDs are conventionally prefixed "UC" and appear directly in the
    // URL, so that form rewrites with no network call; `@handle`, `/c/`, and
    // `/user/` URLs don't carry the channel ID and need the channel page
    // scraped for its canonical feed link.
    let segments: Vec<&str> = path.trim_matches('/').split('/').collect();
    match segments.as_slice() {
        ["channel", id] if id.starts_with("UC") => {
            return Ok(format!(
                "https://www.youtube.com/feeds/videos.xml?channel_id={id}"
            ));
        }
        [handle] if handle.starts_with('@') && handle.len() > 1 => {}
        ["c" | "user", name] if !name.is_empty() => {}
        _ => return Err(FeedError::invalid_youtube_url()),
    }

    let body = tls_agent(None)
        .get(input)
        .call()
        .map_err(FeedError::youtube_resolve)?
        .body_mut()
        .read_to_string()
        .map_err(|e| FeedError::read_body("Failed to read YouTube channel page", e))?;
    extract_rss_link(&body).ok_or_else(FeedError::missing_youtube_feed)
}

/// Tags matching `<link ...>` in `text`, in order, as their inner text
/// (without the enclosing `<link`/`>`).
fn link_tags(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = text;
    std::iter::from_fn(move || {
        let pos = rest.find("<link")?;
        let tag = &rest[pos..];
        let len = tag.find('>')?;
        let tag_text = &tag[..len];
        rest = &tag[len + 1..];
        Some(tag_text)
    })
}

fn extract_rss_link(body: &str) -> Option<String> {
    link_tags(body).find_map(|tag| {
        if extract_attribute(tag, "rel").as_deref() == Some("alternate")
            && extract_attribute(tag, "type").as_deref() == Some("application/rss+xml")
        {
            extract_attribute(tag, "href")
        } else {
            None
        }
    })
}

pub fn fetch_and_parse_rss(url: &str) -> Result<Vec<IdleFeedItem>, FeedError> {
    let body = fetch_feed_body(url)?;

    let mut items = Vec::new();

    if let Some(start) = body.find("<item>") {
        let rest = &body[start..];
        for item_match in rest.split("<item>").skip(1) {
            let title =
                extract_tag(item_match, "title").map(|t| mbv_text::text_safety::strip_emoji(&t));
            let link = extract_tag(item_match, "link");
            if let Some(title) = title {
                items.push(IdleFeedItem { title, link });
            }
        }
    }

    if items.is_empty()
        && let Some(start) = body.find("<entry>")
    {
        let rest = &body[start..];
        for entry_match in rest.split("<entry>").skip(1) {
            let title =
                extract_tag(entry_match, "title").map(|t| mbv_text::text_safety::strip_emoji(&t));
            let link = extract_atom_link(entry_match);
            if let Some(title) = title {
                items.push(IdleFeedItem { title, link });
            }
        }
    }

    Ok(items)
}

/// One fetched feed document: the feed's own title, and its playable entries.
#[derive(Debug)]
pub struct FetchedFeed {
    /// The feed's title: the RSS `channel`'s, or the Atom feed's. Empty when
    /// the document carries none. An add that holds no name stores this as
    /// the subscription's display name.
    pub title: String,
    /// The document's entries, in document order.
    pub entries: Vec<FeedEntry>,
}

/// Fetch an RSS/Atom feed and parse each `<item>`/`<entry>` into a
/// [`FeedEntry`] (guid, title, enclosure URL, MIME type, duration → ticks,
/// publish date). Sibling of `fetch_and_parse_rss` (#471); the idle-feed
/// path keeps its lean `IdleFeedItem` shape. Entries without any playable
/// source are skipped.
///
/// `subscription_kind` is the subscription's `FeedKind` used as the
/// canonical fallback when enclosure MIME is absent or unrecognized.
/// `feed_id` is the stable identity for the keyed feed-entry state store
/// (#492); typically the normalized subscription URL.
pub fn fetch_and_parse_entries(
    url: &str,
    subscription_kind: FeedKind,
    feed_id: &str,
) -> Result<Vec<FeedEntry>, FeedError> {
    fetch_and_parse_feed(url, subscription_kind, feed_id).map(|feed| feed.entries)
}

/// Fetch an RSS/Atom feed as [`fetch_and_parse_entries`] does, and read the
/// feed's own title with the entries. The subscription add reads the title, so
/// an add with an empty name needs no second request.
pub fn fetch_and_parse_feed(
    url: &str,
    subscription_kind: FeedKind,
    feed_id: &str,
) -> Result<FetchedFeed, FeedError> {
    let body = fetch_feed_body(url)?;
    let mut entries = parse_rss_entries(&body, subscription_kind, feed_id);
    if entries.is_empty() {
        entries = parse_atom_entries(&body, subscription_kind, feed_id);
    }
    Ok(FetchedFeed {
        title: parse_feed_title(&body),
        entries,
    })
}

/// The feed's own title: the first `<title>` of the document, which is the
/// RSS `channel`'s or the Atom feed's, because both precede every entry. Empty
/// when the document carries none.
fn parse_feed_title(body: &str) -> String {
    extract_tag(body, "title")
        .map(|title| mbv_text::text_safety::strip_emoji(&title))
        .unwrap_or_default()
}

fn parse_rss_entries(body: &str, subscription_kind: FeedKind, feed_id: &str) -> Vec<FeedEntry> {
    let mut entries = Vec::new();
    let Some(start) = body.find("<item>") else {
        return entries;
    };
    let channel_image = extract_rss_channel_image(&body[..start]);
    for item in body[start..].split("<item>").skip(1) {
        let Some(title) =
            extract_tag(item, "title").map(|t| mbv_text::text_safety::strip_emoji(&t))
        else {
            continue;
        };
        let link = extract_tag(item, "link");
        let enclosure = extract_enclosure(item);
        let enclosure_url = enclosure.as_ref().map(|(url, _)| url.clone());
        let mime_type = enclosure.and_then(|(_, mime)| mime);
        let Some(source) = enclosure_url.as_deref().or(link.as_deref()) else {
            continue;
        };
        let guid = extract_tag(item, "guid").unwrap_or_else(|| source.to_string());
        let duration_ticks = extract_tag(item, "itunes:duration")
            .and_then(|d| duration_secs(&d))
            .map(|secs| secs * TICKS_PER_SECOND as u64);
        let pub_date_secs = extract_tag(item, "pubDate").and_then(|d| parse_pub_date_secs(&d));
        let image_url = extract_entry_image(item).or_else(|| channel_image.clone());
        entries.push(FeedEntry {
            guid,
            title,
            enclosure_url,
            link,
            mime_type,
            duration_ticks,
            pub_date_secs,
            feed_kind: Some(subscription_kind),
            feed_id: Some(feed_id.to_string()),
            position_ticks: 0,
            played: false,
            image_url,
        });
    }
    entries
}

fn parse_atom_entries(body: &str, subscription_kind: FeedKind, feed_id: &str) -> Vec<FeedEntry> {
    let mut entries = Vec::new();
    let Some(start) = body.find("<entry>") else {
        return entries;
    };
    let feed_image = extract_atom_feed_image(&body[..start]);
    for entry in body[start..].split("<entry>").skip(1) {
        let Some(title) =
            extract_tag(entry, "title").map(|t| mbv_text::text_safety::strip_emoji(&t))
        else {
            continue;
        };
        let link = extract_atom_link(entry);
        let enclosure = extract_atom_enclosure(entry);
        let enclosure_url = enclosure.as_ref().map(|(url, _)| url.clone());
        let mime_type = enclosure.as_ref().and_then(|(_, mime)| mime.clone());
        let Some(source) = enclosure_url.as_deref().or(link.as_deref()) else {
            continue;
        };
        let guid = extract_tag(entry, "id").unwrap_or_else(|| source.to_string());
        let duration_ticks = extract_tag(entry, "itunes:duration")
            .or_else(|| extract_tag(entry, "duration"))
            .and_then(|d| duration_secs(&d))
            .map(|secs| secs * TICKS_PER_SECOND as u64);
        let pub_date_secs = extract_tag(entry, "published")
            .or_else(|| extract_tag(entry, "updated"))
            .and_then(|d| parse_pub_date_secs(&d));
        let image_url = extract_entry_image(entry).or_else(|| feed_image.clone());
        entries.push(FeedEntry {
            guid,
            title,
            enclosure_url,
            link,
            mime_type,
            duration_ticks,
            pub_date_secs,
            feed_kind: Some(subscription_kind),
            feed_id: Some(feed_id.to_string()),
            position_ticks: 0,
            played: false,
            image_url,
        });
    }
    entries
}

/// Extract a channel-level cover URL from an RSS `<channel>` header (before the
/// first `<item>`): `<itunes:image href="..."/>` first, then `<image><url>`.
fn extract_rss_channel_image(header: &str) -> Option<String> {
    extract_tag_attribute(header, "<itunes:image", "href")
        .or_else(|| extract_rss_image_block_url(header))
        .filter(|url| is_http_url(url))
}

/// Extract `<url>...</url>` inside an RSS `<image>...</image>` block.
fn extract_rss_image_block_url(header: &str) -> Option<String> {
    let start = header.find("<image>")? + "<image>".len();
    let end = header[start..].find("</image>")?;
    extract_tag(&header[start..start + end], "url")
}

/// Extract a feed-level image URL from an Atom `<feed>` header (before the
/// first `<entry>`): `<logo>` first, then `<icon>`.
fn extract_atom_feed_image(header: &str) -> Option<String> {
    extract_tag(header, "logo")
        .or_else(|| extract_tag(header, "icon"))
        .filter(|url| is_http_url(url))
}

/// Extract an item/entry-level thumbnail or artwork URL: `<media:thumbnail>`,
/// `<itunes:image>`, or an image `<media:content>`.
fn extract_entry_image(entry: &str) -> Option<String> {
    extract_tag_attribute(entry, "<media:thumbnail", "url")
        .or_else(|| extract_tag_attribute(entry, "<itunes:image", "href"))
        .or_else(|| extract_media_content_image(entry))
        .filter(|url| is_http_url(url))
}

/// Extract `attr` from the first self-closing or opening tag matching
/// `tag_prefix` (e.g. `<media:thumbnail` or `<itunes:image`).
fn extract_tag_attribute(text: &str, tag_prefix: &str, attr: &str) -> Option<String> {
    let mut rest = text;
    while let Some(pos) = rest.find(tag_prefix) {
        let tag = &rest[pos..];
        let len = tag.find('>')?;
        let tag_text = &tag[..len];
        rest = &tag[len + 1..];
        if let Some(value) = extract_attribute(tag_text, attr) {
            return Some(value);
        }
    }
    None
}

/// Extract `url` from the first `<media:content ...>` whose `medium="image"`
/// or whose `type` begins with `image/`.
fn extract_media_content_image(text: &str) -> Option<String> {
    let mut rest = text;
    while let Some(pos) = rest.find("<media:content") {
        let tag = &rest[pos..];
        let len = tag.find('>')?;
        let tag_text = &tag[..len];
        rest = &tag[len + 1..];
        let is_image = extract_attribute(tag_text, "medium").as_deref() == Some("image")
            || extract_attribute(tag_text, "type")
                .as_deref()
                .is_some_and(|mime| mime.starts_with("image/"));
        if is_image && let Some(url) = extract_attribute(tag_text, "url") {
            return Some(url);
        }
    }
    None
}

/// Whether `url` is a plain HTTP(S) image URL worth fetching.
fn is_http_url(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}

/// The first `<enclosure ...>` element's `url` and `type` attributes
/// (RSS), sanitized. None when no enclosure parses.
fn extract_enclosure(text: &str) -> Option<(String, Option<String>)> {
    let mut rest = text;
    while let Some(pos) = rest.find("<enclosure") {
        let tag = &rest[pos..];
        let len = tag.find('>')?;
        let tag_text = &tag[..len];
        rest = &tag[len + 1..];
        if let Some(url) = extract_attribute(tag_text, "url") {
            return Some((url, extract_attribute(tag_text, "type")));
        }
    }
    None
}

/// The first Atom `<link rel="enclosure">` element's `href` and `type`
/// attributes, scanning past any alternate/self links.
fn extract_atom_enclosure(text: &str) -> Option<(String, Option<String>)> {
    link_tags(text).find_map(|tag| {
        if extract_attribute(tag, "rel").as_deref() != Some("enclosure") {
            return None;
        }
        extract_attribute(tag, "href").map(|url| (url, extract_attribute(tag, "type")))
    })
}

/// Extract the value of an `attr="..."` attribute from a single tag's
/// text (entities decoded, control chars stripped, trimmed).
fn extract_attribute(text: &str, attr: &str) -> Option<String> {
    let needle = format!(r#"{attr}=""#);
    let start = text.find(&needle)? + needle.len();
    let end = text[start..].find('"')?;
    let value = &text[start..start + end];
    let decoded = decode_entities(value);
    let sanitized = strip_control_chars(&decoded);
    Some(sanitized.trim().to_string())
}

/// Parse an `itunes:duration` value ("HH:MM:SS", "MM:SS", or bare
/// seconds) into whole seconds; anything else yields None.
fn duration_secs(text: &str) -> Option<u64> {
    let parts: Vec<&str> = text.trim().split(':').collect();
    match parts.as_slice() {
        [s] => s.parse().ok(),
        [m, s] => {
            let m: u64 = m.parse().ok()?;
            let s: u64 = s.parse().ok()?;
            if s > 59 {
                return None;
            }
            Some(m * 60 + s)
        }
        [h, m, s] => {
            let h: u64 = h.parse().ok()?;
            let m: u64 = m.parse().ok()?;
            let s: u64 = s.parse().ok()?;
            if m > 59 || s > 59 {
                return None;
            }
            Some(h * 3600 + m * 60 + s)
        }
        _ => None,
    }
}

/// Extract the first `<tag>...</tag>` content from text.
fn extract_tag(text: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = text.find(&open)? + open.len();
    let end = text[start..].find(&close)?;
    let content = &text[start..start + end];
    // Strip any nested tags (e.g. CDATA wrappers), decode XML entities, then
    // strip control characters that entity-decoding could otherwise
    // reintroduce, before finally trimming.
    let stripped = strip_tags(content);
    let decoded = decode_entities(&stripped);
    let sanitized = strip_control_chars(&decoded);
    Some(sanitized.trim().to_string())
}

/// Extract the `href` attribute from the first `<link` element in Atom format.
fn extract_atom_link(text: &str) -> Option<String> {
    let link_start = text.find("<link")?;
    let link_end = text[link_start..].find('>')?;
    let link_tag = &text[link_start..=(link_start + link_end)];
    let href_start = link_tag.find("href=\"")? + 6;
    let href_end = link_tag[href_start..].find('"')?;
    let href = &link_tag[href_start..href_start + href_end];
    let decoded = decode_entities(href);
    let sanitized = strip_control_chars(&decoded);
    Some(sanitized.trim().to_string())
}

/// Strip XML/HTML tags from text, treating `<![CDATA[...]]>` sections as raw
/// text rather than markup (their contents are copied verbatim, without
/// further tag-stripping).
fn strip_tags(text: &str) -> String {
    const CDATA_OPEN: &str = "<![CDATA[";
    const CDATA_CLOSE: &str = "]]>";

    let mut result = String::new();
    let mut rest = text;
    while let Some(cdata_start) = rest.find(CDATA_OPEN) {
        result.push_str(&strip_tags_no_cdata(&rest[..cdata_start]));
        let after_open = &rest[cdata_start + CDATA_OPEN.len()..];
        if let Some(cdata_end) = after_open.find(CDATA_CLOSE) {
            result.push_str(&after_open[..cdata_end]);
            rest = &after_open[cdata_end + CDATA_CLOSE.len()..];
        } else {
            // Unterminated CDATA: treat the rest as raw content.
            result.push_str(after_open);
            rest = "";
            break;
        }
    }
    result.push_str(&strip_tags_no_cdata(rest));
    result
}

/// Strip ordinary `<...>` tags from text (no CDATA awareness).
fn strip_tags_no_cdata(text: &str) -> String {
    let mut result = String::new();
    let mut in_tag = false;
    for ch in text.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => result.push(ch),
            _ => {}
        }
    }
    result
}

/// Filter out control characters (C0/C1, including ESC and BEL) from feed
/// text before it can reach the terminal, e.g. via an OSC 8 escape sequence.
fn strip_control_chars(text: &str) -> String {
    text.chars()
        .filter(|ch| !mbv_text::text_safety::is_control_char(*ch))
        .collect()
}

#[derive(Debug)]
pub struct IdleFeedItem {
    pub title: String,
    pub link: Option<String>,
}

mod entry_state;
#[doc(inline)]
pub use entry_state::{FeedEntryState, FeedEntryStore, feed_entry_state_path};

#[cfg(test)]
mod tests;
