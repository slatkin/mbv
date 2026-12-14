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
//!
//! A mark names the phase that is slow, not the reason: most of the renderer's
//! setup is one blocking call in a dependency. [`watch_for_stall`] covers that:
//! while a launch has no presented frame, it logs what the window thread waits
//! on.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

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

/// Set by [`presented`]; it ends the stall watch.
static PRESENTED: AtomicBool = AtomicBool::new(false);

/// A launch this long with no frame is slow; a normal one takes under 500 ms.
const STALL_AFTER: Duration = Duration::from_secs(1);
const STALL_SAMPLE_EVERY: Duration = Duration::from_millis(500);
/// 30 s of samples, so a window that never paints does not fill the log.
const STALL_SAMPLES: u32 = 60;

/// Records that the first frame is presented.
pub fn presented() {
    PRESENTED.store(true, Ordering::Relaxed);
}

/// Logs the age of the program file, then watches the launch from its own
/// thread: after [`STALL_AFTER`] with no [`presented`] frame, it logs one
/// sample of the main thread each [`STALL_SAMPLE_EVERY`]. Call it from the main
/// thread's process, after the app log is installed.
pub fn watch_for_stall() {
    // A slow first launch after an install or a build is a separate case from
    // a slow launch of an old program.
    tracing::info!(
        target: "gui_startup",
        binary_age_s = binary_age().map(|age| age.as_secs()),
        "the program file's age"
    );
    let watch = std::thread::Builder::new()
        .name("startup-watch".to_owned())
        .spawn(|| {
            std::thread::sleep(STALL_AFTER);
            for _ in 0..STALL_SAMPLES {
                if PRESENTED.load(Ordering::Relaxed) {
                    return;
                }
                log_stall_sample();
                std::thread::sleep(STALL_SAMPLE_EVERY);
            }
        });
    if let Err(error) = watch {
        tracing::warn!(target: "gui_startup", error = %error, "the stall watch did not start");
    }
}

fn binary_age() -> Option<Duration> {
    let modified = std::env::current_exe()
        .ok()?
        .metadata()
        .ok()?
        .modified()
        .ok()?;
    modified.elapsed().ok()
}

/// One sample of the main thread, whose thread id is the process id. `state`
/// and `wchan` say what it does now (running, or the kernel function it sleeps
/// in); `cpu_ms` and `major_faults` are totals, so their change between two
/// samples says whether it computes, reads from disk, or only waits.
fn log_stall_sample() {
    let task = format!("/proc/self/task/{}", std::process::id());
    let stat = std::fs::read_to_string(format!("{task}/stat")).unwrap_or_default();
    let wchan = std::fs::read_to_string(format!("{task}/wchan")).unwrap_or_default();
    let sample = parse_stat(&stat);
    tracing::warn!(
        target: "gui_startup",
        elapsed_ms = elapsed_ms().unwrap_or_default(),
        state = sample.map(|s| s.state.to_string()),
        wchan = %wchan,
        cpu_ms = sample.map(|s| s.cpu_ms),
        major_faults = sample.map(|s| s.major_faults),
        "no frame yet"
    );
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ThreadStat {
    state: char,
    major_faults: u64,
    cpu_ms: u64,
}

/// Reads a `/proc/<pid>/stat` line. The thread name can hold spaces and `)`, so
/// the fields start after the last `)`.
fn parse_stat(stat: &str) -> Option<ThreadStat> {
    let (_, fields) = stat.rsplit_once(')')?;
    let fields: Vec<&str> = fields.split_whitespace().collect();
    let number = |index: usize| fields.get(index)?.parse::<u64>().ok();
    // Indexes count from `state`, field 3 of proc(5). A tick is 10 ms
    // (`USER_HZ` is 100).
    Some(ThreadStat {
        state: fields.first()?.chars().next()?,
        major_faults: number(9)?,
        cpu_ms: (number(11)? + number(12)?) * 10,
    })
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

#[cfg(test)]
mod tests {
    use super::{ThreadStat, parse_stat};

    #[test]
    fn a_stat_line_gives_state_faults_and_cpu_time() {
        let line = "12 (mbv) gui) D 1 12 12 0 -1 4194560 900 0 7 0 25 5 0 0 20 0 9 0";

        assert_eq!(
            parse_stat(line),
            Some(ThreadStat {
                state: 'D',
                major_faults: 7,
                cpu_ms: 300,
            })
        );
    }
}
