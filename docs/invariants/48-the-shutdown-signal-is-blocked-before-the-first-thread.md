# Invariant 48 — The shutdown signal is blocked before the first thread

## The invariant

1. The Owner program blocks `SIGTERM` on its main thread before it starts any
   other thread.
2. Only the `sigwait` thread waits for `SIGTERM`. Every other thread keeps
   `SIGTERM` blocked for the life of the process.

A thread inherits the signal mask of the thread that starts it. Item 1
therefore decides the mask of every thread the program starts later. No thread
installs a `SIGTERM` handler. A thread that starts with `SIGTERM` unblocked
takes the signal, and the kernel then performs the default action, which ends
the process at once.

## Why it matters

The local daemon shuts down gracefully when its process receives `SIGTERM`
([local-daemon-single-instance](../../openspec/specs/local-daemon-single-instance/spec.md),
"The local daemon stops gracefully on Tray Quit or a termination signal"). It
persists its queue, tells its clients, and exits. `sigwait` receives the
signal only while no other thread can take it, so the mask is the whole
mechanism that keeps the default action away from the process.

Commit b564dcb25 (#1154) moved `OutputHost::start()` in
`run_local_daemon_main()` ahead of the daemon call. The PipeWire output worker
and the BlueZ watcher then started before `setup_shutdown_signal()` ran. These
threads inherited an empty mask. The kernel gave `SIGTERM` to one of them, the
default action ended the process, and the window that was open reported that
the local daemon connection was lost unexpectedly.

## How the code upholds it today

- `block_shutdown_signal()` (`crates/mbv-daemon/src/run_shutdown.rs`) is the
  one site that blocks `SIGTERM` on the calling thread. `mbv-daemon` exports
  it so a program entry point can call it before it reaches the daemon
  library.
- `setup_shutdown_signal()` calls it, and then starts the `sigwait` thread.
  `run_with_options()` calls `setup_shutdown_signal()` for both Owner roles,
  so `mbvd` and an embedded caller keep their behaviour. A second block of an
  already blocked signal is harmless.
- `run_local_daemon_main()` (`crates/mbv-owner/src/local_daemon.rs`) calls
  `block_shutdown_signal()` beside the `SIGHUP` ignore, before `applog::init()`
  and before `OutputHost::start()`.
- The `mbv-owner` `main()` starts no thread, so the block reaches every thread
  the program starts.

## Where it still fails

A child process keeps the blocked mask. POSIX preserves the signal mask across
`execve`, and the Rust standard library does not reset it
(`sys/process/unix/unix.rs`: "Inherit the signal mask from the parent rather
than resetting it"). A child of the Owner therefore starts with `SIGTERM`
blocked and ignores that signal. `snapclient`
(`crates/mbv-snapcast/src/snapclient/process.rs`) stops on `SIGTERM` first,
so such a child reaches the `SIGKILL` escalation instead of stopping
gracefully. The daemon's own main thread already blocked `SIGTERM` before it
started these children, so this page changes no child mask.

The GUI window the Owner starts is the second case. It installs no `SIGTERM`
handler, so a signal to it has no effect today, and no path depends on one.
