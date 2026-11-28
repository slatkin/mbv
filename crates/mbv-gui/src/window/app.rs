//! The window's root (D6 of `replace-tauri-with-blitz`): the port of
//! `App` and `main.ts`. The stylesheet mounts with the cell-unit rule
//! of `window/cells.rs` first, so the first paint resolves every `calc()`
//! over the two properties (main.ts's `applyCellUnit` before mount), the
//! theme style (`window/theme.rs`) follows, and the tree composes the attach
//! screen, the overlays, the Settings screen, and the player and Library
//! trees exactly as `App` does. The `sync` on mount asks the core for
//! its first full batch, as the `onMount` `sync` did.

use std::sync::{Arc, LazyLock};

use blitz_shell::{BlitzShellEvent, BlitzShellProxy};
use dioxus_native::prelude::*;
use dioxus_native::use_window;
use dioxus_native::winit::window::WindowId;
use futures_channel::mpsc::TryRecvError;
use futures_util::StreamExt;
use mbv_config::{load_gui_panel_widths, save_gui_panel_widths};

use crate::bridge::frame::library::GuiLibraryTabFrame;
use crate::bridge::keys::DomKey;
use crate::bridge::sections::GuiSectionBatch;
use crate::window::arrangement::{GuiArrangement, library_arrangement, settings_arrangement};
use crate::window::cells::cell_unit_rule;
use crate::window::channel::{CoreLink, EventSlot, WindowEvent};
use crate::window::clock::{Clock, FiredTimers};
use crate::window::components::art_image::ArtEvents;
use crate::window::components::attach_screen::AttachScreen;
use crate::window::components::gesture::{DragGesture, DragPoint};
use crate::window::components::library_top_bar::{HOME_POSITION, LibraryTopBar};
use crate::window::components::panel::DividerDrag;
use crate::window::components::settings_screen::SettingsScreen;
use crate::window::components::toast_stack::ToastStack;
use crate::window::input::KeyOutcome;
use crate::window::layout::{
    LayoutEpoch, ViewportSize, note_presented_frame, track_container_size, use_container_size,
    use_layout_reporter,
};
use crate::window::library::keys::{core_target, route_library_key};
use crate::window::library::state::LibraryState;
use crate::window::list_states::ListStates;
use crate::window::menu_anchor::MenuAnchor;
use crate::window::playhead::{Playhead, SystemTimes, Times};
use crate::window::pointer_target::{PointerTarget, PointerTargetStore};
use crate::window::resize::PanelWidthsStore;
use crate::window::screen_gate::route_screen_key;
use crate::window::sections::Sections;
use crate::window::settings::state::SettingsState;
use crate::window::theme::{ThemeStyle, canvas_var};
use crate::window::{input, resize};
use render::{library_column, overlay_layer, queue_column, queue_divider};

/// The generated stylesheet (D11): `make gui-css` builds it from
/// `assets/app.css` over the Rust sources, and the output is committed.
const APP_GENERATED_CSS: &str = include_str!("../../assets/app.generated.css");

/// The root's one style element: the cell-unit rule first, then the
/// stylesheet (D6).
static ROOT_STYLE: LazyLock<String> =
    LazyLock::new(|| format!("{}\n{}", cell_unit_rule(), APP_GENERATED_CSS));

/// The root's `style` element (D6). The CSS reaches the document as the
/// element's own text child, never through `dangerous_inner_html`: the
/// `DocumentConfig` the launch copy builds leaves Blitz's HTML parser
/// provider at its default, and that default is a no-op (`blitz-dom`
/// 0.3.0-beta.4 `html.rs`, `DummyHtmlParserProvider`), so an inner-HTML
/// parse writes no text — `process_style_element` then reads an empty
/// string and the window carries no stylesheet at all. A text child needs
/// no parser, and the element's own flush reads it.
fn root_style_element() -> Element {
    let stylesheet = ROOT_STYLE.as_str();
    rsx! {
        style { "{stylesheet}" }
    }
}

/// Apply one batch the drain task received (D6): the sections write in one
/// pass and the playhead stamps the batch's anchor. No layout epoch bumps here
/// (D9): the batch's rows and panel states reach the document only after this
/// poll's render, so a bump now would measure the layout from before them. The
/// frame that resolves the change carries it and bumps then, whatever section
/// the batch touched.
fn apply_batch(sections: &mut Sections, playhead: &mut Playhead, batch: &GuiSectionBatch) {
    sections.apply_batch(batch);
    if let Some(anchor) = &batch.playhead {
        playhead.stamp_if_new(anchor);
    }
}

/// The drain task's state (D4): the contexts the event dispatch reads and
/// writes. The root builds one and hands it to [`use_window_drain`].
#[derive(Clone)]
struct Drain {
    proxy: BlitzShellProxy,
    window_id: WindowId,
    epoch: LayoutEpoch,
    art_events: ArtEvents,
    fired: FiredTimers,
    sections: Sections,
    playhead: Playhead,
    library: LibraryState,
}

impl Drain {
    /// Dispatch one drained event (D4).
    fn dispatch(&mut self, event: WindowEvent) {
        match event {
            WindowEvent::Quit => {
                self.proxy.send_event(BlitzShellEvent::CloseWindow {
                    window_id: self.window_id,
                });
            }
            // A viewport change needs no drain work. The layout size does not
            // arrive here: the launch copy writes it into the tree before the
            // frame that resolves at the new size (D9), so this event would be
            // a turn late for it.
            WindowEvent::Viewport => {}
            // An art answer reaches its `ArtImage` through the store (D7).
            WindowEvent::Art(event) => self.art_events.push(event),
            // A passed timer reaches the surface that armed it (D10); the
            // playhead's minute clock re-arms through the same route, and the
            // Search query's debounce sends its settled query over its own.
            WindowEvent::Timer(timer) => {
                self.playhead.on_timer(timer);
                self.library.on_search_timer(timer);
                self.fired.push(timer);
            }
            // A presented frame carries the frame's change fact (D12): a frame whose resolve
            // applied a tree change, a viewport change, or a font bumps the
            // epoch once, so every measurement effect re-reads its box against
            // the layout this frame painted — before any effect or render body
            // of the bump's own turn reads it. A frame that resolved nothing
            // new bumps nothing.
            WindowEvent::Frame { changed } => {
                note_presented_frame(self.epoch, changed);
            }
            // A section batch writes the stores (D6).
            WindowEvent::Batch(batch) => {
                apply_batch(&mut self.sections, &mut self.playhead, &batch);
            }
        }
    }
}

/// The window channel's drain (D4): the root's one long-lived future. The
/// receiver is taken once; the drain lives for the window's life.
///
/// One drain cycle dispatches the awaited event and every event already
/// queued behind it in one task poll, so Dioxus renders the cycle's writes
/// once. A landing batch that queues while the previous batch's render is
/// still running applies in the same poll as that batch's successors, so
/// closely-spaced landings (the progressive per-album track landings, the
/// clustered restore fetches) produce one projection update, not one per
/// landing. The painted end state is unchanged — a batch carries the full
/// present value of every section it names — only the number of
/// intermediate re-renders shrinks.
fn use_window_drain(drain: Drain, slot: EventSlot) {
    use_future(move || {
        let mut drain = drain.clone();
        let slot = slot.clone();
        async move {
            let Some(mut events) = slot.take() else {
                return;
            };
            loop {
                let Some(event) = events.next().await else {
                    return;
                };
                drain.dispatch(event);
                if drain_queued(&mut events, &mut |event| drain.dispatch(event)) {
                    return;
                }
            }
        }
    });
}

/// Dispatch the events already queued behind the one the caller dispatched,
/// in the caller's poll. Returns whether the channel ended, which ends the
/// drain: a closed-and-empty receiver yields no further event.
fn drain_queued(
    events: &mut UnboundedReceiver<WindowEvent>,
    dispatch: &mut impl FnMut(WindowEvent),
) -> bool {
    loop {
        match events.try_recv() {
            Ok(event) => dispatch(event),
            // Open and empty: back to the awaited receive.
            Err(TryRecvError::Empty) => return false,
            // Closed and drained: the stream is over.
            Err(TryRecvError::Closed) => return true,
        }
    }
}

/// The window content's key router (D8, tasks 6.2 and 8.1): the Settings
/// steps and the Library steps answer a keydown before the forwarder sends
/// the key to the core, in that order — the window's screen gates run first
/// ([`route_screen_key`]: the Settings and Playlists screens paint in place of
/// the panels while their frame section is present, so their steps run first).
/// The router owns its section stores and interaction stores, so the
/// handler's `move` closure can hand the trait object up; the routing steps
/// read the sections through `peek`, so a keydown copies none of their
/// values. The arrangement is the frame's own value — the one the Library
/// panel paints (design D4) — so the keys close the Narrow Hero overlay on
/// the fact the panel shows. The pointer target (design D1 of
/// `gui-pointer-target-interaction`) is read at key time through `peek`: no
/// component subscribes to it, so a hover change re-renders nothing.
fn window_key_router(
    library: LibraryState,
    settings: SettingsState,
    sections: Sections,
    lists: ListStates,
    link: CoreLink,
    menu_anchor: MenuAnchor,
    arrangement: GuiArrangement,
    pointer_target: Signal<PointerTarget>,
) -> impl Fn(&DomKey) -> KeyOutcome + 'static {
    move |key| {
        let pointer = pointer_target.peek();
        if let Some(outcome) = route_screen_key(
            key,
            &sections,
            &library,
            Some(&settings),
            &lists,
            core_target(&pointer),
        ) {
            return outcome;
        }
        route_library_key(
            key,
            Some(&sections),
            &library,
            &lists,
            &link,
            menu_anchor,
            arrangement,
            &pointer,
        )
    }
}

/// The panel the Mini arrangement shows (design D8): the Queue until a press
/// on a destination tab shows the Library in its place. Every other
/// arrangement shows both columns, so only Mini reads this value.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum MiniView {
    /// The Queue column alone, the mounted value.
    #[default]
    Queue,
    /// The Library panel in the Queue column's place.
    Library,
}

/// The view the Mini arrangement paints (design D8): the mounted pick, except
/// while the Playlists screen shows. That screen takes the Library panel's
/// slot, and Mini paints that slot on the Library pick only, so the screen
/// would open invisibly in the Queue view otherwise — its control and the
/// `playlists_open` action reach it in every arrangement, and the mounted pick
/// changes only on a destination press. The pick stays untouched, so closing
/// the screen returns to it.
#[must_use]
pub(crate) fn painted_view(view: MiniView, playlists_open: bool) -> MiniView {
    if playlists_open {
        MiniView::Library
    } else {
        view
    }
}

/// Whether the Queue column shows (design D8): every arrangement but Mini
/// shows it beside the Library panel, and Mini shows the view's pick.
#[must_use]
pub(crate) fn queue_column_shows(
    panel_shows: bool,
    arrangement: GuiArrangement,
    view: MiniView,
) -> bool {
    !panel_shows || arrangement != GuiArrangement::Mini || view == MiniView::Queue
}

/// Whether the Library panel shows (design D8): its content must be present,
/// and Mini shows it only while the view picks it.
#[must_use]
pub(crate) fn library_column_shows(
    panel_shows: bool,
    arrangement: GuiArrangement,
    view: MiniView,
) -> bool {
    panel_shows && (arrangement != GuiArrangement::Mini || view == MiniView::Library)
}

/// The window's answer to a header destination press (design D8): in Mini the
/// Library panel takes the Queue column's place. While the Library shows, a
/// press on the already active destination's own control — its tab, or the
/// Home icon while the Home content is present — puts the Queue back, so the
/// active destination's control is the Queue/Library toggle there. Every other
/// arrangement paints both columns, so the press leaves the view alone.
pub(crate) fn destination_pressed(
    arrangement: GuiArrangement,
    view: &mut Signal<MiniView>,
    pressed: usize,
    current_tab: Option<usize>,
    home_active: bool,
) {
    if arrangement != GuiArrangement::Mini {
        return;
    }
    let already_active = if pressed == HOME_POSITION {
        home_active
    } else {
        current_tab == Some(pressed)
    };
    let showing_library = *view.peek() == MiniView::Library;
    view.set(if showing_library && already_active {
        MiniView::Queue
    } else {
        MiniView::Library
    });
}

/// The global header's facts (design D7): the presented destination tabs, the
/// active one, and whether the Home content is present. The header paints the
/// same sections the Library panel narrows for its lists, so the two cannot
/// name different destinations.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct HeaderFacts {
    /// The presented destination tabs in catalog order.
    pub tabs: Vec<GuiLibraryTabFrame>,
    /// The active tab's position, or `None` while no tab is active.
    pub current_tab: Option<usize>,
    /// Whether the Home content is present, which the Home icon marks.
    pub home_active: bool,
}

/// Read the header's facts from the sections the frame carries.
#[must_use]
pub(crate) fn header_facts(sections: &Sections) -> HeaderFacts {
    let section = sections.library.cloned();
    HeaderFacts {
        tabs: section
            .as_ref()
            .map(|section| section.tabs.clone())
            .unwrap_or_default(),
        current_tab: section.as_ref().and_then(|section| section.current_tab),
        home_active: section.as_ref().is_some_and(|section| section.home_active),
    }
}

/// The Queue column's class for its one root slot. Two columns pin its width;
/// a queue-only panel fills the window. A queue-only panel never paints the
/// collapsed rail (the `Panel` gates the collapse toggle on the Library
/// panel beside it), so no class end-aligns a rail.
///
/// `min-w-0` works around a Blitz 0.3.0-beta.4 defect. A flex item's automatic
/// minimum width makes taffy measure the column at min-content, and that
/// measure re-breaks each text node's one shared Parley layout at its
/// min-content width. A later resolve can take the final layout from the taffy
/// cache without a new line break, so the now-playing title painted one word
/// per line inside a one-line box. An explicit `min-w-0` skips that measure.
#[must_use]
fn queue_column_class(two_columns: bool) -> &'static str {
    if two_columns {
        "flex h-full min-h-0 min-w-0 flex-col flex-none"
    } else {
        "flex h-full min-h-0 min-w-0 flex-col flex-1"
    }
}

/// The window's root (D6).
/// The id the window's root element carries (`main`, D8).
///
/// The shell delivers a keydown to the document's focused node, and this
/// window's one `keydown` handler lives on the root: a key with nothing
/// focused falls back to the document's `<html>` element, which carries no
/// Dioxus id, so the event reaches no handler. Blitz clears the DOM focus on
/// a click that matches no text input, checkbox, radio, summary, label or
/// link (blitz-dom's `handle_click`: `if !matched { clear_focus() }`) — every
/// queue row is such a click — and it drops the focus with a removed node
/// (a closed search field). The launch copy finds the root by this id and
/// gives the keyboard back (`window::launch::restore_root_focus`).
pub(crate) const ROOT_ELEMENT_ID: &str = "mbv-root";

#[component]
pub fn App() -> Element {
    let window = use_window();
    let window_id = window.id();
    let slot = use_hook(consume_context::<EventSlot>);
    let epoch = use_hook(LayoutEpoch::new);
    provide_context(epoch);
    let art_events = use_hook(ArtEvents::new);
    provide_context(art_events);
    let fired = use_hook(FiredTimers::new);
    provide_context(fired);
    let sections = use_hook(Sections::new);
    provide_context(sections.clone());
    // The window's list interaction state (gui-component-architecture design
    // D11): one map keyed by a list instance's id, beside the per-destination
    // stores the old painters still read.
    let list_states = use_hook(ListStates::new);
    provide_context(list_states.clone());
    // The pointer point a right-press opens a menu at (design D7, D8): the
    // window's own fact, because the core never sees a coordinate. A list row
    // writes it, and the surface that paints the pointer-anchored menu reads it.
    let menu_anchor = use_hook(MenuAnchor::new);
    provide_context(menu_anchor);
    let clock = consume_context::<Arc<dyn Clock>>();
    // The playhead's clock and the Search debounce's clock (D10) are one
    // context value: the clone the playhead's hook moves keeps the original
    // for the Library store's debounce to arm.
    let playhead_clock = Arc::clone(&clock);
    let times: Arc<dyn Times> = Arc::new(SystemTimes::new());
    let playhead = use_hook(move || Playhead::new(Arc::clone(&playhead_clock), times));
    provide_context(playhead.clone());
    let reporter = use_layout_reporter();
    provide_context(reporter);
    let widths_store = use_hook(|| {
        PanelWidthsStore::new(load_gui_panel_widths(), Arc::new(save_gui_panel_widths))
    });
    provide_context(widths_store.clone());
    let divider_drag = use_hook(DividerDrag::new);
    provide_context(divider_drag);
    // The window's one drag gesture (gui-component-architecture design D9):
    // the Queue's reorder and the scrubber's seek arm this store, and the
    // root's pointer and key handlers below drive it.
    let drag_gesture = use_hook(DragGesture::new);
    provide_context(drag_gesture);
    let link = consume_context::<CoreLink>();
    // The Library panel's interaction store (D15): the port of `state.ts`'s
    // and `scroll.ts`'s module stores as one context value, over the sections
    // and the core link the commands go through.
    let library = use_hook(|| {
        LibraryState::new(
            sections.clone(),
            CoreLink::clone(&link),
            playhead.position,
            Arc::clone(&clock),
        )
    });
    provide_context(library.clone());
    // The Settings screen's interaction store (D15, row 8.1): the port of
    // `lib/settings/state.ts`'s and `pick-menu.ts`'s module stores as one
    // context value, over the core link the commands go through.
    let settings_state = use_hook(|| SettingsState::new(CoreLink::clone(&link)));
    provide_context(settings_state.clone());
    // The pointer target (gui-pointer-target-interaction design D1): the one
    // value a GUI key's routing reads. The launch copy writes it after each
    // window event from Blitz's hover node, and its readers peek only — no
    // component subscribes, so a hover change re-renders nothing.
    let pointer_target = use_signal(PointerTarget::default);
    provide_context(pointer_target);
    let pointer_target_store = consume_context::<PointerTargetStore>();
    use_hook(move || pointer_target_store.provide(pointer_target));

    // The sync on mount (D6): the window asks for the full snapshot once its
    // section listener is subscribed. The drain above is that listener; both
    // live for the window's life, as `App`'s `onMount` set them up.
    let sync_link = CoreLink::clone(&link);
    use_effect(move || {
        sync_link.sync();
    });

    // The root element takes focus on mount (D8): every keydown reaches its
    // one `onkeydown` handler.
    let mut root_mounted: Signal<Option<Event<MountedData>>> = use_signal(|| None);
    use_effect(move || {
        let mounted = root_mounted.cloned();
        spawn(async move {
            if let Some(event) = mounted {
                let _ = event.set_focus(true).await;
            }
        });
    });

    // The Settings screen's interaction state follows the `settings` section
    // (add-gui-settings-screen design D1), and a new `uiResetEpoch` in the
    // `panel` section resets the window's presentation — the Library
    // interaction stores, the panel widths, and the Settings state. The
    // widths reset here, the Library interaction stores with them (the port
    // of `reset.ts`'s `resetLibraryInteraction`), and the Settings state with
    // its port (row 8.1, `resetSettingsUi`); the `settings` section then
    // folds in (`syncSettingsFrame`). The effect reads the section stores and
    // writes the interaction stores — never one it read.
    let mut reset_store = widths_store.clone();
    let reset_sections = sections.clone();
    let reset_library = library.clone();
    let reset_lists = list_states.clone();
    let reset_settings = settings_state.clone();
    use_effect(move || {
        reset::note_ui_reset(
            &mut reset_store,
            &reset_sections,
            &reset_library,
            &reset_lists,
            &reset_settings,
        );
        let frame = reset_sections.settings.cloned();
        reset_settings.sync_settings_frame(frame.as_deref());
    });

    // The panel container the layout report carries the size of (D9): the
    // box the panel states are picked from. The launch copy writes a resize's
    // size into it before the frame that resolves at that size, and the effect
    // writes the measured one after each frame a change resolved; the
    // measurement reports to the core and hands to `Panel`, so the state the
    // window paints and the capacity the core applies come from one size.
    let viewport_size = use_hook(consume_context::<ViewportSize>);
    let container = use_container_size(viewport_size, &window);

    // The window channel's drain (D4): every event from outside the tree
    // dispatches here.
    use_window_drain(
        Drain {
            proxy: use_hook(consume_context::<BlitzShellProxy>),
            window_id,
            epoch,
            art_events,
            fired,
            sections: sections.clone(),
            playhead: playhead.clone(),
            library: library.clone(),
        },
        slot,
    );

    let mut container_mounted: Signal<Option<Event<MountedData>>> = use_signal(|| None);
    track_container_size(container_mounted, container);

    // The two-panel arrangement (add-gui-library-panel design D4): the Queue
    // panel beside the Library panel, picked from the measured Library column
    // width — the window width minus the Queue panel's current width. The
    // Queue panel's column and the Wide list column are the session's widths
    // (design D4): the dividers and the arrangement read one resolution.
    let connected = sections.connected.cloned();
    let attach = sections.attach.cloned();
    let settings_open = sections.settings.read().is_some();
    let overlay = sections.overlay.cloned();
    let panel = sections.panel.cloned();
    let playlists_open = sections.playlists.read().is_some();
    let has_library_section = sections.library.read().is_some();
    let container_size = container.cloned();
    let widths = resize::panel_widths(container_size, &panel, &widths_store.dragged());
    let arrangement = library_arrangement(container_size, widths.queue);
    // The Settings screen's own measure: its fixed 260 px sidebar, never the
    // dragged Queue column's width (design D11).
    let settings_screen_arrangement = settings_arrangement(container_size);
    // The Library panel's one presence fact (design D2, D10, D12): the
    // window holds the active destination's content, whose painters the
    // panel mounts. The key router gates on the same fact. (`libraryShown`
    // of `lib/library/state.ts`; its port lands with task 6.1.)
    let panel_shows = has_library_section || playlists_open;
    // The panel row's two columns (design D8): both in every arrangement but
    // Mini, which shows the Mini view's pick. The header's destination press
    // flips that pick while Mini holds; the Playlists screen is the Library
    // pick while it shows, whichever view is mounted.
    let mini_view = use_signal(MiniView::default);
    let mini = painted_view(mini_view.cloned(), playlists_open);
    let queue_visible = queue_column_shows(panel_shows, arrangement, mini);
    let library_visible = library_column_shows(panel_shows, arrangement, mini);
    let two_columns = queue_visible && library_visible;
    // The global header's facts (design D7) and its press (design D8): the
    // header reports which destination it opened, and the window flips the
    // same view the panel row reads. The active facts the press reads are this
    // render's, so the toggle answers the destination the frame carries.
    let header = header_facts(&sections);
    let header_current_tab = header.current_tab;
    let header_home_active = header.home_active;
    let mut opened_mini_view = mini_view;
    let on_destination_opened = Callback::new(move |pressed: usize| {
        destination_pressed(
            arrangement,
            &mut opened_mini_view,
            pressed,
            header_current_tab,
            header_home_active,
        );
    });
    // The container's backdrop holds one fill at every focus state (user
    // decision 2026-11-15), unlike the TUI's focus-reactive
    // `panel_appearance_focus` pick.
    let queue_canvas = canvas_var("queue-column");
    // Every handler holds its own link to the core (D4).
    let key_link = CoreLink::clone(&link);
    let press_link = CoreLink::clone(&link);
    // The press path's Library store (gui-collection-dropdown design D7): a
    // press anywhere in the window outside the collection dropdown closes it,
    // and the dropdown's own region stops the presses that land on it.
    let press_library = library.clone();
    // The press path's list map: the neutral header dropdowns hold their open
    // fact in `ListStates`, so the same press closes them (design D6).
    let press_lists = list_states.clone();
    let press_anchor = menu_anchor;
    let release_link = CoreLink::clone(&link);
    let move_link = CoreLink::clone(&link);
    let wheel_link = CoreLink::clone(&link);
    let cancel_link = CoreLink::clone(&link);
    let leave_link = CoreLink::clone(&link);
    // The divider drag's handlers hold their own copies (D4).
    let mut drag_release = divider_drag;
    let mut drag_cancel = divider_drag;
    let drag_move = divider_drag;
    // The drag gesture's handlers hold their own copies too: a `Signal` store
    // is a handle, so every copy drives the one armed drag.
    let mut gesture_press = drag_gesture;
    let mut gesture_up = drag_gesture;
    let mut gesture_move = drag_gesture;
    let mut gesture_cancel = drag_gesture;
    let mut gesture_leave = drag_gesture;
    let mut gesture_key = drag_gesture;

    rsx! {
        {root_style_element()}
        ThemeStyle {}
        main {
            id: "{ROOT_ELEMENT_ID}",
            class: "h-dvh w-full overflow-hidden bg-background text-foreground",
            tabindex: 0,
            onmounted: move |event| root_mounted.set(Some(event)),
            onkeydown: move |event: KeyboardEvent| {
                // An armed drag takes a bare Esc before the router sees it
                // (gui-component-architecture design D9), as the Queue
                // surface consumes it today.
                let key = input::dom_key(&event.data);
                if gesture_key.escape(&key) {
                    event.prevent_default();
                    return;
                }
                // Every keydown meets the window content's router first,
                // which takes the keys it handles and lets the forwarder send
                // the rest (add-gui-library-panel design D3). The Settings
                // steps run ahead of the Library ones (row 8.1); both read
                // the window's section stores and the interaction stores.
                let router = window_key_router(
                    library.clone(),
                    settings_state.clone(),
                    sections.clone(),
                    list_states.clone(),
                    key_link.clone(),
                    menu_anchor,
                    arrangement,
                    pointer_target,
                );
                input::on_keydown(&event, &router, &key_link);
            },
            onpointerdown: move |_event: PointerEvent| {
                // A press begins a new gesture: the release the last drag took
                // can no longer claim a click (design D9).
                gesture_press.pointer_down();
                // A press outside the collection dropdown closes it and clears
                // its filter text, a press outside the view popover or
                // the season dropdown closes it, and a press outside the
                // collapsed Search control's panel closes it, wherever in the
                // window the press lands (gui-collection-dropdown design D7,
                // D8; gtds design D15; user request 2026-11-19). The control's
                // own surface stops this handler, so a press inside acts on
                // the control. The close changes no pointer fact, so the press
                // still reaches the core.
                press_library.close_popovers();
                // The neutral header dropdowns keep their open fact in the
                // list map, so the same press closes the one that is open and
                // clears its filter text. The dropdown's own surface stops
                // this handler, so a press on it acts on it.
                press_lists.close_choices();
                // A press anywhere closes the pointer-anchored menu: the
                // press that opens one is its row's own context press, which
                // runs after this handler.
                press_anchor.close();
                // A press no control claimed lands outside every painted
                // target: the core disarms prefix mode and closes an open
                // overlay, as the point path's outside press did. A control's
                // own press stops this handler, so a press inside reaches the
                // core as that control's act instead.
                press_link.outside_press();
            },
            onpointerup: move |event: PointerEvent| {
                // A divider drag ends on the same release the core receives,
                // as the window's `window` listener did. The one drag gesture
                // drops on the release too, wherever in the window the
                // pointer is (design D9).
                drag_release.end();
                let coordinates = event.data.client_coordinates();
                gesture_up.pointer_up(DragPoint::from_client(coordinates.x, coordinates.y));
                release_link.pointer_activity();
            },
            onpointermove: move |event: PointerEvent| {
                // A divider drag's moves report through the drag's callback
                // before the move forwards to the core, as the former client
                // `window` listener and the root's forwarder both did. The
                // drag gesture reads the same motion: Blitz has no pointer
                // capture, so a drag that leaves its row still reaches the
                // root by bubbling (design D9).
                let coordinates = event.data.client_coordinates();
                gesture_move.pointer_move(DragPoint::from_client(coordinates.x, coordinates.y));
                drag_move.pointer_move(coordinates.x);
                move_link.pointer_activity();
            },
            onwheel: move |_event: WheelEvent| {
                // The wheel scrolls natively: the panels scroll their own
                // boxes in CSS pixels, so the window reports only the pointer
                // activity the core's prefix disarm reads.
                wheel_link.pointer_activity();
            },
            oncontextmenu: move |event: MouseEvent| {
                // The window's own context menu is turned off
                // (add-tauri-gui-client D11); blitz already emits the right
                // press (D8), so the handler only prevents the default.
                input::on_contextmenu(&event);
            },
            onpointercancel: move |_event: PointerEvent| {
                // The cancelled gesture drops the divider's drag and the drag
                // gesture's too.
                drag_cancel.end();
                gesture_cancel.cancel();
                cancel_link.pointer_activity();
            },
            onpointerleave: move |_event: PointerEvent| {
                // The pointer left the window: the drag gesture ends with no
                // effect, as it does today (design D9).
                gesture_leave.pointer_leave();
                leave_link.pointer_activity();
            },
            // No `onblur` here: Blitz blurs this root whenever a click moves
            // the focus off it (every press on a Queue row does), so a blur
            // is not the window losing the pointer, and forwarding it as a
            // `cancel` erased the core's double-click pair on every press.
            if connected && attach.is_none() {
                div {
                    // The window's one column (design D7): the global header
                    // above the panel row, in every arrangement. The panel row
                    // keeps the box the arrangement measures, so the header's
                    // 56 px band sits outside that measure.
                    class: "flex h-full min-h-0 w-full min-w-0 flex-col",
                    if !settings_open {
                        LibraryTopBar {
                            tabs: header.tabs.clone(),
                            // The Playlists screen is the selected destination
                            // while it shows: no tab and not Home marks itself.
                            current_tab: if playlists_open { None } else { header.current_tab },
                            home_active: header.home_active && !playlists_open,
                            playlists_active: playlists_open,
                            on_destination_opened: Some(on_destination_opened),
                            mini: arrangement == GuiArrangement::Mini,
                        }
                    }
                    div {
                        class: "relative flex min-h-0 flex-1 w-full min-w-0 overflow-hidden",
                        "data-arrangement": arrangement.name(),
                        style: "background: {queue_canvas};",
                        onmounted: move |event| container_mounted.set(Some(event)),
                        if settings_open {
                            // The Settings screen replaces the two panels while
                            // its section is present (add-gui-settings-screen
                            // design D11): no player panel, queue, or Library
                            // panel mounts, and playback continues. The screen's
                            // Mini check measures the window minus its fixed
                            // 260 px sidebar, which the root measures separately
                            // from the Library panel's own arrangement.
                            SettingsScreen { arrangement: settings_screen_arrangement }
                        } else {
                            // Paint order, left to right: Library panel, Queue
                            // divider, Queue column (design D1).
                            {library_column(
                                library_visible,
                                playlists_open,
                                has_library_section,
                                arrangement,
                                widths,
                            )}
                            if two_columns && !panel.collapsed {
                                {queue_divider(widths.queue, widths_store.clone(), container)}
                            }
                            {queue_column(
                                queue_visible,
                                two_columns,
                                queue_column_class(two_columns),
                                widths.queue,
                                container,
                                library_visible,
                            )}
                        }
                    }
                }
                {overlay_layer(overlay.as_ref())}
                // The floating toast cards (design D7 of `gui-floating-toasts`):
                // mounted last, so they paint over the panels, the Settings
                // screen, and the overlays, and nothing while none is live.
                ToastStack {}
            } else {
                // The pre-attach states (design D9): the wait before the
                // first batch, the Owner attach outcomes, and the mismatch
                // prompt. The attach screen reads the `attach` section
                // itself.
                AttachScreen {}
            }
        }
    }
}

mod render;
mod reset;

#[cfg(test)]
mod tests;
