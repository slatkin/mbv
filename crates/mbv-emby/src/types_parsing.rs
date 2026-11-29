use super::types::{SessionAudioStream, SessionMediaInfo, SessionSubtitleStream};
use mbv_emby_model::{EmbyArtistRef, EmbyImageTags, EmbyItem, EmbyLink, EmbyPerson};
use mbv_text::html::decode_entities;
use serde_json::Value;

#[must_use]
pub fn parse_video_info(streams: &[Value]) -> String {
    let Some(s) = streams.iter().find(|s| s["Type"].as_str() == Some("Video")) else {
        return String::new();
    };
    let width = s["Width"].as_u64().unwrap_or(0);
    let height = s["Height"].as_u64().unwrap_or(0);
    let dim = width.max(height);
    let res = match dim {
        3840.. => "4K".to_string(),
        1920.. => "1080p".to_string(),
        1280.. => "720p".to_string(),
        720.. => "480p".to_string(),
        d if d > 0 => format!("{height}p"),
        _ => String::new(),
    };
    let codec = s["Codec"].as_str().unwrap_or("").to_uppercase();
    match (res.is_empty(), codec.is_empty()) {
        (false, false) => format!("{res} {codec}"),
        (false, true) => res,
        (true, false) => codec,
        (true, true) => String::new(),
    }
}

fn audio_language_name(lang: &str) -> &'static str {
    const LANGUAGES: &[(&str, &str)] = &[
        ("en", "English"),
        ("eng", "English"),
        ("fr", "French"),
        ("fre", "French"),
        ("fra", "French"),
        ("de", "German"),
        ("ger", "German"),
        ("deu", "German"),
        ("es", "Spanish"),
        ("spa", "Spanish"),
        ("it", "Italian"),
        ("ita", "Italian"),
        ("pt", "Portuguese"),
        ("por", "Portuguese"),
        ("ja", "Japanese"),
        ("jpn", "Japanese"),
        ("ko", "Korean"),
        ("kor", "Korean"),
        ("zh", "Chinese"),
        ("chi", "Chinese"),
        ("zho", "Chinese"),
        ("ru", "Russian"),
        ("rus", "Russian"),
        ("ar", "Arabic"),
        ("ara", "Arabic"),
        ("nl", "Dutch"),
        ("nld", "Dutch"),
        ("dut", "Dutch"),
        ("sv", "Swedish"),
        ("swe", "Swedish"),
        ("no", "Norwegian"),
        ("nor", "Norwegian"),
        ("da", "Danish"),
        ("dan", "Danish"),
        ("fi", "Finnish"),
        ("fin", "Finnish"),
        ("pl", "Polish"),
        ("pol", "Polish"),
        ("cs", "Czech"),
        ("cze", "Czech"),
        ("ces", "Czech"),
        ("tr", "Turkish"),
        ("tur", "Turkish"),
    ];
    let lang = lang.to_lowercase();
    LANGUAGES
        .iter()
        .find_map(|(code, name)| (*code == lang).then_some(*name))
        .unwrap_or("")
}

#[must_use]
pub fn parse_audio_info(streams: &[Value]) -> String {
    let mut parts: Vec<String> = Vec::new();
    for s in streams
        .iter()
        .filter(|s| s["Type"].as_str() == Some("Audio"))
    {
        let lang = s["Language"].as_str().unwrap_or("");
        let lang_name = audio_language_name(lang);
        let codec = s["Codec"].as_str().unwrap_or("").to_uppercase();
        let layout = s["ChannelLayout"].as_str().unwrap_or("");
        let layout_str = match layout {
            "mono" => "Mono",
            "stereo" => "Stereo",
            "5.1" => "5.1",
            "7.1" => "7.1",
            other if !other.is_empty() => other,
            _ => "",
        };
        let track: Vec<&str> = [lang_name, &codec, layout_str]
            .iter()
            .filter(|s| !s.is_empty())
            .copied()
            .collect();
        if !track.is_empty() {
            parts.push(track.join(" "));
        }
    }
    parts.join("  |  ")
}

#[must_use]
pub fn parse_session_media_info(streams: &[Value]) -> SessionMediaInfo {
    let audio_only = !streams.iter().any(|s| s["Type"].as_str() == Some("Video"));
    let video_label = if audio_only {
        parse_audio_info(streams)
            .split("  |  ")
            .next()
            .unwrap_or("")
            .to_string()
    } else {
        parse_video_info(streams)
    };

    SessionMediaInfo {
        video_label,
        audio_only,
        audio_streams: parse_session_audio_streams(streams),
        subtitle_streams: parse_session_subtitle_streams(streams),
    }
}

fn session_audio_label(s: &Value) -> String {
    let index = s["Index"].as_i64().unwrap_or(0);
    let language = s["Language"].as_str().unwrap_or("");
    let lang_name = audio_language_name(language);
    let codec = s["Codec"].as_str().unwrap_or("").to_uppercase();
    let layout = s["ChannelLayout"].as_str().unwrap_or("");
    let layout_str = match layout {
        "mono" => "Mono",
        "stereo" => "Stereo",
        "5.1" => "5.1",
        "7.1" => "7.1",
        other if !other.is_empty() => other,
        _ => "",
    };
    let title = s["DisplayTitle"]
        .as_str()
        .or_else(|| s["Title"].as_str())
        .unwrap_or("");
    let pieces: Vec<&str> = [lang_name, &codec, layout_str]
        .iter()
        .filter(|part| !part.is_empty())
        .copied()
        .collect();
    if !pieces.is_empty() {
        pieces.join(" ")
    } else if !title.is_empty() {
        title.to_string()
    } else if !language.is_empty() {
        language.to_uppercase()
    } else {
        format!("#{index}")
    }
}

fn parse_session_audio_streams(streams: &[Value]) -> Vec<SessionAudioStream> {
    streams
        .iter()
        .filter(|s| s["Type"].as_str() == Some("Audio"))
        .filter_map(|s| {
            s.get("Index")?;
            Some(SessionAudioStream {
                index: s["Index"].as_i64().unwrap_or(0),
                label: session_audio_label(s),
                language: s["Language"].as_str().unwrap_or("").to_string(),
            })
        })
        .collect()
}

fn parse_session_subtitle_streams(streams: &[Value]) -> Vec<SessionSubtitleStream> {
    streams
        .iter()
        .filter(|s| s["Type"].as_str() == Some("Subtitle"))
        .filter_map(|s| {
            let index = s["Index"].as_i64().unwrap_or(-1);
            if index < 0 {
                return None;
            }
            let language = s["Language"].as_str().unwrap_or("").to_string();
            let forced = s["IsForced"].as_bool().unwrap_or(false);
            let title = s["DisplayTitle"]
                .as_str()
                .or_else(|| s["Title"].as_str())
                .unwrap_or("");
            let lang_name = audio_language_name(&language);
            let base = if !title.is_empty() {
                title.to_string()
            } else if !lang_name.is_empty() {
                lang_name.to_string()
            } else if !language.is_empty() {
                language.to_uppercase()
            } else {
                format!("#{index}")
            };
            let label = if forced {
                format!("{base} (Forced)")
            } else {
                base
            };
            Some(SessionSubtitleStream {
                index,
                label,
                language,
                forced,
            })
        })
        .collect()
}

fn parse_artist_items(raw: &Value) -> Vec<EmbyArtistRef> {
    raw["ArtistItems"]
        .as_array()
        .map(|pairs| {
            pairs
                .iter()
                .filter_map(|pair| {
                    let name = pair["Name"].as_str()?;
                    let id = pair["Id"].as_str()?;
                    Some(EmbyArtistRef {
                        name: display(name),
                        id: id.to_string(),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn parse_genres(raw: &Value) -> Vec<String> {
    raw["Genres"]
        .as_array()
        .map(|genres| {
            genres
                .iter()
                .filter_map(Value::as_str)
                .map(display)
                .collect()
        })
        .unwrap_or_default()
}

fn parse_people(raw: &Value) -> Vec<EmbyPerson> {
    raw["People"]
        .as_array()
        .map(|people| {
            people
                .iter()
                .map(|person| EmbyPerson {
                    name: display(person["Name"].as_str().unwrap_or("")),
                    role: display(person["Role"].as_str().unwrap_or("")),
                    kind: person["Type"].as_str().unwrap_or("").to_string(),
                    id: person["Id"].as_str().unwrap_or("").to_string(),
                    primary_image_tag: person["PrimaryImageTag"].as_str().unwrap_or("").to_string(),
                })
                .collect()
        })
        .unwrap_or_default()
}

fn parse_external_urls(raw: &Value) -> Vec<EmbyLink> {
    raw["ExternalUrls"]
        .as_array()
        .map(|links| {
            links
                .iter()
                .map(|link| EmbyLink {
                    name: display(link["Name"].as_str().unwrap_or("")),
                    url: link["Url"].as_str().unwrap_or("").to_string(),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The display form of a provider string: emoji stripped (mbv paints no
/// emoji — 2026-11-29 user rule — and a bitmap color-emoji glyph crashes the
/// GUI's GPU renderer). Applied at this one wire boundary to every field a
/// Client paints; locators and identities (`id`, `path`, URLs) never pass
/// through it.
pub(crate) fn display(text: &str) -> String {
    mbv_text::text_safety::strip_emoji(text)
}

/// The single raw-JSON-to-`EmbyItem` constructor. `pub` so the app crate's
/// tests parse recorded item JSON (task 5.3's fixtures) the way the live
/// parse path does (task 5.4's artwork-policy tests).
#[must_use]
pub fn parse_item(raw: &Value) -> EmbyItem {
    let ud = raw.get("UserData").unwrap_or(&Value::Null);
    let item_type = raw["Type"].as_str().unwrap_or("").to_string();
    let is_folder = raw["IsFolder"].as_bool().unwrap_or(false)
        || matches!(
            item_type.as_str(),
            "CollectionFolder"
                | "Channel"
                | "Series"
                | "Season"
                | "MusicArtist"
                | "MusicAlbum"
                | "BoxSet"
                | "Folder"
        );
    let total_count = if item_type == "Series" {
        u32::try_from(raw["RecursiveItemCount"].as_u64().unwrap_or(0)).unwrap_or(u32::MAX)
    } else {
        u32::try_from(raw["ChildCount"].as_u64().unwrap_or(0)).unwrap_or(u32::MAX)
    };
    EmbyItem {
        id: raw["Id"].as_str().unwrap_or("").to_string(),
        name: display(raw["Name"].as_str().unwrap_or("")),
        item_type,
        is_folder,
        child_count: raw["ChildCount"]
            .as_u64()
            .and_then(|count| u32::try_from(count).ok()),
        media_type: raw["MediaType"].as_str().unwrap_or("").to_string(),
        collection_type: raw["CollectionType"].as_str().unwrap_or("").to_string(),
        runtime_ticks: raw["RunTimeTicks"].as_i64().unwrap_or(0),
        played: ud["Played"].as_bool().unwrap_or(false),
        is_favorite: ud["IsFavorite"].as_bool().unwrap_or(false),
        playback_position_ticks: ud["PlaybackPositionTicks"].as_i64().unwrap_or(0),
        series_id: raw["SeriesId"].as_str().unwrap_or("").to_string(),
        series_name: display(raw["SeriesName"].as_str().unwrap_or("")),
        album_id: raw["AlbumId"].as_str().unwrap_or("").to_string(),
        album: display(raw["Album"].as_str().unwrap_or("")),
        index_number: raw["IndexNumber"].as_i64().unwrap_or(0),
        parent_index_number: raw["ParentIndexNumber"].as_i64().unwrap_or(0),
        unplayed_item_count: u32::try_from(ud["UnplayedItemCount"].as_u64().unwrap_or(0))
            .unwrap_or(u32::MAX),
        parent_id: raw["ParentId"].as_str().unwrap_or("").to_string(),
        path: raw["Path"].as_str().unwrap_or("").to_string(),
        artist: display(
            raw["AlbumArtist"]
                .as_str()
                .or_else(|| raw["Artists"].get(0).and_then(|v| v.as_str()))
                .unwrap_or(""),
        ),
        track_artist: display(raw["Artists"].get(0).and_then(|v| v.as_str()).unwrap_or("")),
        artist_items: parse_artist_items(raw),
        sort_name: display(raw["SortName"].as_str().unwrap_or("")),
        production_year: raw["ProductionYear"]
            .as_u64()
            .or_else(|| raw["Year"].as_u64())
            .unwrap_or(0)
            .try_into()
            .unwrap_or(u32::MAX),
        end_year: raw["EndDate"]
            .as_str()
            .and_then(|s| s.get(..4))
            .and_then(|s| s.parse().ok())
            .unwrap_or(0),
        overview: display(&decode_entities(raw["Overview"].as_str().unwrap_or(""))),
        premiere_date: raw["PremiereDate"]
            .as_str()
            .and_then(|s| s.get(..10))
            .map(str::to_string)
            .unwrap_or_default(),
        date_added: raw["DateCreated"].as_str().unwrap_or_default().to_string(),
        total_count,
        container: raw["Container"].as_str().unwrap_or("").to_string(),
        genres: parse_genres(raw),
        people: parse_people(raw),
        studios: raw["Studios"]
            .as_array()
            .map(|studios| {
                studios
                    .iter()
                    .filter_map(|studio| studio["Name"].as_str().map(display))
                    .collect()
            })
            .unwrap_or_default(),
        external_urls: parse_external_urls(raw),
        video_info: raw["MediaStreams"]
            .as_array()
            .map(|s| parse_video_info(s))
            .unwrap_or_default(),
        playlist_item_id: raw["PlaylistItemId"].as_str().unwrap_or("").to_string(),
        image_tags: parse_image_tags(raw),
        audio_info: raw["MediaStreams"]
            .as_array()
            .map(|s| parse_audio_info(s))
            .unwrap_or_default(),
    }
}

/// Reads one item's declared image availability (task 5.3): `ImageTags`
/// (`Thumb`, `Primary`), `BackdropImageTags`, and — for episodes — the
/// series' thumb/backdrop tags. Every missing member defaults to empty.
fn parse_image_tags(raw: &Value) -> EmbyImageTags {
    let tags = |value: &Value| -> Vec<String> {
        value
            .as_array()
            .map(|tags| {
                tags.iter()
                    .filter_map(|tag| tag.as_str())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default()
    };
    EmbyImageTags {
        thumb: raw["ImageTags"]["Thumb"].as_str().unwrap_or("").to_string(),
        logo: raw["ImageTags"]["Logo"].as_str().unwrap_or("").to_string(),
        primary: raw["ImageTags"]["Primary"]
            .as_str()
            .unwrap_or("")
            .to_string(),
        backdrops: tags(&raw["BackdropImageTags"]),
        series_thumb: raw["ParentThumbImageTag"]
            .as_str()
            .or_else(|| raw["SeriesThumbImageTag"].as_str())
            .unwrap_or("")
            .to_string(),
        series_backdrops: tags(&raw["ParentBackdropImageTags"]),
    }
}

pub(crate) fn load_cached_token() -> Option<(String, String, String)> {
    let path = mbv_config::token_cache_path();
    let text = std::fs::read_to_string(path).ok()?;
    let v: Value = serde_json::from_str(&text).ok()?;
    let token = v["token"].as_str()?.to_string();
    let user_id = v["user_id"].as_str()?.to_string();
    if token.is_empty() || user_id.is_empty() {
        return None;
    }
    let server_url = v["server_url"].as_str().unwrap_or("").to_string();
    Some((server_url, token, user_id))
}

pub fn clear_cached_token() {
    let _ = std::fs::remove_file(mbv_config::token_cache_path());
}

#[cfg(test)]
pub fn save_cached_token(server_url: &str, token: &str, user_id: &str) {
    let path = mbv_config::token_cache_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let json = serde_json::json!({"server_url": server_url, "token": token, "user_id": user_id});
    let _ = std::fs::write(&path, json.to_string());
    // Restrict token file to owner-only to protect credentials.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
}
