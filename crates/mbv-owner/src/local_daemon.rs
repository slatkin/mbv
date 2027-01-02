//! The per-user Owner process (design D8 of `3-add-owner-program`).
//!
//! Ported from `relay::spawn_detached` / `run_relay_main`, minus everything
//! pty-related: no pty, no winsize, no byte-pipe multiplexing, no eviction.
//! The Owner here is just `crates/mbv-daemon/src/run.rs::run_local_with_options`
//! running headless in a detached process; clients reach it exactly the way
//! any other `DaemonEndpoint::Local` client does.
//!
//! Roles:
//! - The **launcher** (a Client with `stay_alive` set) starts an Owner
//!   through `mbv_client_core::owner_link::start_owner`, then attaches to it as an
//!   ordinary client (`App::new_remote`).
//! - The **Owner process** is the `mbv-owner` program, entered via
//!   [`run_local_daemon_main`], which never returns.
//!
//! Only the Owner's own half lives here: the window launch, the tray hooks,
//! the MPRIS publishers it starts, and the run loop. The Client half — the
//! argv, the display environment, and the detached spawn that waits for the
//! control socket — lives beside the Owner link in
//! `mbv_client_core::owner_link`, because a Client starts the Owner.

use std::os::fd::AsRawFd;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use mbv_daemon::DaemonArtworkHandle;
use mbv_desktop::launch::detach;
use mbv_desktop::mpris::PublisherConfig;

use crate::art_resolver::{ArtResolver, ArtSources};
use crate::remote_follow::{self, FollowedPlayer};

/// The GUI Client program: Open and the Tray's Pin with no GUI window start it.
const GUI_PROGRAM: &str = "mbv";

/// The reason a launch without its held program reports: no Client can run
/// the Owner's own build then (spec pin-swap "No Client program beside the
/// Owner program").
fn missing_program(name: &str) -> String {
    format!("cannot start a Client: no {name} program sits beside mbv-owner")
}

/// A sibling Client program the Owner holds from start (design D9).
///
/// A launch must start the build the Owner itself runs, not whatever the
/// installed path names after a package upgrade. The open file is held for the
/// Owner's lifetime: the descriptor names the inode that was there at start.
struct HeldProgram {
    /// The open file, `O_CLOEXEC` as `File::open` gives it. It must outlive
    /// the Owner, because [`HeldProgram::launch`] names its descriptor.
    file: std::fs::File,
    /// The path the file was opened from: the program beside `mbv-owner`.
    path: PathBuf,
    /// The `(dev, ino)` the Owner opened.
    inode: (u64, u64),
}

/// The held program as one launch sees it (design D9): the inode the Owner
/// opened, the path it opened, and the descriptor that still names it.
#[derive(Debug)]
struct LaunchProgram {
    /// The `(dev, ino)` the Owner opened at start.
    inode: (u64, u64),
    /// The path the Owner opened: the program beside `mbv-owner`.
    path: PathBuf,
    /// `/proc/<owner pid>/fd/<n>` for the held file. It names the held inode
    /// from any process of the same user, also from the terminal emulator an
    /// Unpin or Open launch starts.
    descriptor: PathBuf,
}

impl HeldProgram {
    /// Opens the program `name` beside the Owner's own program. `None` means
    /// no such program sat there at start, and no launch can start the
    /// Owner's own build of it.
    fn open_beside_owner(name: &str) -> Option<Self> {
        let owner = std::env::current_exe().ok()?;
        let path = owner.parent()?.join(name);
        let file = std::fs::File::open(&path).ok()?;
        let metadata = file.metadata().ok()?;
        Some(Self {
            file,
            path,
            inode: (metadata.dev(), metadata.ino()),
        })
    }

    /// The `(dev, ino)` the held path names now: a replaced file answers
    /// another inode, and a removed one answers nothing.
    fn current_inode(&self) -> Option<(u64, u64)> {
        let metadata = std::fs::metadata(&self.path).ok()?;
        Some((metadata.dev(), metadata.ino()))
    }

    /// The held program as a launch sees it.
    fn launch(&self) -> LaunchProgram {
        LaunchProgram {
            inode: self.inode,
            path: self.path.clone(),
            descriptor: PathBuf::from(format!(
                "/proc/{}/fd/{}",
                std::process::id(),
                self.file.as_raw_fd()
            )),
        }
    }
}

/// The path one launch starts (design D9): the held path while it still
/// names the held inode, else the Owner's descriptor for that inode. A path
/// that names another build must never start a Client, because the attach
/// gate refuses it.
fn launch_path(held: &LaunchProgram, current_inode: Option<(u64, u64)>) -> &Path {
    match current_inode {
        Some(current) if current == held.inode => &held.path,
        _ => &held.descriptor,
    }
}

/// Pure argv resolution for the window-launch command.
///
/// `Pinned` runs `mbv --pin` (a GUI window that starts pinned). `Open`
/// runs `mbv`. Neither needs a terminal.
///
/// `held` is the GUI program the Owner holds, and `current_inode` is the inode
/// its path names now. No held program fails, because the launch cannot then
/// start the Owner's own build.
fn open_argv(
    flavor: mbv_daemon::LaunchFlavor,
    held: Option<&LaunchProgram>,
    current_inode: Option<(u64, u64)>,
) -> Result<Vec<String>, String> {
    let exe = match held {
        Some(held) => launch_path(held, current_inode)
            .to_string_lossy()
            .into_owned(),
        None => return Err(missing_program(GUI_PROGRAM)),
    };
    match flavor {
        mbv_daemon::LaunchFlavor::Pinned => Ok(vec![exe, "--pin".to_string()]),
        mbv_daemon::LaunchFlavor::Open => Ok(vec![exe]),
    }
}

/// Detached launch of the replacement Client: stdin,
/// stdout and stderr null, and `setsid` in `pre_exec`, the same as the
/// Client's Owner spawn (`mbv_client_core::owner_link::start_owner`). The Owner's
/// environment already carries the session display variables.
fn detached_open_command(argv: &[String]) -> Command {
    let mut cmd = Command::new(&argv[0]);
    cmd.args(&argv[1..]);
    detach(&mut cmd, Stdio::null());
    cmd
}

/// The Owner's window launch (design D9): the command that starts one GUI
/// window for `flavor`, from the held GUI program. The held path may name
/// another build now (a package upgrade, or a removed file), so its inode is
/// read per launch.
fn launch_open_command(
    flavor: mbv_daemon::LaunchFlavor,
    held: Option<&HeldProgram>,
) -> Result<Command, String> {
    let current_inode = held.and_then(HeldProgram::current_inode);
    let program = held.map(HeldProgram::launch);
    let argv = open_argv(flavor, program.as_ref(), current_inode)?;
    Ok(detached_open_command(&argv))
}

/// The Local role's Player-ready hook: starts the Owner's two MPRIS publishers
/// (owner-publishes-remote-mpris design D8) and stores the handle the Tray
/// reads when it starts. The packaged `mbvd` passes a no-op hook, so it starts
/// no publisher.
fn owner_player_ready_hook(
    player_handle: std::sync::Arc<std::sync::Mutex<Option<mbv_daemon::DaemonPlayerHandle>>>,
    followed: FollowedPlayer,
) -> Box<dyn FnOnce(mbv_daemon::DaemonPlayerHandle)> {
    Box::new(move |handle| {
        start_publishers(&handle, &followed);
        *player_handle.lock().unwrap() = Some(handle);
    })
}

/// Starts the Owner's two publishers (design D2): local playback under the
/// local name, and the Player owner the Owner follows under the remote name.
///
/// Test builds build both configs and drop them, so the wiring stays
/// type-checked without a test process claiming an MPRIS bus name (issue
/// #757).
fn start_publishers(handle: &mbv_daemon::DaemonPlayerHandle, followed: &FollowedPlayer) {
    let publishers = [
        local_publisher(handle),
        followed_publisher(handle, followed),
    ];
    #[cfg(not(test))]
    for config in publishers {
        mbv_desktop::mpris::start_publisher(config);
    }
    #[cfg(test)]
    drop(publishers);
}

/// The local player's publisher (design D2): the local bus name, a rule that
/// always holds while the Owner runs, and its own art resolver.
fn local_publisher(handle: &mbv_daemon::DaemonPlayerHandle) -> PublisherConfig {
    let status = std::sync::Arc::clone(&handle.status);
    let transport = handle.transport_tx.clone();
    let artwork = handle.artwork.clone();
    let resolver = art_resolver(&handle.artwork);
    PublisherConfig {
        name: mbv_desktop::mpris::LOCAL_PLAYER_NAME,
        status: Box::new(move || status.lock().unwrap().clone()),
        send: Box::new(move |command| {
            let _ = transport.send(command);
        }),
        publish: Box::new(|| true),
        art: Box::new(move || resolver.resolve(&artwork.active_item()?)),
    }
}

/// The followed Player owner's publisher (design D2, D3): the remote bus name,
/// `remote_publishes` as its rule, and its own art resolver fed from the
/// followed queue's active slot.
fn followed_publisher(
    handle: &mbv_daemon::DaemonPlayerHandle,
    followed: &FollowedPlayer,
) -> PublisherConfig {
    let local = std::sync::Arc::clone(&handle.status);
    let rule = followed.clone();
    let status = followed.clone();
    let send = followed.clone();
    let active = followed.clone();
    let resolver = art_resolver(&handle.artwork);
    PublisherConfig {
        name: mbv_desktop::mpris::REMOTE_PLAYER_NAME,
        status: Box::new(move || status.status().unwrap_or_default()),
        send: Box::new(move |command| send.send(command)),
        publish: Box::new(move || {
            let local = local.lock().unwrap().clone();
            mbv_desktop::mpris::remote_publishes(rule.status().as_ref(), &local)
        }),
        art: Box::new(move || resolver.resolve(&active.active_item()?)),
    }
}

/// One publisher's art resolver (design D8): the image cache the queue cards
/// write, the stage entry `PlayerArtworkHandle` reads and writes, and at most
/// one fetch per item on a worker thread.
///
/// Both publishers read the local user's own Service credentials through
/// `artwork`, and each keeps its own answer, so one publisher's item never
/// answers the other's.
fn art_resolver(artwork: &DaemonArtworkHandle) -> ArtResolver {
    let item_path = artwork.clone();
    let fetch = artwork.clone();
    ArtResolver::new(
        ArtSources {
            cache_path: Box::new(mbv_config::image_disk_cache_path),
            item_path: Box::new(move |item| item_path.cached_path_for_item(item)),
            fetch: Box::new(move |item| {
                if let mbv_queue::QueueItem::Filesystem(track) = item {
                    fetch_filesystem_mpris_art(track);
                } else {
                    let _ = fetch.fetch_for_item(item);
                }
            }),
        },
        Box::new(spawn_fetch),
    )
}

/// Resolves a local Filesystem track's cover from disk (folder image in the
/// track's folder or parent album folder for a disc sub-folder, else the
/// track's embedded picture) and writes it into the on-disk image cache so
/// MPRIS can publish `mpris:artUrl` without touching music folders on the poll
/// thread. Another machine's track is never read (`filesystem-playback` spec).
fn fetch_filesystem_mpris_art(track: &mbv_queue::FilesystemQueueItem) {
    if track.origin != mbv_filesystem::this_machine_str() {
        return;
    }
    let root = std::path::Path::new(&track.library);
    let track_path = root.join(&track.path);
    let Some(parent) = track_path.parent() else {
        return;
    };
    let cover = mbv_filesystem::album_cover(parent, None)
        .or_else(|| {
            parent
                .parent()
                .filter(|album| album.starts_with(root) && *album != root)
                .and_then(|album| mbv_filesystem::album_cover(album, None))
        })
        .or_else(|| mbv_filesystem::album_cover(parent, Some(&track_path)));
    let Some(cover) = cover else {
        return;
    };
    let bytes = match cover {
        mbv_filesystem::Cover::File(path) => std::fs::read(&path).ok(),
        mbv_filesystem::Cover::Embedded(path) => mbv_filesystem::embedded_picture(&path),
    };
    if let Some(bytes) = bytes {
        mbv_config::write_image_disk_cache(
            &crate::art_resolver::filesystem_stage_cache_key(track),
            &bytes,
        );
    }
}

/// Runs one art fetch on its own thread, so no publisher's poll waits for a
/// server (design D8).
fn spawn_fetch(job: Box<dyn FnOnce() + Send>) {
    if let Err(error) = std::thread::Builder::new()
        .name("owner-art-fetch".to_string())
        .spawn(job)
    {
        tracing::warn!(
            name: "local_daemon.art_fetch.spawn_failed",
            target: "local_daemon",
            error = %error,
            "art fetch thread failed to start"
        );
    }
}

/// The `mbv-owner` entry: the Owner process run loop. Never returns.
pub fn run_local_daemon_main() -> ! {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "-h" || arg == "--help") {
        crate::print_usage();
        std::process::exit(0);
    }
    let log_spec = match mbv_core::applog::parse_log_level_arg(&args) {
        Ok(spec) => spec.unwrap_or_default(),
        Err(error) => {
            crate::print_usage();
            eprintln!("{error}");
            std::process::exit(1);
        }
    };

    // SIGTERM must be blocked before this program starts its first thread,
    // which `OutputHost::start` does below: a thread that starts with the
    // signal unblocked takes its default action and ends the process at once,
    // so no graceful shutdown runs (invariant 48). The daemon's `sigwait`
    // thread owns SIGTERM from here on.
    mbv_daemon::block_shutdown_signal();

    // The daemon IS the SIGHUP firewall: closing the launching terminal
    // must not kill it (belt-and-suspenders with the setsid() done at
    // spawn time in the Client's Owner spawn).
    // SAFETY: Installing SIGHUP ignore is valid for this daemon process and
    // the action uses no handler pointer or uninitialized state.
    unsafe {
        let sa = nix::sys::signal::SigAction::new(
            nix::sys::signal::SigHandler::SigIgn,
            nix::sys::signal::SaFlags::empty(),
            nix::sys::signal::SigSet::empty(),
        );
        let _ = nix::sys::signal::sigaction(nix::sys::signal::Signal::SIGHUP, &sa);
    }

    let state_dir = mbv_config::state_dir();
    mbv_core::applog::init(false, Some(state_dir.join("local-daemon.log")), &log_spec);
    tracing::info!(name: "local_daemon.process.starting", target: "local_daemon", "local daemon starting");

    let config = match mbv_config::load_config() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("mbv: local daemon: {e}");
            std::process::exit(1);
        }
    };

    // Acquire the single-instance lock and write our PID before binding the
    // control socket, so `mbv -q` can find us (the launcher already dropped
    // its own liveness-probe guard before spawning us).
    let lock_path = mbv_config::owner_lock_path();
    let socket_path = mbv_daemon::socket_path();
    let mut guard = match mbv_daemon::resolve(&socket_path, &lock_path) {
        Ok(mbv_daemon::Resolution::Fresh(guard)) => guard,
        Ok(_) => {
            eprintln!("mbv: local daemon: another instance took ownership before startup");
            std::process::exit(1);
        }
        Err(e) => {
            eprintln!("mbv: local daemon: single-instance check failed: {e}");
            std::process::exit(1);
        }
    };
    if let Err(e) = guard.write_pid() {
        tracing::warn!(
            name: "local_daemon.lock.write_failed",
            target: "local_daemon",
            error = %e,
            "failed to write pid into lock file"
        );
    }
    if let Err(e) = mbv_config::load_or_create_control_credential() {
        eprintln!("mbv: local daemon: cannot load Control credential: {e}");
        std::process::exit(1);
    }

    // Player ownership does not depend on Remote Service availability. The
    // Local role retains its existing Control-credential contract. Whether
    // the Tray is enabled is decided per call by the daemon loop from the
    // live Owner settings' `tray_enabled` (derived by `Config::tray_enabled`,
    // the single source of that rule); the hook is
    // callable more than once and clones the handle each time.
    let player_handle: std::sync::Arc<std::sync::Mutex<Option<mbv_daemon::DaemonPlayerHandle>>> =
        std::sync::Arc::new(std::sync::Mutex::new(None));
    let player_handle_for_tray = std::sync::Arc::clone(&player_handle);

    // The Owner's link to the Player owner it follows (owner-publishes-remote-mpris
    // design D7): the ctrl hook reports targets, the follower thread owns the
    // connect, and both publishers read the live link.
    let followed = FollowedPlayer::default();
    let follow_remote = remote_follow::start(followed.clone());

    // Hold the sibling `mbv` from start (design D9): a Pin or Open window
    // launch after the installed file changes still starts the build this
    // Owner runs. The file stays open for the Owner's lifetime; the launches
    // read only its path and inode.
    let held_gui = HeldProgram::open_beside_owner(GUI_PROGRAM);

    // Start this machine's output worker and BlueZ watcher before the daemon
    // runs (output-priority design D1): the Owner is the only process that
    // writes the routing of mbv's streams. A worker that does not start leaves
    // the hook `None`, and the Owner then reports PipeWire unreachable (design
    // D6).
    let output_devices = crate::output_host::OutputHost::start()
        .map(|host| Box::new(host) as Box<dyn mbv_daemon::OutputDeviceHost>);

    // `Ok` is unreachable: the daemon loop never returns — shutdown always
    // ends in `process::exit`. Only a startup failure reaches this point.
    let Err(error) = mbv_daemon::run_local_with_options(
        mbv_daemon::DaemonStartupContext::new(config, mbv_daemon::DaemonRole::Local),
        false,
        mbv_daemon::DaemonRuntimeHooks {
            on_player_ready: owner_player_ready_hook(player_handle, followed),
            on_tray_ready: Box::new(move |shutdown_tx| {
                let handle = player_handle_for_tray.lock().unwrap().clone()?;
                mbv_desktop::tray::spawn(
                    shutdown_tx,
                    handle.status,
                    handle.transport_tx,
                    handle.attached_clients,
                    handle.snapclient_tray,
                )
            }),
            open_command: Box::new(move |flavor| launch_open_command(flavor, held_gui.as_ref())),
            notify: Box::new(mbv_desktop::launch::notify),
            on_started: Box::new(|_| {}),
        },
        // The Local daemon owns the Cast connector and hosts an Emby
        // Session output; see `LocalOutputHooks` for the entry-point rule.
        mbv_daemon::LocalOutputHooks {
            cast_connector: mbv_daemon::local_cast_connector(),
            emby_session_output: true,
            output_devices,
            follow_remote: Some(follow_remote),
        },
    );
    eprintln!("mbv: local daemon: {error}");
    std::process::exit(1);
}

#[cfg(test)]
mod tests {
    use super::*;
    use mbv_daemon::LaunchFlavor::{Open, Pinned};
    use rstest::rstest;

    /// The `(dev, ino)` the Owner opened at start, and the one the path
    /// answers after a package replaced the file.
    const HELD: (u64, u64) = (1, 2);
    const REPLACED: (u64, u64) = (3, 4);

    /// The held GUI program: a fixed path and its Owner descriptor, so a case
    /// varies only the inodes.
    fn held_program() -> LaunchProgram {
        LaunchProgram {
            inode: HELD,
            path: PathBuf::from(format!("/usr/bin/{GUI_PROGRAM}")),
            descriptor: PathBuf::from("/proc/4242/fd/7"),
        }
    }

    /// Resolves one launch the way the open hook in
    /// [`run_local_daemon_main`] does. `held_inode` is `None` when `mbv` did
    /// not sit beside `mbv-owner` at start.
    fn resolve(
        flavor: mbv_daemon::LaunchFlavor,
        held_inode: Option<(u64, u64)>,
        current_inode: Option<(u64, u64)>,
    ) -> Result<Vec<String>, String> {
        let program = held_inode.map(|inode| LaunchProgram {
            inode,
            ..held_program()
        });
        open_argv(flavor, program.as_ref(), current_inode)
    }

    /// add-gui-pin-window design D13: `Pinned` runs the held GUI with
    /// `--pin`, and `Open` runs it alone. Under 3-add-owner-program design D9
    /// a launch starts the held path while it still names the held inode, else
    /// the Owner's descriptor for that inode.
    #[rstest]
    #[case::pinned_runs_the_held_gui_with_the_pin_flag(
        Pinned,
        Some(HELD),
        Some(HELD),
        vec!["/usr/bin/mbv".to_string(), "--pin".to_string()]
    )]
    #[case::pinned_after_the_gui_path_changed_starts_the_owner_descriptor(
        Pinned,
        Some(HELD),
        Some(REPLACED),
        vec!["/proc/4242/fd/7".to_string(), "--pin".to_string()]
    )]
    #[case::open_starts_the_gui_with_no_terminal(
        Open,
        Some(HELD),
        Some(HELD),
        vec!["/usr/bin/mbv".to_string()]
    )]
    fn open_argv_resolves_the_window_client_command(
        #[case] flavor: mbv_daemon::LaunchFlavor,
        #[case] held_inode: Option<(u64, u64)>,
        #[case] current_inode: Option<(u64, u64)>,
        #[case] expected: Vec<String>,
    ) {
        assert_eq!(resolve(flavor, held_inode, current_inode), Ok(expected));
    }

    /// Contract: 3-add-owner-program spec pin-swap "No Client program beside
    /// the Owner program" — with no held GUI program the launch fails and the
    /// reason names `mbv`, so the desktop notification does too.
    #[test]
    fn a_launch_without_a_held_gui_program_names_it() {
        let error = resolve(Pinned, None, Some(HELD))
            .expect_err("a launch without a held program must fail");
        assert!(
            error.contains("no mbv "),
            "error must name the missing program"
        );
    }
}
