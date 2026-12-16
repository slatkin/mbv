//! The in-process `mbvd` host the Android app starts and stops (design D5).
//!
//! `MpvService` calls [`DaemonHost::start`] once with the app's private paths,
//! and [`DaemonHost::stop`] from `onDestroy`. The daemon runs on its own Rust
//! thread through `mbv_daemon::run_embedded`, and stops through the
//! [`DaemonShutdown`] trigger it was started with: no `SIGTERM` to self.

use std::path::PathBuf;
use std::sync::mpsc;
use std::sync::{Mutex, Once, OnceLock};
use std::thread::JoinHandle;

use mbv_daemon::{
    DaemonArtworkHandle, DaemonRole, DaemonRuntimeHooks, DaemonShutdown, DaemonStartupContext,
};
use mbv_queue::QueueSlotId;

use crate::error::BridgeError;

/// The TCP `ctrl` listen address a packaged run binds when `config.toml`
/// leaves it empty, so desktop Clients on the LAN can attach (design D5).
const DEFAULT_TCP_LISTEN: &str = "0.0.0.0:9876";

/// The app plays video as well as audio, so the daemon admits video slots.
const AUDIO_ONLY: bool = false;

/// `PROP_VALUE_MAX` from Android NDK `<sys/system_properties.h>`.
#[cfg(target_os = "android")]
const PROP_VALUE_MAX: usize = 92;

#[cfg(target_os = "android")]
unsafe extern "C" {
    /// Copies the NUL-terminated Android system property `name` into `value`
    /// (which must hold at least [`PROP_VALUE_MAX`] bytes) and returns its
    /// byte length, or `0` when unset.
    fn __system_property_get(
        name: *const std::ffi::c_char,
        value: *mut std::ffi::c_char,
    ) -> std::ffi::c_int;
}

/// The app-private paths one `startDaemon` call carries (design D4, D5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StartSpec {
    pub config_dir: String,
    pub state_dir: String,
    pub cache_dir: String,
    pub runtime_dir: String,
    pub mpv_socket: String,
    pub ca_bundle: String,
}

impl StartSpec {
    /// The environment the daemon's threads inherit, as `(name, value)`.
    ///
    /// `mbv-config` reads the `XDG_*` homes for its config, state, data
    /// (`mbv.pid`), and cache files, the daemon's local `ctrl` socket lives
    /// under `XDG_RUNTIME_DIR`, and `mbv-net`'s vendored OpenSSL verifies HTTPS
    /// against `SSL_CERT_FILE` (design D4).
    fn env_pairs(&self) -> [(&'static str, &str); 6] {
        [
            ("XDG_CONFIG_HOME", &self.config_dir),
            ("XDG_STATE_HOME", &self.state_dir),
            ("XDG_DATA_HOME", &self.state_dir),
            ("XDG_CACHE_HOME", &self.cache_dir),
            ("XDG_RUNTIME_DIR", &self.runtime_dir),
            ("SSL_CERT_FILE", &self.ca_bundle),
        ]
    }
}

/// What `daemonStatusJson` reports (design D6).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub(crate) struct DaemonStatus {
    /// The TCP `ctrl` listen address `mbvd` was started with; empty before a
    /// start.
    pub listen: String,
    /// Whether the daemon thread is up.
    pub running: bool,
    /// The Services the daemon holds a setup for.
    pub services: Vec<String>,
}

impl DaemonStatus {
    /// The status of a host that has not started a daemon.
    fn stopped() -> Self {
        Self {
            listen: String::new(),
            running: false,
            services: Vec::new(),
        }
    }

    /// The status as the UTF-8 JSON string the JNI method returns.
    pub(crate) fn to_json(&self) -> String {
        serde_json::to_string(self)
            // A record of a string, a bool, and strings cannot fail.
            .unwrap_or_else(|_| String::from("{}"))
    }
}

/// One started daemon: its stop trigger, artwork handle, and thread.
struct Daemon {
    shutdown: DaemonShutdown,
    artwork: Option<DaemonArtworkHandle>,
    thread: JoinHandle<()>,
}

/// The host state: what a status report says, and the daemon when it runs.
struct State {
    status: DaemonStatus,
    daemon: Option<Daemon>,
}

/// The one host of this process: the Android service starts the daemon once.
pub(crate) fn shared() -> &'static DaemonHost {
    static HOST: OnceLock<DaemonHost> = OnceLock::new();
    HOST.get_or_init(DaemonHost::new)
}

/// Runs `mbvd` inside this process for as long as the app needs it.
pub(crate) struct DaemonHost {
    state: Mutex<State>,
}

impl DaemonHost {
    fn new() -> Self {
        Self {
            state: Mutex::new(State {
                status: DaemonStatus::stopped(),
                daemon: None,
            }),
        }
    }

    /// The status the app reads, without starting or stopping anything.
    pub(crate) fn status(&self) -> DaemonStatus {
        self.lock().status.clone()
    }

    /// Fetches raw stage artwork bytes for `slot_id` (or the active slot when
    /// `None`) using the running embedded daemon's live queue and Service
    /// credentials.
    pub(crate) fn fetch_artwork(&self, slot_id: Option<u64>) -> Option<Vec<u8>> {
        let artwork = self
            .lock()
            .daemon
            .as_ref()
            .and_then(|daemon| daemon.artwork.clone())?;
        artwork.fetch_slot_artwork(slot_id.map(QueueSlotId::from_raw))
    }

    /// Starts the daemon; a second call reports the running daemon unchanged.
    ///
    /// Starting twice would trade a live owner for a PID-lock refusal, so the
    /// second call neither re-applies the environment nor spawns a thread.
    pub(crate) fn start(&self, spec: &StartSpec) -> Result<DaemonStatus, BridgeError> {
        self.start_with(spec, apply_env, spawn_embedded)
    }

    /// Stops the daemon and waits for its thread; a second call is a no-op.
    ///
    /// The state lock stays held while the thread joins, so a concurrent
    /// `start` cannot launch a second daemon before the old one has stopped.
    pub(crate) fn stop(&self) -> DaemonStatus {
        let mut state = self.lock();
        let Some(daemon) = state.daemon.as_ref() else {
            return state.status.clone();
        };
        daemon.shutdown.shutdown();
        let daemon = state
            .daemon
            .take()
            .expect("daemon present while holding lock");
        if daemon.thread.join().is_err() {
            tracing::error!(
                name: "android.daemon.thread.panicked",
                target: "android",
                "mbvd thread panicked before it stopped"
            );
        }
        state.status.running = false;
        state.status.clone()
    }

    /// The start path with its two effects injected, so a host test owns the
    /// lifecycle without an environment write or a real daemon.
    fn start_with(
        &self,
        spec: &StartSpec,
        apply_env: impl FnOnce(&StartSpec),
        launch: impl FnOnce(&StartSpec) -> Result<Launched, BridgeError>,
    ) -> Result<DaemonStatus, BridgeError> {
        let mut state = self.lock();
        if state.daemon.is_some() {
            return Ok(state.status.clone());
        }
        apply_env(spec);
        let launched = launch(spec)?;
        state.status = launched.status.clone();
        state.daemon = Some(Daemon {
            shutdown: launched.shutdown,
            artwork: launched.artwork,
            thread: launched.thread,
        });
        Ok(launched.status)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().expect("daemon host lock")
    }
}

/// What starting the daemon produced.
struct Launched {
    status: DaemonStatus,
    shutdown: DaemonShutdown,
    artwork: Option<DaemonArtworkHandle>,
    thread: JoinHandle<()>,
}

/// Writes the daemon environment once, before any daemon thread exists.
///
/// The daemon reads these through `std::env`, so they have to be in place
/// before its thread starts and they never change afterwards (design D4, D5).
/// On Android, `MbvApplication.onCreate` already populates these variables
/// before any Activity or worker thread starts, so checking whether each
/// variable already matches avoids unnecessary concurrent `setenv` calls.
fn apply_env(spec: &StartSpec) {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        for (name, value) in spec.env_pairs() {
            if std::env::var_os(name).as_deref() == Some(std::ffi::OsStr::new(value)) {
                continue;
            }
            // SAFETY: `set_var` is unsafe because another thread reading the
            // environment concurrently is a data race. `ONCE` runs this write
            // sequence at most once; on Android, `MbvApplication.onCreate`
            // already sets every entry synchronously before any thread exists,
            // so this branch is only reached when running outside `MbvApplication`.
            unsafe { std::env::set_var(name, value) }
        }
        #[cfg(target_os = "android")]
        if std::env::var_os("HOSTNAME").is_none()
            && let Some(hostname) = android_device_name()
        {
            // SAFETY: Same single-threaded `ONCE` guarantee as above; skipped
            // when `MbvApplication.onCreate` already set `HOSTNAME`.
            unsafe { std::env::set_var("HOSTNAME", hostname) }
        }
    });
}

/// Reads the TV's user-facing name from Android system properties so
/// `mbv_emby::device_name()` advertises the device instead of falling back to
/// `"mbv"` when `/etc/hostname` is absent.
#[cfg(target_os = "android")]
fn android_device_name() -> Option<String> {
    read_android_property(c"persist.sys.device_name")
        .or_else(|| read_android_property(c"ro.product.model"))
}

/// Reads one Android system property, returning `None` when unset or blank.
#[cfg(target_os = "android")]
fn read_android_property(name: &std::ffi::CStr) -> Option<String> {
    let mut buf = [0u8; PROP_VALUE_MAX];
    // SAFETY: `name` is a NUL-terminated C string and `buf` is a writable
    // buffer of `PROP_VALUE_MAX` bytes as required by `<sys/system_properties.h>`.
    // `__system_property_get` writes at most `PROP_VALUE_MAX - 1` bytes plus a
    // trailing NUL and does not retain either pointer.
    let len = unsafe {
        __system_property_get(name.as_ptr(), buf.as_mut_ptr().cast::<std::ffi::c_char>())
    };
    if len <= 0 {
        return None;
    }
    let len = usize::try_from(len).ok()?.min(PROP_VALUE_MAX - 1);
    let value = std::str::from_utf8(&buf[..len]).ok()?.trim();
    (!value.is_empty()).then(|| value.to_string())
}

/// The effective TCP `ctrl` listen address: the configured value when set,
/// else [`DEFAULT_TCP_LISTEN`].
pub(crate) fn effective_tcp_listen(config: &mbv_config::Config) -> String {
    let configured = config.daemon_server_tcp_listen.trim();
    if configured.is_empty() {
        DEFAULT_TCP_LISTEN.to_string()
    } else {
        configured.to_string()
    }
}

/// Loads the app's config, then runs `mbvd` on its own thread.
///
/// The call waits until the daemon reports it started (or failed to start), so
/// it never reports `running: true` for a PID-lock, socket, or thread failure.
fn spawn_embedded(spec: &StartSpec) -> Result<Launched, BridgeError> {
    let mut config = mbv_config::load_config()?;
    let listen = effective_tcp_listen(&config);
    config.daemon_server_tcp_listen.clone_from(&listen);
    let status = DaemonStatus {
        listen,
        running: true,
        services: active_services(&config),
    };
    let shutdown = DaemonShutdown::new();
    let mut startup = DaemonStartupContext::new(config, DaemonRole::Packaged);
    startup.external_mpv_ipc = Some(PathBuf::from(&spec.mpv_socket));
    startup.shutdown = Some(shutdown.clone());
    let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();
    let (artwork_tx, artwork_rx) = mpsc::channel::<DaemonArtworkHandle>();
    let thread = std::thread::Builder::new()
        .name("mbvd".to_string())
        .spawn(move || {
            let started_tx = ready_tx.clone();
            let mut hooks = DaemonRuntimeHooks::headless(
                "the Android app has no desktop session to open a window in",
            );
            hooks.on_player_ready = Box::new(move |handle| {
                let _ = artwork_tx.send(handle.artwork);
            });
            hooks.on_started = Box::new(move |result| {
                let _ = started_tx.send(result);
            });
            let outcome = mbv_daemon::run_embedded(startup, AUDIO_ONLY, hooks);
            match outcome {
                Ok(()) => {
                    let _ = ready_tx.send(Err(
                        "embedded mbvd stopped before it reported ready".to_string()
                    ));
                }
                Err(error) => {
                    tracing::error!(
                        name: "android.daemon.start.failed",
                        target: "android",
                        error = %error,
                        "embedded mbvd could not start"
                    );
                    let _ = ready_tx.send(Err(format!("embedded mbvd could not start: {error}")));
                }
            }
        })
        .map_err(BridgeError::Thread)?;
    match ready_rx.recv() {
        Ok(Ok(())) => Ok(Launched {
            status,
            shutdown,
            artwork: artwork_rx.try_recv().ok(),
            thread,
        }),
        Ok(Err(message)) => {
            shutdown.shutdown();
            let _ = thread.join();
            Err(BridgeError::Daemon(message))
        }
        Err(_) => {
            shutdown.shutdown();
            let _ = thread.join();
            Err(BridgeError::Daemon(
                "embedded mbvd exited during startup".to_string(),
            ))
        }
    }
}

/// The Services the app has a setup for, in a stable order.
fn active_services(config: &mbv_config::Config) -> Vec<String> {
    let mut services = Vec::new();
    if config.emby_setup.is_some() {
        services.push("emby".to_string());
    }
    if config.audiobookshelf_setup.is_some() {
        services.push("audiobookshelf".to_string());
    }
    if config.subsonic_setup.is_some() {
        services.push("subsonic".to_string());
    }
    if !config.feeds.is_empty() {
        services.push("feeds".to_string());
    }
    services
}

#[cfg(test)]
mod tests;
