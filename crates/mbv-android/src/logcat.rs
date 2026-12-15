//! The logcat `tracing` `Layer` of the Android build (design D2).
//!
//! Each event becomes one `__android_log_write` line under the `mbv` tag. The
//! NDK's `liblog` is the only sink: an app process has no terminal, and the
//! framework reads its own logs from logcat.

use std::ffi::{CStr, CString, c_char};
use std::fmt::{self, Write as _};

use tracing::field::{Field, Visit};
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::Layer;
use tracing_subscriber::layer::{Context, SubscriberExt};

/// `ANDROID_LOG_VERBOSE` in `android/log.h`, which carries `TRACE` events.
const ANDROID_LOG_VERBOSE: i32 = 2;
/// `ANDROID_LOG_DEBUG` in `android/log.h`, which carries `DEBUG` events.
const ANDROID_LOG_DEBUG: i32 = 3;
/// `ANDROID_LOG_INFO` in `android/log.h`, which carries `INFO` events.
const ANDROID_LOG_INFO: i32 = 4;
/// `ANDROID_LOG_WARN` in `android/log.h`, which carries `WARN` events.
const ANDROID_LOG_WARN: i32 = 5;
/// `ANDROID_LOG_ERROR` in `android/log.h`, which carries `ERROR` events.
const ANDROID_LOG_ERROR: i32 = 6;

/// The logcat tag every event lands under, so `adb logcat -s mbv` filters for
/// the app's own lines.
const TAG: &CStr = c"mbv";

// `liblog` is the NDK library the linker resolves this from (`-llog`).
#[link(name = "log")]
unsafe extern "C" {
    /// Appends one line to logcat at `prio` under `tag`.
    ///
    /// Both arguments are NUL-terminated C strings, and the call writes the
    /// line synchronously. It returns the byte count written, or a negative
    /// value when logcat refuses the line.
    fn __android_log_write(prio: i32, tag: *const c_char, text: *const c_char) -> i32;
}

/// One event's text: its `message`, then every other field as ` name=value`.
#[derive(Default)]
struct Line {
    message: String,
    fields: String,
}

impl Line {
    /// Appends one recorded field to the part of the line it belongs to.
    fn push(&mut self, field: &Field, value: &dyn fmt::Display) {
        if field.name() == "message" {
            let _ = write!(self.message, "{value}");
        } else {
            let _ = write!(self.fields, " {}={value}", field.name());
        }
    }

    /// The rendered line: the message first, then the span-independent fields
    /// a reader reaches for after it.
    fn into_text(self) -> String {
        let mut text = self.message;
        text.push_str(&self.fields);
        text
    }
}

impl Visit for Line {
    fn record_str(&mut self, field: &Field, value: &str) {
        self.push(field, &value);
    }

    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        self.push(field, &format!("{value:?}"));
    }
}

/// Renders each event as one logcat line, and writes nothing else.
struct LogcatLayer;

impl<S: Subscriber> Layer<S> for LogcatLayer {
    fn on_event(&self, event: &Event<'_>, _ctx: Context<'_, S>) {
        let mut line = Line::default();
        event.record(&mut line);
        write(*event.metadata().level(), &line.into_text());
    }
}

/// Installs the logcat layer as the process-wide subscriber.
pub(crate) fn init() {
    let subscriber = tracing_subscriber::registry().with(LogcatLayer);
    // A second call finds the first subscriber installed, which stays in place.
    let _ = tracing::subscriber::set_global_default(subscriber);
}

/// Writes one event line to logcat at `level`'s priority.
///
/// A line carrying an interior NUL has no C string form and is dropped:
/// logging never panics, and losing that one line keeps the sink intact.
fn write(level: Level, line: &str) {
    let Ok(text) = CString::new(line) else {
        return;
    };
    // SAFETY: `__android_log_write` reads only its two arguments, both
    // NUL-terminated C strings that outlive the call: `TAG` is a static and
    // `text` is alive for it. It copies the bytes into logcat, so it keeps no
    // borrow of either string, and its return value is a byte count logging
    // ignores.
    unsafe {
        __android_log_write(priority(level), TAG.as_ptr(), text.as_ptr());
    }
}

/// The `android/log.h` priority that carries `level`.
fn priority(level: Level) -> i32 {
    match level {
        Level::TRACE => ANDROID_LOG_VERBOSE,
        Level::DEBUG => ANDROID_LOG_DEBUG,
        Level::INFO => ANDROID_LOG_INFO,
        Level::WARN => ANDROID_LOG_WARN,
        Level::ERROR => ANDROID_LOG_ERROR,
    }
}
