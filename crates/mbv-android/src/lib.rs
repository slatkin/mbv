//! JNI bridge between the Android TV app and the mbv daemon library.
//!
//! The Kotlin app loads `libmbv_android.so` and starts the daemon in this
//! process through the JSON-over-JNI entry points (design D6). The `rlib` half
//! of the crate type serves this crate's unit tests on the host (design D1).

mod bridge;
mod browse;
mod daemon;
mod error;
#[cfg(target_os = "android")]
mod logcat;
mod service;
mod settings;

/// Installs the process-wide tracing subscriber.
///
/// On Android every event goes to logcat under the `mbv` tag, which
/// `adb logcat -s mbv` reads. On the host this installs nothing, so a unit
/// test's own subscriber stays in place.
pub fn init_logging() {
    #[cfg(target_os = "android")]
    logcat::init();
}
