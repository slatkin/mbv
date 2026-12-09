//! The startup marks the GUI logs: one line per phase of a launch, each
//! stamped with the milliseconds since `main`'s first statement.
//!
//! The launch is the one stretch of the GUI that no other log line measures.
//! `mbv-gui.log` begins at the configuration load, and everything after it —
//! the window, its renderer, the first build, the first presented frame —
//! writes nothing, so a launch that takes seconds names no phase. The marks
//! close it: the process start, the ready event loop, the window and its
//! renderer, the first build laid out, and the first frame presented.
//!
//! Every mark is one-shot and costs one line per launch. A re-dock and every
//! later frame log nothing.

use std::sync::OnceLock;
use std::time::Instant;

/// When `main` started. `None` until [`begin`] records it.
static START: OnceLock<Instant> = OnceLock::new();

/// Records the process's start, from `main`'s first statement. It logs nothing:
/// the app log subscriber installs later, so the first mark is the one that
/// reports.
pub fn begin() {
    let _ = START.get_or_init(Instant::now);
}

/// The milliseconds since [`begin`], or `None` when it never ran.
#[must_use]
pub fn elapsed_ms() -> Option<u64> {
    START
        .get()
        .map(|start| u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX))
}

/// Logs one startup mark under the `gui_startup` target: `name` becomes the
/// line's `event`, `message` its `msg`, and the elapsed milliseconds since
/// [`begin`] its `elapsed_ms`. It branches nowhere, so a mark costs no
/// complexity at the phase it reports; `begin` runs before any mark, so the
/// fallback never prints. A name must be a literal, because the app log takes
/// an event's name from the macro's callsite.
#[macro_export]
macro_rules! startup_mark {
    ($name:literal, $message:literal) => {
        tracing::info!(
            name: $name,
            target: "gui_startup",
            elapsed_ms = $crate::startup_marks::elapsed_ms().unwrap_or_default(),
            $message
        );
    };
}
