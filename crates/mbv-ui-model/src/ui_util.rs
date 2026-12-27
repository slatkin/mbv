use std::fmt::Write as _;

use mbv_emby_model::{EmbyItem, UpcomingPremiere};
use time::{OffsetDateTime, UtcOffset};
use unicode_width::UnicodeWidthStr;

/// Tab-bar label for the Continue tab: Nerd Font's house glyph (\u{f015})
/// when Nerd Fonts are enabled, otherwise the Unicode house character. A
/// trailing space keeps one extra column between the icon and whatever
/// follows it in the tab bar (2026-10-05 user rule); the tab painter and the
/// width model both derive from this string, so they stay consistent.
#[must_use]
pub fn continue_tab_title(use_nerd_fonts: bool) -> &'static str {
    if use_nerd_fonts { "\u{f015} " } else { "⌂ " }
}

/// Whether `title` is the icon-only Continue-tab label from
/// [`continue_tab_title`] (either glyph variant). The tab painter uses this
/// to give the icon tab its own selected look (2026-10-09 user rule): the
/// normal active colour, no eighth-block runs.
#[must_use]
pub fn is_home_icon_title(title: &str) -> bool {
    title == continue_tab_title(true) || title == continue_tab_title(false)
}

/// Full month names, indexed 0 = January: what [`parse_ymd`] yields, so
/// [`format_release_date`] can take its three-letter abbreviation.
const MONTH_NAMES: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// Three-letter month names, indexed 0 = January (the same abbreviation
/// style `render::components::home_video::format_release_date` renders).
const MONTH_ABBREVIATIONS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// Parses a leading `YYYY-MM-DD` date out of `date_str` (an Emby date field,
/// which may carry a `T...` time/offset suffix that's ignored here) and
/// returns its `(year, month name, day)`, or `None` if it doesn't parse.
fn parse_ymd(date_str: &str) -> Option<(&str, &'static str, u32)> {
    let date_part = date_str.split('T').next().unwrap_or(date_str);
    let parts: Vec<&str> = date_part.splitn(3, '-').collect();
    let [y, m, d] = parts.as_slice() else {
        return None;
    };
    let day: u32 = d.parse().ok()?;
    let month_idx: usize = m.parse::<usize>().ok()?.checked_sub(1)?;
    Some((y, MONTH_NAMES.get(month_idx)?, day))
}

/// Formats an Emby `PremiereDate` value (e.g. `2015-06-19T00:00:00.0000000Z`)
/// as a release date like "19 Jun 2015".
#[must_use]
pub fn format_release_date(premiere_date: &str) -> String {
    parse_ymd(premiere_date).map_or_else(
        || premiere_date.to_string(),
        |(y, month, d)| format!("{d} {} {y}", &month[..3]),
    )
}

/// Format a publish date given as unix seconds (UTC) as a hero meta row:
/// "19 Jun 2015" — the same shape the Emby hero's release date uses.
/// Saturation-free: a seconds value beyond `time`'s range renders as the
/// empty string rather than panicking.
#[must_use]
pub fn fmt_publish_date(secs: u64) -> String {
    let Ok(date) = time::OffsetDateTime::from_unix_timestamp(i64::try_from(secs).unwrap_or(0))
    else {
        return String::new();
    };
    let month = u8::from(date.month());
    let month = MONTH_ABBREVIATIONS
        .get(usize::from(month - 1))
        .copied()
        .unwrap_or("");
    format!("{} {month} {}", date.day(), date.year())
}

/// Format a publish date given as unix seconds (UTC) for a media row's
/// right-aligned date gutter: "17 Sep" — day and abbreviated month, so the
/// fixed six-column gutter stays narrow. A single-digit day stays unpadded;
/// the gutter right-aligns it. Like [`fmt_publish_date`], a nonsense seconds
/// value saturates to the epoch rather than panicking.
#[must_use]
pub fn fmt_publish_date_short(secs: u64) -> String {
    let Ok(date) = time::OffsetDateTime::from_unix_timestamp(i64::try_from(secs).unwrap_or(0))
    else {
        return String::new();
    };
    let month = u8::from(date.month());
    let month = MONTH_ABBREVIATIONS
        .get(usize::from(month - 1))
        .copied()
        .unwrap_or("");
    format!("{} {month}", date.day())
}

/// The one row-date helper: a provider timestamp as the short gutter date
/// ([`fmt_publish_date_short`]), or `None` when there is no timestamp or the
/// value cannot be formatted — a list that has no date to paint reserves no
/// gutter, and no list has to repeat the empty-string filter.
#[must_use]
pub fn row_date(secs: Option<u64>) -> Option<String> {
    secs.map(fmt_publish_date_short)
        .filter(|date| !date.is_empty())
}

/// The subtitle modes in the order [`next_subtitle_mode`] steps through them
/// (`add-gui-settings-screen` design D13). The TUI's cycle and the GUI's pick
/// both read this list, so the two Clients cannot disagree on a mode's order
/// or its values.
pub const SUBTITLE_MODES: [&str; 6] = [
    "Default",
    "Always",
    "Smart",
    "OnlyForced",
    "None",
    "HearingImpaired",
];

/// Advance subtitle mode through the standard cycle: the next entry of
/// [`SUBTITLE_MODES`], wrapping from the last mode back to the first. An
/// empty (never set) mode reads as the first step, and a mode this list does
/// not declare steps to the default.
#[must_use]
pub fn next_subtitle_mode(current: &str) -> &'static str {
    let position = SUBTITLE_MODES.iter().position(|&mode| mode == current);
    match position {
        Some(index) => SUBTITLE_MODES[(index + 1) % SUBTITLE_MODES.len()],
        None if current.is_empty() => "Always",
        None => "Default",
    }
}

/// The language preference cycle (`add-gui-settings-screen` design D13): `""`
/// (Any) first, then `my_languages` in order. [`cycle_lang`] steps through it
/// and the GUI's pick paints it, so both Clients share the one list.
#[must_use]
pub fn lang_cycle(my_languages: &[String]) -> Vec<&str> {
    std::iter::once("")
        .chain(my_languages.iter().map(String::as_str))
        .collect()
}

/// Advance a language preference through `["" (any)] + my_languages`.
#[must_use]
pub fn cycle_lang(my_languages: &[String], current: &str) -> String {
    let cycle = lang_cycle(my_languages);
    let idx = cycle.iter().position(|&l| l == current).unwrap_or(0);
    cycle[(idx + 1) % cycle.len()].to_string()
}

pub fn natural_sort_key(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 16);
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_ascii_digit() {
            let mut num = c.to_string();
            while let Some(digit) = chars.peek().copied().filter(char::is_ascii_digit) {
                chars.next();
                num.push(digit);
            }
            write!(&mut out, "{num:0>8}").expect("writing to a String cannot fail");
        } else {
            out.push(c.to_ascii_lowercase());
        }
    }
    out
}

/// The letter heading a name sorts under: its first character, uppercased when
/// that character is an ASCII letter, and `#` otherwise — a name that starts
/// with a digit, a non-ASCII letter, or nothing at all. The one rule the
/// Audiobookshelf and Books author rows and the Music and Shows rail letters
/// share.
#[must_use]
pub fn sort_letter(name: &str) -> char {
    match name.chars().next() {
        Some(first) if first.is_ascii_alphabetic() => first.to_ascii_uppercase(),
        Some(_) | None => '#',
    }
}

/// Returns the letter-group bucket label for the sort key `key` given `total`
/// items in the list. "#" for keys starting with a digit or non-ASCII-alphabetic
/// character; individual letters for 250+ items; three-letter ranges below that.
///
/// KNOWN LIMITATION: any non-ASCII-alphabetic first character (accented letters
/// like "Æon"/"Élan" included, codepoint > 'Z') buckets here as "#". But the "#"
/// *pill*'s Emby fetch bounds are `NameLessThan("A")` -- only titles that SORT
/// BEFORE "A" -- so an accented title with a codepoint after 'Z' is actually
/// fetched by the `V–Z` pill (`name_ge = "V"`, no upper bound) yet renders under
/// this "#" header, making it unreachable from the "#" pill's scoped fetch.
/// Left as-is; flagged for a follow-up.
#[must_use]
pub fn letter_bucket_label(key: &str, total: usize) -> String {
    let first = key.chars().next().map_or('\0', |c| c.to_ascii_uppercase());
    if !first.is_ascii_alphabetic() {
        return "#".to_string();
    }
    if total >= 250 {
        return first.to_string();
    }
    match first {
        'A'..='C' => "A\u{2013}C",
        'D'..='F' => "D\u{2013}F",
        'G'..='I' => "G\u{2013}I",
        'J'..='L' => "J\u{2013}L",
        'M'..='O' => "M\u{2013}O",
        'P'..='R' => "P\u{2013}R",
        'S'..='U' => "S\u{2013}U",
        _ => "V\u{2013}Z",
    }
    .to_string()
}

#[must_use]
pub fn is_playable(item: &EmbyItem) -> bool {
    matches!(item.media_type.as_str(), "Video" | "Audio")
}

pub fn sort_episodes(items: &mut [EmbyItem]) {
    items.sort_by_key(|i| i.index_number);
}

pub fn sort_audio_tracks(items: &mut [EmbyItem]) {
    let has_track_nums = items.iter().any(|i| i.index_number > 0);
    if has_track_nums {
        items.sort_by_key(|i| {
            if i.index_number > 0 {
                (0i64, i.parent_index_number, i.index_number, String::new())
            } else {
                (1i64, 0, 0, natural_sort_key(i.sort_key()))
            }
        });
    } else {
        items.sort_by_key(|i| natural_sort_key(i.sort_key()));
    }
}

/// Format duration as `H:MM:SS` (or `M:SS` when under an hour). Only the
/// first component drops zero-padding; every later component is zero-padded
/// to two digits so `2:02` and `2:02:02` read as intended, not `2:2`. Intended
/// for right-aligned list cells where a ragged left edge reads cleaner than
/// padded columns.
/// Examples: "0:00", "0:45", "3:05", "59:59", "1:00:00", "1:23:45".
#[must_use]
pub fn fmt_duration_short(s: i64) -> String {
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, (s % 3600) / 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// Format a duration for the green media-list gutter: `M:SS` under an hour,
/// or `H:MM` at/over an hour. The latter deliberately drops seconds so the
/// value fits the gutter's six columns. Extremely large values clamp the hour
/// component to keep the result bounded to six columns.
#[must_use]
pub fn fmt_duration_gutter(s: i64) -> String {
    let s = s.max(0);
    if s >= 3600 {
        format!("{}:{:02}", (s / 3600).min(999), (s % 3600) / 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// Format a duration as zero-padded clock time — `HH:MM:SS`, or `MM:SS`
/// when under an hour. The hero meta-row duration format; the colour is the
/// painter's `DURATION` role. Examples: "00:45", "03:05", "59:59",
/// "01:00:00", "12:34:56".
#[must_use]
pub fn fmt_duration_hms(s: i64) -> String {
    if s >= 3600 {
        format!("{:02}:{:02}:{:02}", s / 3600, (s % 3600) / 60, s % 60)
    } else {
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}

/// Format a unix-seconds instant as `offset`'s zero-padded 24-hour wall
/// clock: `"11:42"`, `"09:05"` — the finish-clock format the design canvas
/// paints (the queue and scrubber finish clocks). The caller resolves the
/// offset once per projection pass, so a frame formats every clock against
/// one zone. A seconds value beyond `time`'s range renders as the empty
/// string rather than panicking (the same saturation the publish-date helpers
/// use).
#[must_use]
pub fn fmt_wall_clock(secs: i64, offset: UtcOffset) -> String {
    let Ok(instant) = OffsetDateTime::from_unix_timestamp(secs) else {
        return String::new();
    };
    let instant = instant.to_offset(offset);
    format!("{:02}:{:02}", instant.hour(), instant.minute())
}

/// URL-stripped, trimmed overview text with no length cap. Used by the view's
/// compact movie-detail banner, which grows to fit its full content
/// instead of truncating (#204, #263).
#[must_use]
pub fn clean_overview(s: &str) -> String {
    regex_strip_urls(s).trim().to_string()
}

/// A list row's description line: the overview cleaned by `clean_overview`,
/// `None` when it cleans to nothing.
#[must_use]
pub fn description_line(s: &str) -> Option<String> {
    Some(clean_overview(s)).filter(|line| !line.is_empty())
}

/// The non-empty genres joined with `/`, the convention every genre list
/// follows. `None` when no genre is non-empty.
#[must_use]
pub fn joined_genres(genres: &[String]) -> Option<String> {
    let mut joined = String::new();
    for genre in genres.iter().filter(|genre| !genre.is_empty()) {
        if !joined.is_empty() {
            joined.push('/');
        }
        joined.push_str(genre);
    }
    Some(joined).filter(|joined| !joined.is_empty())
}

/// "S02:E07", "S02" or "E07"; "no number" when the notice carries neither.
/// The one owner of the premiere number's text: the TUI's upcoming rows and
/// the GUI Client's Home `Upcoming` rows both paint it.
#[must_use]
pub fn premiere_number_label(premiere: &UpcomingPremiere) -> String {
    match (premiere.season, premiere.episode) {
        (Some(season), Some(episode)) => format!("S{season:02}:E{episode:02}"),
        (Some(season), None) => format!("S{season:02}"),
        (None, Some(episode)) => format!("E{episode:02}"),
        (None, None) => "no number".into(),
    }
}

/// The display form of a hero link's URL, or `None` when the URL must not be
/// offered as a link: empty, carrying a control character, or using any
/// scheme but http/https. Every Client gates its link opener on this, so a
/// provider-supplied URL can never reach an external opener with a scheme
/// the app does not intend to launch.
#[must_use]
pub fn sanitize_url(url: &str) -> Option<&str> {
    if url.is_empty() || url.chars().any(mbv_text::text_safety::is_control_char) {
        return None;
    }
    let scheme = url.split_once(':')?.0;
    (scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")).then_some(url)
}

#[must_use]
pub fn regex_strip_urls(s: &str) -> String {
    s.split_whitespace()
        .filter(|token| !token.contains("http://") && !token.contains("https://"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// First `n` chars of `s`, with no ellipsis — for fixed-width abbreviations
/// like language codes ("en", "eng"), not for display truncation of
/// arbitrary text (see `trunc_str` for that).
#[must_use]
pub fn take_chars(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

#[must_use]
pub fn trunc_str(s: &str, max: usize) -> String {
    if max == 0 {
        String::new()
    } else if s.width() <= max {
        s.to_string()
    } else {
        let mut out = String::new();
        let mut w = 0;
        for c in s.chars() {
            let cw = unicode_width::UnicodeWidthChar::width(c).unwrap_or(0);
            if w + cw + 1 > max {
                break;
            }
            out.push(c);
            w += cw;
        }
        out.push('\u{2026}');
        out
    }
}

#[cfg(test)]
mod tests;
