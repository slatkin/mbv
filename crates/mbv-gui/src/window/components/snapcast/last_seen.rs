//! The Offline section's last-seen label (`add-snapcast-service` task 7.6): the
//! smallest humane form of the time since the Snapserver last saw a Snapclient.
//!
//! The label is a pure function of the reported instant and the wall clock the
//! screen read, so the painted row and a test agree about the text, and the
//! clock has one seam.

use mbv_ui_model::feed_age::current_time_secs;

/// One minute, in seconds.
const MINUTE_SECS: i64 = 60;
/// One hour, in seconds.
const HOUR_SECS: i64 = 60 * MINUTE_SECS;
/// One day, in seconds.
const DAY_SECS: i64 = 24 * HOUR_SECS;

/// The wall clock the screen's last-seen labels read, in whole seconds since
/// the Unix epoch.
#[must_use]
pub(crate) fn now_secs() -> u64 {
    current_time_secs()
}

/// The label for a Snapclient the server last saw at `last_seen_sec`, as of
/// `now_secs`: whole minutes, hours, or days, and "just now" inside a minute.
/// An instant the clock reads as ahead of `now_secs` reads as "just now" too.
#[must_use]
pub(crate) fn relative_age_label(last_seen_sec: i64, now_secs: u64) -> String {
    let now = i64::try_from(now_secs).unwrap_or(i64::MAX);
    let elapsed = now.saturating_sub(last_seen_sec);
    if elapsed < MINUTE_SECS {
        "just now".to_owned()
    } else if elapsed < HOUR_SECS {
        format!("{} min ago", elapsed / MINUTE_SECS)
    } else if elapsed < DAY_SECS {
        format!("{} h ago", elapsed / HOUR_SECS)
    } else {
        format!("{} d ago", elapsed / DAY_SECS)
    }
}

/// The Offline row's last-seen label: the age of the reported instant, or
/// [`NEVER_SEEN`] while the server reports none.
#[must_use]
pub(crate) fn last_seen_label(last_seen_sec: Option<i64>, now_secs: u64) -> String {
    last_seen_sec.map_or_else(
        || NEVER_SEEN.to_owned(),
        |sec| relative_age_label(sec, now_secs),
    )
}

/// The label an offline Snapclient shows when the server reported no instant
/// it was last seen.
pub(crate) const NEVER_SEEN: &str = "never seen";
