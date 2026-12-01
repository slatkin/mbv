//! Process launches: the executable a launcher starts, the detached spawn, the
//! panel's `pinwin` requests, and the desktop notification.
//!
//! Both the local-daemon spawn and the `--pin` launcher start a fresh mbv from
//! the build the running process came from (spec pin-swap "Launches start the
//! Owner's own build after its binary file changes"). The pinned panel is a
//! process-wide singleton: `pinwin` allows one panel at a time and a second
//! `--pin` shows the running panel. Every panel request leaves this process as
//! one `pinwin` child, and the panel socket is passed in by the caller: the
//! Owner host has none (its starting Client removed `PINWIN_SOCKET`), the TUI
//! and the core pass the claimed one.

use std::fmt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The variable pinwin sets on the Client it runs inside a panel: the daemon
/// socket that serves that panel.
const PINWIN_SOCKET_ENV: &str = "PINWIN_SOCKET";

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

/// Why the `pinwin` program could not be spawned. A missing binary asks for an
/// install; any other failure names its cause.
#[derive(Debug)]
pub struct PinSpawnError(std::io::Error);

impl PinSpawnError {
    fn new(error: std::io::Error) -> Self {
        Self(error)
    }
}

impl From<std::io::Error> for PinSpawnError {
    fn from(error: std::io::Error) -> Self {
        Self(error)
    }
}

impl fmt::Display for PinSpawnError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0.kind() == std::io::ErrorKind::NotFound {
            f.write_str("pinwin is not installed")
        } else {
            write!(f, "pinwin could not start: {}", self.0)
        }
    }
}

impl std::error::Error for PinSpawnError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.0)
    }
}

/// Why one `pinwin` request did not finish.
#[derive(Debug)]
pub enum PinRequestError {
    /// The `pinwin` program could not be spawned.
    Spawn(PinSpawnError),
    /// `pinwin` ran and refused the request.
    Refused(String),
}

impl fmt::Display for PinRequestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spawn(error) => error.fmt(f),
            Self::Refused(reason) => f.write_str(reason),
        }
    }
}

impl std::error::Error for PinRequestError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Spawn(error) => Some(error),
            Self::Refused(_) => None,
        }
    }
}

/// The result a finished `pinwin` request reports: exit 0 is
/// success, exit 1 is pinwin's own reason from stderr, exit 2 is a usage
/// mismatch between mbv and pinwin, and any other ending is a failure that
/// names it.
pub fn request_result(code: Option<i32>, stderr: &str) -> Result<(), String> {
    match code {
        Some(0) => Ok(()),
        Some(1) => {
            let reason = stderr.trim();
            if reason.is_empty() {
                Err("pinwin refused the request".to_string())
            } else {
                Err(reason.to_string())
            }
        }
        Some(2) => Err(
            "pinwin rejected the command line: mbv and pinwin disagree on the pinwin CLI"
                .to_string(),
        ),
        Some(code) => Err(format!("pinwin exited with status {code}")),
        None => Err("pinwin ended by a signal".to_string()),
    }
}

/// Run one `pinwin` request against the panel daemon at `socket`, or against
/// pinwin's own default when `socket` is `None`. The child is the untested
/// boundary; the argv it runs and the result it maps to are pure.
pub fn run_request(argv: &[String], socket: Option<&str>) -> Result<(), PinRequestError> {
    let mut command = Command::new("pinwin");
    command.args(argv);
    if let Some(socket) = socket {
        command.env(PINWIN_SOCKET_ENV, socket);
    }
    let output = command
        .output()
        .map_err(|error| PinRequestError::Spawn(PinSpawnError::new(error)))?;
    request_result(
        output.status.code(),
        &String::from_utf8_lossy(&output.stderr),
    )
    .map_err(PinRequestError::Refused)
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
