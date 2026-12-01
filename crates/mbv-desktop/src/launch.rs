//! Process launches: the executable a launcher starts, the detached spawn, and
//! the desktop notification.
//!
//! Both the local-daemon spawn and the `--pin` launcher start a fresh mbv from
//! the build the running process came from.

use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The binary path a launch starts from.
///
/// After the started file is unlinked, Linux `current_exe()` ends in
/// ` (deleted)` and spawn fails with ENOENT. Then start from the launcher's
/// `/proc/{launcher_pid}/exe`, which names the same build while the launcher
/// runs.
#[must_use]
pub fn launch_exe(current: &Path, launcher_pid: u32) -> PathBuf {
    if current.to_string_lossy().ends_with(" (deleted)") {
        PathBuf::from(format!("/proc/{launcher_pid}/exe"))
    } else {
        current.to_path_buf()
    }
}

fn to_io(e: nix::Error) -> std::io::Error {
    std::io::Error::from_raw_os_error(e as i32)
}

/// Null stdin and stdout, the given stderr, and a new session via `setsid`
/// in `pre_exec`.
pub fn detach(cmd: &mut Command, stderr: Stdio) {
    cmd.stdin(Stdio::null());
    cmd.stdout(Stdio::null());
    cmd.stderr(stderr);
    // SAFETY: The child-side hook only creates a new session before exec.
    unsafe {
        cmd.pre_exec(|| {
            nix::unistd::setsid().map_err(to_io)?;
            Ok(())
        })
    };
}

/// Best-effort `notify-send`, matching the TUI's system notifications; a
/// missing binary is only logged. Also the launch-failure notification path for
/// the daemon's `notify` hook.
pub fn notify(message: &str) {
    let result = Command::new("notify-send")
        .arg("--app-name=mbv")
        .arg("mbv")
        .arg(message)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    match result {
        Ok(status) if status.success() => {}
        Ok(status) => tracing::warn!(
            name: "startup.pin.notify.failed",
            target: "startup",
            code = status.code().unwrap_or(-1),
            "notify-send failed"
        ),
        Err(error) => tracing::warn!(
            name: "startup.pin.notify.failed",
            target: "startup",
            { error = %error },
            "notify-send could not run"
        ),
    }
}

#[cfg(test)]
mod tests;
