use std::sync::mpsc;
use std::sync::{Arc, Mutex};

/// An embedded caller's in-process way to stop the daemon gracefully, without
/// POSIX `SIGTERM` to the process (`add-android-tv-app` design D5).
///
/// The daemon watches the trigger for the whole run. A host that runs `mbvd`
/// inside its own process holds a clone and calls [`Self::shutdown`]; a
/// standalone `mbvd` holds none and stops through its shutdown signals.
#[derive(Clone, Debug)]
pub struct DaemonShutdown {
    trigger: mpsc::SyncSender<()>,
    /// The daemon end of the trigger's channel. Behind the lock because
    /// `Receiver` is neither `Clone` nor `Sync`, and the startup context is
    /// both; only the daemon's watcher thread receives on it.
    request: Arc<Mutex<mpsc::Receiver<()>>>,
}

impl DaemonShutdown {
    #[must_use]
    pub fn new() -> Self {
        let (trigger, request) = mpsc::sync_channel(1);
        Self {
            trigger,
            request: Arc::new(Mutex::new(request)),
        }
    }

    /// Asks the running daemon to shut down gracefully. Returns immediately, and
    /// sends one request however often it is called: a request made while the
    /// previous one is pending is dropped, so a second stop is harmless.
    pub fn shutdown(&self) {
        let _ = self.trigger.try_send(());
    }

    /// Blocks until a shutdown is requested, i.e. until the trigger fires.
    pub(crate) fn wait(&self) {
        let request = self.request.lock().expect("shutdown receiver lock");
        let _ = request.recv();
    }
}

impl Default for DaemonShutdown {
    fn default() -> Self {
        Self::new()
    }
}

/// Blocks `SIGTERM` on the calling thread, so the `sigwait` thread that
/// [`setup_shutdown_signal`] starts owns the signal alone.
///
/// Call it before the program starts its first thread: a thread inherits the
/// mask of the thread that starts it, and a thread that starts with `SIGTERM`
/// unblocked takes the default action, which ends the process at once.
/// Blocking a signal that is already blocked is harmless.
pub fn block_shutdown_signal() {
    // Block SIGTERM in all threads so sigwait() owns it exclusively.
    // SAFETY: `mask` is initialized before libc writes it; pthread_sigmask accepts a valid mask.
    unsafe {
        let mut mask = std::mem::zeroed::<libc::sigset_t>();
        libc::sigemptyset(&raw mut mask);
        libc::sigaddset(&raw mut mask, libc::SIGTERM);
        libc::pthread_sigmask(libc::SIG_BLOCK, &raw const mask, std::ptr::null_mut())
    };
}

pub(crate) fn setup_shutdown_signal() -> (mpsc::SyncSender<()>, mpsc::Receiver<()>) {
    block_shutdown_signal();

    // Shared shutdown channel — written by SIGTERM thread and tray Quit item.
    let (shutdown_signal_tx, shutdown_signal_rx) = mpsc::sync_channel::<()>(1);

    // Thread that blocks on SIGTERM and forwards it as a graceful shutdown.
    {
        let tx = shutdown_signal_tx.clone();
        std::thread::spawn(move || {
            let mut sig: libc::c_int = 0;
            // SAFETY: sigset_t is a plain C signal-set value initialized by sigemptyset below.
            let mut mask = unsafe { std::mem::zeroed::<libc::sigset_t>() };
            // SAFETY: `mask` and `sig` are valid writable pointers for these libc calls.
            unsafe {
                libc::sigemptyset(&raw mut mask);
                libc::sigaddset(&raw mut mask, libc::SIGTERM);
                libc::sigwait(&raw const mask, &raw mut sig)
            };
            tracing::info!(name: "daemon.shutdown_signal.received", target: "daemon", signal = sig, "received SIGTERM; initiating graceful shutdown");
            let _ = tx.try_send(());
        })
    };

    (shutdown_signal_tx, shutdown_signal_rx)
}
