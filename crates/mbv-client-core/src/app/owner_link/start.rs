//! Starting this machine's Owner process (design D3 of
//! `split-tui-gui-clients`): the argv the Owner takes, the graphical session's
//! display environment, and the detached spawn that waits for the Owner's
//! control socket.
//!
//! Both Clients reach this through [`super::start_owner`]. The Owner itself
//! is the `mbv-owner` program ([`super::owner_program`], design D8 of
//! `3-add-owner-program`).

use std::io::{self, Read};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use mbv_ctrl::SWAP_TOKEN_ENV;
use mbv_desktop::launch::detach;

const READY_TIMEOUT: Duration = Duration::from_secs(5);
const READY_POLL_INTERVAL: Duration = Duration::from_millis(20);

/// The argv that makes a fresh `mbv-owner` the Owner process, forwarding only
/// an explicit log level.
pub(in crate::app) fn local_daemon_args(
    log_level: Option<mbv_core::applog::LogSpec>,
) -> Vec<String> {
    let mut args = Vec::new();
    if let Some(spec) = log_level {
        args.extend(["--log-level".to_string(), spec.to_string()]);
    }
    args
}

const DISPLAY_VARS: [&str; 3] = ["WAYLAND_DISPLAY", "DISPLAY", "XAUTHORITY"];

/// The variable pinwin sets on a Client it runs inside a panel: the name of
/// that panel. The Owner strips it from its own environment.
const PINWIN_PANEL_ENV: &str = "PINWIN_PANEL";

/// The variable pinwin sets beside [`PINWIN_PANEL_ENV`]: the daemon socket
/// that serves that panel. The Owner strips it from its own environment.
const PINWIN_SOCKET_ENV: &str = "PINWIN_SOCKET";

/// The panel variables and the Open token a launching Client carries from its
/// own start-up. The Owner and every process it starts must not inherit them
/// (design D9 of `3-add-owner-program`): Open launch of a TUI builds its own
/// claim.
const CLAIMED_ENV: [&str; 3] = [PINWIN_PANEL_ENV, PINWIN_SOCKET_ENV, SWAP_TOKEN_ENV];

/// The Wayland socket fd the GUI Client's pinned-window path sets while its
/// own event loop runs (design D4 of `add-gui-pin-window`). The Owner and
/// mpv must not inherit it, so the spawn removes it as it removes the
/// claimed panel variables.
const WAYLAND_SOCKET_ENV: &str = "WAYLAND_SOCKET";

/// Display variables from `systemctl --user show-environment` output; `None`
/// unless it names a Wayland or X11 display.
fn display_env_from(show_environment: &str) -> Option<Vec<(&'static str, String)>> {
    let vars: Vec<_> = DISPLAY_VARS
        .into_iter()
        .filter_map(|name| {
            show_environment
                .lines()
                .find_map(|line| line.strip_prefix(name)?.strip_prefix('='))
                .map(|value| (name, value.to_string()))
        })
        .collect();
    vars.iter()
        .any(|(name, _)| *name != "XAUTHORITY")
        .then_some(vars)
}

/// The graphical session's display, as exported to the systemd user manager.
/// The launcher's own env can't be trusted: an SSH login has no display (or a
/// forwarded one), and every later client attaches to this daemon's mpv.
fn session_display_env() -> Option<Vec<(&'static str, String)>> {
    let output = match Command::new("systemctl")
        .args(["--user", "show-environment"])
        .stderr(Stdio::null())
        .output()
    {
        Ok(output) if output.status.success() => output,
        Ok(output) => {
            tracing::warn!(
                name: "local_daemon.environment.query_failed",
                target: "local_daemon",
                status = %output.status,
                "systemctl --user show-environment failed"
            );
            return None;
        }
        Err(e) => {
            tracing::warn!(
                name: "local_daemon.environment.query_failed",
                target: "local_daemon",
                error = %e,
                "cannot run systemctl --user show-environment"
            );
            return None;
        }
    };
    let env = display_env_from(&String::from_utf8_lossy(&output.stdout));
    if env.is_none() {
        tracing::warn!(
            name: "local_daemon.environment.display_missing",
            target: "local_daemon",
            "systemd user manager exports no display; inheriting launcher's"
        );
    }
    env
}

/// Fork+detach the Owner program and wait until its control socket is ready.
/// `exe` is the `mbv-owner` program that becomes the Owner
/// ([`super::owner_program`]). On failure -- including the Owner exiting
/// early because the cached token is missing/invalid -- returns the reason
/// so the still-live launching Client can report it, rather than the Owner
/// failing silently in the background.
pub(in crate::app) fn spawn_detached(
    exe: &Path,
    socket_path: &str,
    log_level: Option<mbv_core::applog::LogSpec>,
) -> Result<(), mbv_remote_player::RemotePlayerError> {
    let mut cmd = Command::new(exe);
    cmd.args(local_daemon_args(log_level));
    // The TUI Client empties these from its own environment at start-up; the
    // GUI Client claims none, so an Owner it starts from a shell inside a
    // pinned panel would otherwise pass the panel identity and the swap token
    // on to its own Pin, Unpin, and Open launches.
    for name in CLAIMED_ENV {
        cmd.env_remove(name);
    }
    cmd.env_remove(WAYLAND_SOCKET_ENV);
    if let Some(display_env) = session_display_env() {
        for name in DISPLAY_VARS {
            cmd.env_remove(name);
        }
        cmd.envs(display_env);
    }
    // Detach into its own session (equivalent to `setsid <cmd>`), and
    // ignore SIGHUP so closing the launching terminal can't kill it --
    // belt-and-suspenders with the Owner's own SIGHUP ignore.
    detach(&mut cmd, Stdio::piped());
    let mut child = cmd
        .spawn()
        .map_err(|e| io::Error::new(e.kind(), format!("failed to start local daemon: {e}")))?;
    let mut stderr = child.stderr.take().expect("piped stderr");

    let deadline = Instant::now() + READY_TIMEOUT;
    loop {
        if UnixStream::connect(socket_path).is_ok() {
            return Ok(());
        }
        if let Ok(Some(status)) = child.try_wait() {
            let mut captured = String::new();
            let _ = stderr.read_to_string(&mut captured);
            let captured = captured.trim();
            return Err(io::Error::other(if captured.is_empty() {
                format!("local daemon exited before starting (status {status})")
            } else {
                captured.to_string()
            })
            .into());
        }
        if Instant::now() >= deadline {
            return Err(io::Error::other("local daemon did not become ready in time").into());
        }
        std::thread::sleep(READY_POLL_INTERVAL);
    }
}

#[cfg(test)]
mod tests;
