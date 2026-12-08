mod error;

pub use error::DaemonError;
use mbv_config as config;
use mbv_core::applog;
use mimalloc::MiMalloc;

#[global_allocator]
static GLOBAL: MiMalloc = MiMalloc;

/// Cap glibc malloc arenas. libmpv/ffmpeg allocate through glibc directly
/// (mimalloc only covers Rust); with mpv's ~20 threads the default
/// 8*ncores private arenas fragment freed playback memory beyond glibc's
/// top-of-arena trim, pinning tens of MB of RSS (see issue #656). Two
/// shared arenas let free pages be reused and returned. Rust allocations
/// are unaffected — they never reach glibc.
fn cap_glibc_arenas() {
    // SAFETY: mallopt is thread-unsafe only after concurrent allocation
    // begins; this runs first in main, before any threads spawn.
    unsafe {
        libc::mallopt(libc::M_ARENA_MAX, 2);
    }
}

fn print_usage() {
    eprintln!(
        "Usage: mbvd [--audio-only] [--log-level <level[,target=level...]>] [-q|--quit] [--version]"
    );
    eprintln!(
        "  --log-level accepts a level (error, warn, info, debug, trace; default info) optionally followed by target overrides, e.g. info,player=debug"
    );
}

fn daemon_running() -> bool {
    mbv_daemon::locked_owner_pid(&mbv_daemon::pid_file()).is_some()
}

fn stop_daemon() -> Result<String, DaemonError> {
    let pid = mbv_daemon::signal_owner(&mbv_daemon::pid_file())
        .map_err(|error| DaemonError::failure_context("mbvd: failed to stop daemon", error))?;
    Ok(format!("mbvd: daemon stopped (pid {pid})"))
}

#[derive(Debug, PartialEq, Eq)]
enum Action {
    Serve {
        audio_only: bool,
        log_level: applog::LogSpec,
    },
    Quit,
    Help,
    Version,
}

fn parse_action(args: &[String]) -> Result<Action, DaemonError> {
    let mut audio_only = false;
    let mut log_level = applog::LogSpec::default();
    let mut action = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--audio-only" => audio_only = true,
            "--log-level" => log_level = parse_log_level(args, &mut i)?,
            "--help" | "-h" => select_action(&mut action, Action::Help)?,
            "--version" | "-V" => select_action(&mut action, Action::Version)?,
            "--quit" | "-q" => select_action(&mut action, Action::Quit)?,
            arg => {
                return Err(DaemonError::usage(format!(
                    "mbvd: unknown argument {arg:?}"
                )));
            }
        }
        i += 1;
    }
    Ok(action.unwrap_or(Action::Serve {
        audio_only,
        log_level,
    }))
}

fn parse_log_level(args: &[String], i: &mut usize) -> Result<applog::LogSpec, DaemonError> {
    *i += 1;
    let Some(value) = args.get(*i) else {
        return Err(DaemonError::usage(
            "mbvd: --log-level requires a level or level[,target=level...] list",
        ));
    };
    applog::LogSpec::parse(value).map_err(|error| DaemonError::usage(format!("mbvd: {error}")))
}

fn select_action(action: &mut Option<Action>, next: Action) -> Result<(), DaemonError> {
    if action.is_some() {
        return Err(DaemonError::usage(
            "mbvd: action selectors are mutually exclusive",
        ));
    }
    *action = Some(next);
    Ok(())
}

fn log_path() -> std::path::PathBuf {
    config::data_dir_system_or_local().join("mbv.log")
}

fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let msg = format!("PANIC: {info}");
        eprintln!("{msg}");
        tracing::error!(name: "mbvd.panic.captured", target: "crash", error = %msg, "panic captured");
    }));
}

fn install_signal_handlers() {
    let handler = signal_handler as *const () as libc::sighandler_t;
    // SAFETY: each signal is a valid fatal signal, and handler has the C ABI
    // signature expected by libc::signal.
    unsafe {
        for &sig in &[libc::SIGSEGV, libc::SIGILL, libc::SIGBUS, libc::SIGFPE] {
            libc::signal(sig, handler);
        }
    }
}

extern "C" fn signal_handler(sig: libc::c_int) {
    let msg: &[u8] = match sig {
        libc::SIGSEGV => b"CRASH: signal SIGSEGV\n",
        libc::SIGILL => b"CRASH: signal SIGILL\n",
        libc::SIGBUS => b"CRASH: signal SIGBUS\n",
        libc::SIGFPE => b"CRASH: signal SIGFPE\n",
        _ => b"CRASH: fatal signal\n",
    };

    // SAFETY: `msg` points to a static byte string valid for `msg.len()`;
    // write is async-signal-safe, and sig is the signal currently handled.
    unsafe {
        libc::write(libc::STDERR_FILENO, msg.as_ptr().cast(), msg.len());
        libc::signal(sig, libc::SIG_DFL);
        libc::raise(sig);
    }
}

fn run() -> Result<(), DaemonError> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let action = match parse_action(&args) {
        Ok(action) => action,
        Err(error) => {
            print_usage();
            return Err(error);
        }
    };
    // Every non-serve action uses the packaged daemon's system-instance paths.
    if !matches!(action, Action::Serve { .. }) {
        // SAFETY: This CLI action runs synchronously before the daemon or worker threads start.
        unsafe { std::env::set_var("MBV_SYSTEM", "1") };
    }
    let (audio_only, log_level) = match action {
        Action::Help => {
            print_usage();
            return Ok(());
        }
        Action::Version => {
            println!("mbvd {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        Action::Quit => {
            println!("{}", stop_daemon()?);
            return Ok(());
        }
        Action::Serve {
            audio_only,
            log_level,
        } => (audio_only, log_level),
    };
    // The runtime directory is checked once at the process boundary before
    // the owner lock or control socket is taken (harden-owner-process-
    // boundaries design D4). Nothing to do on a system instance.
    if let Err(error) = config::ensure_runtime_dir() {
        return Err(DaemonError::failure(format!("mbvd: {error}")));
    }
    if daemon_running() {
        return Err(DaemonError::failure("mbvd: a daemon is already running"));
    }

    let config = config::load_config()?;
    let is_system = config::is_system_instance();
    let log_path = (!is_system).then(log_path);
    applog::init(is_system, log_path, &log_level);
    tracing::info!(name: "mbvd.startup.started", target: "startup", "mbvd starting");

    // `Ok` is unreachable: the daemon loop never returns — shutdown always
    // ends in `process::exit`. Only a startup failure reaches this point; the
    // lock-held refusal is an already-running failure (harden-owner-process-
    // boundaries 1.3).
    //
    // The packaged entry: its parameters cannot name a remote output (the
    // rule lives on `mbv_daemon::LocalOutputHooks`), so local playback is
    // mbvd's only output.
    let Err(error) = mbv_daemon::run_with_options(
        mbv_daemon::DaemonStartupContext::new(config, mbv_daemon::DaemonRole::Packaged),
        audio_only,
        mbv_daemon::DaemonRuntimeHooks {
            on_player_ready: Box::new(|_| {}),
            // Deliberately a stub: mbvd runs as a system service with no
            // user session, so there's no tray to spawn into.
            on_tray_ready: Box::new(|_| None),
            // mbvd is a headless server daemon with no desktop session, so
            // it never starts a GUI window (design D5): the hook reports that
            // and no notification could ever reach a user.
            open_command: Box::new(|_| {
                Err("mbvd has no desktop session and cannot open a GUI window".to_string())
            }),
            notify: Box::new(|_| {}),
        },
    );
    Err(DaemonError::failure(format!("mbvd: {error}")))
}

fn main() {
    cap_glibc_arenas();
    install_panic_hook();
    install_signal_handlers();
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(exit_code_for_error(&e));
    }
}

fn exit_code_for_error(error: &DaemonError) -> i32 {
    if error.is_usage_error() { 2 } else { 1 }
}

#[cfg(test)]
mod tests;
