//! Unit tests for the shared launch path rule and the `pinwin` request runner.

use super::{PinSpawnError, launch_exe, request_result};
use std::path::{Path, PathBuf};

/// Regression for the Owner log `daemon.pin_swap.spawn_failed …
/// "… (deleted)"` (2026-10-10 and 2026-10-11): when `current_exe()` ends
/// in ` (deleted)` the started file is gone, so the launch falls back to
/// the launcher's `/proc/<pid>/exe`; a live path is returned unchanged.
#[rstest::rstest]
#[case::live_path_is_returned_unchanged("/usr/bin/mbv", 4242, "/usr/bin/mbv")]
#[case::deleted_suffix_falls_back_to_launcher_proc_exe(
    "/home/u/target/debug/mbv (deleted)",
    4242,
    "/proc/4242/exe"
)]
fn launch_exe_falls_back_to_the_launcher_binary_when_current_is_deleted(
    #[case] current: &str,
    #[case] launcher_pid: u32,
    #[case] expected: &str,
) {
    assert_eq!(
        launch_exe(Path::new(current), launcher_pid),
        PathBuf::from(expected)
    );
}

/// A missing `pinwin` asks for an install; any other spawn failure names its
/// cause.
#[rstest::rstest]
#[case::missing(std::io::ErrorKind::NotFound, "pinwin is not installed")]
#[case::denied(
    std::io::ErrorKind::PermissionDenied,
    "pinwin could not start: permission denied"
)]
fn pin_spawn_error_names_the_cause(#[case] kind: std::io::ErrorKind, #[case] expected: &str) {
    assert_eq!(
        PinSpawnError::new(std::io::Error::from(kind)).to_string(),
        expected
    );
}

/// Exit 0 is success, exit 1 is pinwin's own reason, exit 2 is a
/// usage mismatch, and any other ending names the ending.
#[rstest::rstest]
#[case::success(Some(0), "", Ok(()))]
#[case::refused(
    Some(1),
    "pinwin: no panel named mbv\n",
    Err("pinwin: no panel named mbv".to_string())
)]
#[case::refused_without_a_reason(Some(1), "  \n", Err("pinwin refused the request".to_string()))]
#[case::usage_mismatch(
    Some(2),
    "usage: pinwin <command> [options]\n",
    Err("pinwin rejected the command line: mbv and pinwin disagree on the pinwin CLI".to_string())
)]
#[case::other_status(Some(3), "", Err("pinwin exited with status 3".to_string()))]
#[case::signal(None, "", Err("pinwin ended by a signal".to_string()))]
fn request_result_maps_the_exit_code_and_stderr(
    #[case] code: Option<i32>,
    #[case] stderr: &str,
    #[case] expected: Result<(), String>,
) {
    assert_eq!(request_result(code, stderr), expected);
}
