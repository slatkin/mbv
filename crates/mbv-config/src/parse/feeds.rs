//! The `[[feeds]]` array of tables, parsed tolerantly.
use crate::{FeedKind, FeedSubscription};

/// Parse the `[[feeds]]` array-of-tables tolerantly: a row with an
/// empty/absent `url` is skipped, an empty `name` falls back to the
/// URL's host, and missing or unknown `kind` values default to Video.
/// One malformed row never fails the whole config load.
#[must_use]
pub fn parse_feeds(value: Option<&toml::Value>) -> Vec<FeedSubscription> {
    let Some(arr) = value.and_then(toml::Value::as_array) else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|item| {
            let t = item.as_table()?;
            let url = t
                .get("url")
                .and_then(toml::Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            if url.is_empty() {
                return None;
            }
            let name = t
                .get("name")
                .and_then(toml::Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            let kind = t
                .get("kind")
                .and_then(toml::Value::as_str)
                .and_then(FeedKind::parse)
                .unwrap_or_default();
            Some(FeedSubscription {
                name: if name.is_empty() {
                    default_feed_name(&url)
                } else {
                    name
                },
                url,
                kind,
            })
        })
        .collect()
}

/// Derive a display name from a feed URL's host when the row has none.
fn default_feed_name(url: &str) -> String {
    url.split("://")
        .nth(1)
        .unwrap_or(url)
        .split(['/', '?', '#'])
        .next()
        .unwrap_or(url)
        .to_string()
}
