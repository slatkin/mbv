//! The `mbv` program: the GUI Client's window process on Dioxus Native
//! and Blitz (D3, D4 of `replace-tauri-with-blitz`). The core thread attaches
//! to the Owner before the window exists, and then runs behind it; the window
//! channel (D4) carries its batches and the quit edge to the root, and
//! `CoreLink` carries the window's commands back. The window shares this
//! process, so this is the only GUI program.

use std::io::IsTerminal;
use std::os::fd::IntoRawFd;
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::thread::JoinHandle;

use futures_channel::mpsc::{UnboundedSender, unbounded};
use mbv_client_core::ACTIVATION_TOKEN_ENV;
use mbv_ctrl::OwnerAction;
use mbv_desktop::launch::notify;
use mbv_gui::attach::AttachFailure;
use mbv_gui::core_thread::{
    CoreInput, CoreInputSender, FocusWindowSink, PinnedWindowRequest, PinnedWindowSink, QuitSink,
    SectionSink, StopVideoRouteSink, WindowVideoSink,
};
use mbv_gui::window::app::App;
use mbv_gui::window::channel::WindowEvent;
use mbv_gui::window::clock::{Clock, TimerClock};
use mbv_gui::window::launch::{create_event_loop, launch};
use mbv_gui::window::pin::host::PinAvailability;
use mbv_gui::window::pin::pinwin_host::PinwinHost;
use mbv_gui::window::pin::start::PinStart;
use mbv_gui::{startup_mark, startup_marks};
use mbv_remote_player::{FocusGuiWindowOutcome, focus_local_gui_window};
use mimalloc::MiMalloc;

#[global_allocator]
static GLOBAL: MiMalloc = MiMalloc;

/// The core thread's edges into this window (D4): every one of them is a
/// `WindowEvent` on the one channel the root's drain task reads. Once the
/// window has closed, an event has no reader, so a failed send is expected.
struct CoreSinks {
    /// The batch a tick changed state in.
    batches: SectionSink,
    /// The quit edge: the root answers with the shell's close, which ends the
    /// event loop and lets `main`'s join run (D4).
    quit: QuitSink,
    /// The Owner's pinned-window toggle (`gui-pin-window` design D12): the
    /// window calls the host while pinned.
    pin_toggle: PinnedWindowSink,
    /// The video route (`add-gui-inline-video` design D7): the Owner's request
    /// that this window host a run's mpv core, which the root starts and
    /// answers through the link.
    window_video: WindowVideoSink,
    /// The Owner's request that this window come forward
    /// (`add-gui-inline-video` design D19): the window brings itself forward
    /// with the launch's activation token.
    focus_window: FocusWindowSink,
    /// The lost Owner link (`add-gui-inline-video` design D7): the route stops
    /// and the stage returns to the still.
    stop_video_route: StopVideoRouteSink,
}

impl CoreSinks {
    /// The sinks over `events`, the window channel's sender.
    fn new(events: &UnboundedSender<WindowEvent>) -> Self {
        Self {
            batches: Box::new({
                let events = events.clone();
                move |batch| {
                    let _ = events.unbounded_send(WindowEvent::Batch(Box::new(batch)));
                }
            }),
            quit: Box::new({
                let events = events.clone();
                move || {
                    let _ = events.unbounded_send(WindowEvent::Quit);
                }
            }),
            pin_toggle: Box::new({
                let events = events.clone();
                move |request| {
                    let event = match request {
                        PinnedWindowRequest::Toggle => WindowEvent::TogglePinnedWindow,
                        PinnedWindowRequest::Set(pinned) => WindowEvent::SetPinnedWindow { pinned },
                    };
                    let _ = events.unbounded_send(event);
                }
            }),
            window_video: Box::new({
                let events = events.clone();
                move |request| {
                    let _ = events.unbounded_send(WindowEvent::WindowVideoCoreRequest(request));
                }
            }),
            focus_window: Box::new({
                let events = events.clone();
                move |request| {
                    let _ = events.unbounded_send(WindowEvent::FocusWindow {
                        activation_token: request.activation_token,
                    });
                }
            }),
            stop_video_route: Box::new({
                let events = events.clone();
                move || {
                    let _ = events.unbounded_send(WindowEvent::StopVideoRoute);
                }
            }),
        }
    }
}

fn main() {
    // The launch's start instant, before anything else runs: every startup mark
    // measures from here (`mbv_gui::startup_marks`).
    startup_marks::begin();
    // An Owner-action flag runs before anything else (`gui-pin-window` design
    // D12): no applog, no config load, no window. It asks the running Owner to
    // run the action through the same path the Tray uses — `--toggle` shows or
    // hides the pinned window, `--swap-panel` pins or unpins it, `--open`
    // starts a fresh window — and returns; a failure exits 1 through
    // `report_owner_action_failure`. The first recognized flag selects the
    // action; other arguments are ignored.
    if let Some(action) = std::env::args()
        .skip(1)
        .find_map(|arg| OwnerAction::from_cli_flag(&arg))
    {
        if let Err(error) = mbv_remote_player::run_local_owner_action(action) {
            report_owner_action_failure(&format!("mbv: {error}"));
        }
        return;
    }
    // One GUI window (`add-gui-inline-video` design D16, D17): a launch asks
    // the running Owner to bring the attached window forward before anything
    // else exists, and returns 0 — the launch's whole work — when it did. An
    // Owner that cannot answer puts the launch's activation token back for
    // winit, and this launch opens a window as before.
    if focus_attached_gui_window() {
        return;
    }
    reject_bitmap_emoji_font();
    // Claim the one-shot swap token an Owner Open launch sets, before any
    // thread or child process spawns: the token is read once and no child
    // inherits it, and the first Owner Hello presents it.
    mbv_client_core::open_token::claim_swap_token();
    // The core thread logs its failures through the app subscriber: install
    // it before the thread spawns, into the GUI's own log file so it does not
    // interleave with the TUI's (as the earlier build did). A window
    // has no terminal, so no stderr sink runs.
    mbv_core::applog::init(
        false,
        Some(mbv_config::state_dir().join("mbv-gui.log")),
        &mbv_core::applog::LogSpec::default(),
    );
    startup_mark!("gui.startup.begin", "the app log is installed");
    startup_marks::watch_for_stall();
    // The window channel (D4): the core thread's sinks push into it, and the
    // root's drain task reads it. Once the window has closed, an event has no
    // reader, so a failed send is expected.
    let (events, event_receiver) = unbounded::<WindowEvent>();
    let sinks = CoreSinks::new(&events);
    // The startup state (`gui-pin-window` design D4 step 3), loaded once before
    // the event loop: the saved pinned bit, the saved widths, and the `[panel]`
    // settings a pinned window docks with. The core thread reads the same launch
    // state file itself; that second read is intended.
    let launch_state = mbv_config::load_gui_launch_state().unwrap_or_else(mbv_config::first_launch);
    let widths = mbv_config::load_gui_panel_widths();
    // The configuration load before any window: the panel host needs
    // `config.panel`, and a corrupt configuration ends the launch with its
    // text here, so the core thread never starts on one. The Owner check
    // that used to sit beside it is gone (`gui-attach-before-window` design
    // D2): the core thread attaches, and this launch waits for its outcome
    // below.
    let config = match mbv_config::load_config() {
        Ok(config) => config,
        Err(error) => refuse_launch(&format!("mbv: configuration failed to load: {error}")),
    };
    let panel = config.panel;
    // `--pin` starts the window pinned (the Owner's Tray Pin with no GUI attached
    // launches it so, `gui-pin-window` design D13). A saved pinned bit does the same.
    let pin_at_start = launch_state.pinned || std::env::args().skip(1).any(|arg| arg == "--pin");
    let start = PinStart::new(panel, widths, pin_at_start);
    // The panel host (D4 steps 4 and 5): the proxy starts before the event loop,
    // and its client end becomes the window's Wayland connection.
    let pin = start_panel_host();
    // The window's event loop (D4 step 6): created before the core thread
    // spawns, so winit removes `WAYLAND_SOCKET` and the proxy thread answers
    // the roundtrip first.
    let event_loop = create_event_loop();
    startup_mark!(
        "gui.startup.event_loop",
        "the process start, launch state, and event loop are ready"
    );
    let core = mbv_gui::core_thread::spawn(
        sinks.batches,
        sinks.quit,
        sinks.pin_toggle,
        sinks.window_video,
        sinks.focus_window,
        sinks.stop_video_route,
    );
    // The attach outcome (`gui-attach-before-window` design D1, D2): the core
    // thread attaches before any window exists, and this launch blocks for it
    // here, before the clock and the window.
    let input = wait_for_attach(&core.attach);
    // The window's clocks (D10): the timer thread and the frame gate. The
    // root's drain task routes a passed timer to the surface that asked for
    // it, and the playhead gates its frames.
    let clock: Arc<dyn Clock> = Arc::new(TimerClock::new(events.clone()));
    launch(
        App,
        event_loop,
        input.clone(),
        events,
        event_receiver,
        clock,
        pin,
        start,
    );
    // The window has closed. Close the core thread, then hold the process
    // until its exit teardown completes (D4): the run's shared teardown
    // persists its state, and the join would otherwise let the process exit
    // under a teardown still in flight. The core may have ended already, so a
    // failed send is expected.
    let _ = input.send(CoreInput::Close);
    join_core(core.join);
}

/// Block on the attach the core thread ran (`gui-attach-before-window` design
/// D1, D2): the wait sits after every `set_var` and after the event loop
/// exists, so the attach reads no environment variable concurrently. A
/// failure reports the campaign's own text and exits 1, so no window waits on
/// an Owner that never comes; a closed channel means the thread panicked,
/// which its panic hook already reported. Neither path joins the thread
/// (design D1): `join_core` exits 1 on a panicked thread before any report
/// runs. The returned sender is the window's input path into the core thread.
fn wait_for_attach(outcome: &Receiver<Result<CoreInputSender, AttachFailure>>) -> CoreInputSender {
    match outcome.recv() {
        Ok(Ok(input)) => {
            startup_mark!(
                "gui.startup.attached",
                "the core thread holds the App; the window opens"
            );
            input
        }
        Ok(Err(failure)) => refuse_launch(&failure.to_string()),
        Err(_) => refuse_launch("the core thread ended before the attach"),
    }
}

/// The launch check before the window (`add-gui-inline-video` design D17): ask
/// this machine's running Owner to bring its attached GUI window forward and
/// report whether it did, so a second launch opens no second window. The
/// launch's `XDG_ACTIVATION_TOKEN` leaves the environment first, so no child
/// inherits it; an Owner that brings no window forward — none attached, no
/// reachable Owner, an Owner without `single-gui-window`, or a silent one —
/// gets it back for winit, which applies it to the window this launch opens.
fn focus_attached_gui_window() -> bool {
    let token = std::env::var(ACTIVATION_TOKEN_ENV)
        .ok()
        .filter(|token| !token.is_empty());
    if token.is_some() {
        // Safety: main runs this before any thread spawns (the pinwin proxy
        // thread starts later), so no thread can read or write the environment
        // concurrently, and the token leaves the environment before the Owner
        // connection or any child process can see it.
        unsafe { std::env::remove_var(ACTIVATION_TOKEN_ENV) };
    }
    // The flag alone decides the pin a launch asks for: the saved pinned bit
    // belongs to the window this launch may open (`gui-pin-window` design D13).
    let pin = std::env::args().skip(1).any(|arg| arg == "--pin");
    if focus_local_gui_window(token.clone(), pin) == FocusGuiWindowOutcome::Focused {
        return true;
    }
    if let Some(token) = token {
        // Safety: as above — no thread has spawned yet, and the token this
        // launch was started with is what winit reads for the window it opens.
        unsafe { std::env::set_var(ACTIVATION_TOKEN_ENV, token) };
    }
    false
}

/// Report a launch that cannot open a window, log it, and exit 1.
fn refuse_launch(message: &str) -> ! {
    tracing::error!(
        name: "gui_startup.launch_refused",
        target: "gui_startup",
        message,
        "the launch check failed; no window opens"
    );
    report_owner_action_failure(message)
}

/// Report a failed Owner action and exit 1: stderr when stdin is a terminal,
/// otherwise a desktop notification, because a compositor key has no terminal.
fn report_owner_action_failure(message: &str) -> ! {
    if std::io::stdin().is_terminal() {
        // Direct write: `print_stderr` is denied for this crate, and a failed
        // stderr write has no recovery before the exit below.
        let _ = std::io::Write::write_fmt(&mut std::io::stderr(), format_args!("{message}\n"));
    } else {
        notify(message);
    }
    std::process::exit(1);
}

/// Start the panel host and hand the window its Wayland connection (D4 steps 4
/// and 5). Without `WAYLAND_DISPLAY` the Pin control stays hidden. A host that
/// fails to start logs one warning and hides it the same way.
fn start_panel_host() -> PinAvailability {
    let display = match std::env::var("WAYLAND_DISPLAY") {
        Ok(display) if !display.is_empty() => display,
        _ => return PinAvailability::Unavailable,
    };
    let (host, client) = match pinwin::embed::Host::start(&display) {
        Ok(started) => started,
        Err(error) => {
            tracing::warn!(
                target: "gui_pin",
                error = %error,
                "the panel host did not start; the Pin control is hidden"
            );
            return PinAvailability::Unavailable;
        }
    };
    let fd = client.into_raw_fd();
    // Safety: when this runs, the only live threads are the main thread and the
    // pinwin proxy thread `Host::start` just spawned. The proxy reads no
    // environment variable, and `applog::init` spawns no thread. No thread can
    // read or write the environment concurrently. winit's Wayland connection
    // reads `WAYLAND_SOCKET` and removes it, and it takes ownership of the fd
    // from here, so `into_raw_fd` gives up this process's close. The core
    // thread spawns after that removal, so the Owner never sees the variable.
    unsafe { std::env::set_var("WAYLAND_SOCKET", fd.to_string()) };
    PinAvailability::Available(Box::new(PinwinHost::new(host)))
}

/// Hold the process until the core thread's exit teardown completed (D4). A
/// panic in the core thread has already reported through the panic hook.
fn join_core(handle: JoinHandle<()>) {
    if handle.join().is_err() {
        std::process::exit(1);
    }
}

/// The fontconfig configuration mbv adds to the platform one: reject Noto
/// Color Emoji, the one bitmap color-emoji font Linux systems carry. Its
/// glyphs reach the GPU renderer as raw pixmaps, which `vello_gpu` cannot
/// encode — painting one panics the window (2026-11-29 crash). Rejected,
/// the font never enters fontique's fallback, so an emoji codepoint paints
/// as a missing glyph instead of crashing. Provider text is stripped of
/// emoji at the wire boundary, so this is the backstop for typed input and
/// any string the boundary missed.
const FONTS_CONF: &str = r#"<?xml version="1.0"?>
<!DOCTYPE fontconfig SYSTEM "fonts.dtd">
<fontconfig>
  <include ignore_missing="yes">/etc/fonts/fonts.conf</include>
  <rejectfont>
    <pattern><patelt name="family"><string>Noto Color Emoji</string></patelt></pattern>
  </rejectfont>
</fontconfig>
"#;

/// Point fontconfig at [`FONTS_CONF`] before any thread or library touch can
/// initialize it. Runs first in `main` so the single-threaded environment is
/// still guaranteed; a user-set `FONTCONFIG_FILE` wins over mbv's rule.
fn reject_bitmap_emoji_font() {
    if std::env::var_os("FONTCONFIG_FILE").is_some() {
        return;
    }
    let path = mbv_config::state_dir().join("gui-fonts.conf");
    if std::fs::write(&path, FONTS_CONF).is_err() {
        return;
    }
    // Safety: main's first statement — no thread has spawned, so the
    // environment is still single-threaded, and fontconfig reads the variable
    // lazily on its first use, which is necessarily later.
    unsafe { std::env::set_var("FONTCONFIG_FILE", &path) };
}
