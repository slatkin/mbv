//! The window's root (D6 of `replace-tauri-with-blitz`): the port of
//! `App` and `main.ts`. The stylesheet mounts with the cell-unit rule
//! of `window/cells.rs` first, so the first paint resolves every `calc()`
//! over the two properties (main.ts's `applyCellUnit` before mount), the
//! theme style (`window/theme.rs`) follows, and the tree composes the
//! overlays, the Settings screen, and the player and Library trees exactly as
//! `App` does. The `sync` on mount asks the core for
//! its first full batch, as the `onMount` `sync` did.

use std::rc::Rc;
use std::sync::{Arc, LazyLock};

use blitz_shell::BlitzShellProxy;
use dioxus_native::prelude::*;
use mbv_config::save_gui_panel_widths;

use crate::bridge::layout::LayoutSize;
use crate::gui_core::GuiSnapcastCommand;
use crate::window::arrangement::{GuiArrangement, library_arrangement, settings_arrangement};
use crate::window::cells::cell_unit_rule;
use crate::window::channel::{CoreLink, EventSlot};
use crate::window::chrome::chrome_rule;
use crate::window::clock::{Clock, FiredTimers};
use crate::window::components::art_image::ArtEvents;
use crate::window::components::gesture::DragGesture;
use crate::window::components::library_top_bar::HeaderPress;
use crate::window::components::list_drag::ListDragSession;
use crate::window::components::list_drag::preview::DragPreviewLayer;
use crate::window::components::reader::ReaderKeys;
use crate::window::components::snapcast::SnapcastControls;
use crate::window::components::toast_stack::ToastStack;
use crate::window::layout::{
    ViewportSize, container_resize, height_resize, use_container_size, use_layout_reporter,
};
use crate::window::library::state::LibraryState;
use crate::window::list_states::ListStates;
use crate::window::menu_anchor::MenuAnchor;
use crate::window::pin::edge_handle::PinEdgeHandle;
use crate::window::pin::host::PinAvailability;
use crate::window::pin::size_effect::use_pinned_size;
use crate::window::pin::start::{PinStart, initial_pin_state};
use crate::window::pin::state::{PinState, mini_browse, pinned_columns};
use crate::window::playhead::mark::{MarkPhase, use_step_rule};
use crate::window::playhead::{Playhead, SystemTimes, Times};
use crate::window::pointer_target::{PointerTarget, PointerTargetStore};
use crate::window::resize::PanelWidthsStore;
use crate::window::sections::Sections;
use crate::window::settings::pin::PinnedSettings;
use crate::window::settings::state::SettingsState;
use crate::window::theme::{ThemeStyle, canvas_var};
use crate::window::tooltip::{TooltipLayer, TooltipStore, VisibleTooltip};
use crate::window::video_route::VideoStage;
use crate::window::{input, resize};
use drain::{Drain, use_window_drain};
use key_router::{KeyStores, window_key_router};
use pinned_pick::use_pinned_pick_effects;
use reader_wiring::use_reader_mount;
use render::{
    LibraryNav, LibraryRail, QueueFacts, ReaderSlot, library_column, library_playback_panel,
    overlay_layer, queue_column, queue_divider, reader_columns, settings_screen_row, slot_screen,
    top_bar, top_bar_props, use_reader_reset,
};
use views::{
    MiniView, RailFacts, RightNavFacts, WideHero, destination_opened, header_facts, header_screen,
    library_column_shows, library_rail_shows, painted_view, queue_column_shows, queue_rail_shows,
    rail_facts, right_nav_mode,
};

/// The generated stylesheet (D11): `make gui-css` builds it from
/// `assets/app.css` over the Rust sources, and the output is committed.
const APP_GENERATED_CSS: &str = include_str!("../../assets/app.generated.css");

/// The root's one style element: the cell-unit and chrome-height rules first,
/// then the stylesheet (D6). The crate is its reader: a geometry test lays its
/// boxes out with the CSS the window ships, so the fixture cannot drift from
/// `assets/app.css`.
pub(crate) static ROOT_STYLE: LazyLock<String> = LazyLock::new(|| {
    format!(
        "{}\n{}\n{}",
        cell_unit_rule(),
        chrome_rule(),
        APP_GENERATED_CSS
    )
});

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

pub use views::SnapcastToggleFacts;
pub(crate) use views::snapcast_facts;

/// The Queue column's class for its one root slot. Two columns pin its width;
/// a queue-only panel fills the window. An unpinned queue-only panel never
/// paints the collapsed rail (the `Panel` gates the collapse toggle on the
/// Library panel beside it); a pinned one is rail-wide, so the class still
/// fills the window and no class end-aligns a rail.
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
    let slot = use_hook(consume_context::<EventSlot>);
    let art_events = use_hook(ArtEvents::new);
    provide_context(art_events);
    let fired = use_hook(FiredTimers::new);
    provide_context(fired);
    // The startup pin context (`gui-pin-window` design D10). Its `[panel]` config
    // seeds the panel section, so a pinned read before the first batch sees the
    // user's layout, and its saved widths seed the width store below.
    let start = use_hook(consume_context::<PinStart>);
    let sections = use_hook(|| Sections::with_panel_config(start.panel().clone()));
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
    // Playing mark steps (change `artist-page-album-sections` D9): one phase beside
    // the playhead; the drain hands it its step timer.
    let mark_clock = Arc::clone(&clock);
    let mark_anchor = playhead.anchor;
    let mark = use_hook(move || MarkPhase::new(mark_clock, mark_anchor));
    provide_context(mark.clone());
    use_step_rule(mark.clone());
    let reporter = use_layout_reporter();
    provide_context(reporter);
    let widths_store =
        use_hook(|| PanelWidthsStore::new(start.widths(), Arc::new(save_gui_panel_widths)));
    provide_context(widths_store.clone());
    // The window-scope pin state (design D6). It starts from the startup pin
    // decision (D10): the Queue view when the host accepted the saved pin before
    // the first build, otherwise unpinned. The size effect reads it, and the
    // redock commits it through the drain once an accepted re-create lands.
    let pin_state = use_signal(|| initial_pin_state(&start));
    provide_context(pin_state);
    use_pinned_size(pin_state, &sections, &widths_store);
    // The window's one drag gesture (gui-component-architecture design D9):
    // the Queue's reorder and the scrubber's seek arm this store, and the
    // element that captured the pointer drives it. The root clears the taken
    // release on a press, consumes Esc on a keydown, and drives the list drag
    // session's own drag (design D2 of `gui-native-drag-and-drop`).
    let drag_gesture = use_hook(DragGesture::new);
    provide_context(drag_gesture);
    // The window's one list drag (gui-native-drag-and-drop design D1, D2): the
    // session a source level arms and a drop target registers with, over the one
    // gesture above. The root is its capture site, so a source list can unmount
    // mid-drag without losing the drag. Its autoscroll ticks arrive as fired
    // timers, so the root hands them back to the session (design D9).
    let drag_session = use_hook(|| ListDragSession::new(Some(drag_gesture), Arc::clone(&clock)));
    provide_context(drag_session.clone());
    drag::use_autoscroll(drag_session.clone());
    // The window's video route (`add-gui-inline-video` design D8): the
    // root-scope value that hosts a video run's mpv core. The Pin or Unpin
    // re-dock keeps the `VirtualDom`, so the route survives it (design D9). The
    // window makes it as a root context (`launch.rs`), so its own root-scope
    // lookup finds it.
    // The stage's video fact (`add-gui-inline-video` design D11): the aspect
    // ratio the route's worker last reported, `None` while the run has no video
    // and after it ends. The window writes it, and the stage subscribes to it
    // here, so the swap between the still and the run's video rides that write's
    // own edge and never waits for an unrelated re-render.
    let video_stage = consume_context::<VideoStage>();
    let video_aspect: Signal<Option<f32>> = use_signal(|| None);
    use_hook(move || video_stage.provide(video_aspect));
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
    // The pinned Panel-step context (design D9): the pin state, the live sections,
    // and the panel host the launch provides, when there is one.
    let pin_host = use_hook(try_consume_context::<Rc<PinAvailability>>);
    let settings_state = use_hook(|| {
        SettingsState::new(CoreLink::clone(&link)).with_pin(PinnedSettings::new(
            pin_state,
            sections.clone(),
            pin_host.clone(),
        ))
    });
    provide_context(settings_state.clone());
    // The Snapcast rows' controls (task 7.8, design D8 of
    // `add-snapcast-service`): the one store the Settings screen's Snapcast
    // section paints from and the window's local keys write, built here so a
    // key and a pointer write the same signals.
    let snapcast_commands = CoreLink::clone(&link);
    let snapcast_command = use_callback(move |command: GuiSnapcastCommand| {
        snapcast_commands.snapcast(command);
    });
    let snapcast = use_hook(move || SnapcastControls::new(snapcast_command));
    provide_context(snapcast.clone());
    // The pointer target (gui-pointer-target-interaction design D1): the one
    // value a GUI key's routing reads. The launch copy writes it after each
    // window event from Blitz's hover node, and its readers peek only — no
    // component subscribes, so a hover change re-renders nothing.
    let pointer_target = use_signal(PointerTarget::default);
    provide_context(pointer_target);
    let pointer_target_store = consume_context::<PointerTargetStore>();
    use_hook(move || pointer_target_store.provide(pointer_target));
    // The window's hover tooltip (`gui-tooltips` design D3): the root's one
    // signal, painted by the `TooltipLayer` below and written by the store the
    // launch provides. Only the layer reads it, so a hover that shows nothing
    // re-renders nothing, and the store hands the clock over with it.
    let visible_tooltip: Signal<Option<VisibleTooltip>> = use_signal(|| None);
    provide_context(visible_tooltip);
    let tooltip_store = consume_context::<TooltipStore>();
    let provided_store = tooltip_store.clone();
    let tooltip_clock = Arc::clone(&clock);
    use_hook(move || provided_store.provide(visible_tooltip, tooltip_clock));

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
    let container = use_container_size(viewport_size);

    // The window channel's drain (D4): every event from outside the tree
    // dispatches here.
    use_window_drain(
        Drain {
            proxy: use_hook(consume_context::<BlitzShellProxy>),
            art_events,
            fired,
            sections: sections.clone(),
            playhead: playhead.clone(),
            mark,
            library: library.clone(),
            pin_state,
            link: link.clone(),
            pin_host: pin_host.clone(),
            widths: widths_store.clone(),
            tooltip: tooltip_store,
        },
        slot,
    );

    // The container's own measure (D9, D5): the box's `onresize` handler writes
    // the size the panel states, the arrangement, and the column widths read.
    let container_resize = container_resize(container);

    // The two-panel arrangement (add-gui-library-panel design D4): the Queue
    // panel beside the Library panel, picked from the measured Library column
    // width — the window width minus the Queue panel's current width. The
    // Queue panel's column and the Wide list column are the session's widths
    // (design D4): the dividers and the arrangement read one resolution.
    let connected = sections.connected.cloned();
    let settings_open = sections.settings.read().is_some();
    let overlay = sections.overlay.cloned();
    let panel = sections.panel.cloned();
    let playlists_open = sections.playlists.read().is_some();
    let snapcast_open = sections.snapcast.read().screen_open;
    // The reader's place in the Library panel's slot (design D7 of
    // `add-opds-ebook-reader`): the window's own state, which the Read action
    // writes as it opens a book. Settings, Playlists, and
    // Snapcast come first, so a screen that opens over the row closes the
    // reader and drops its focus: closing that screen never strands the window
    // with the Queue hidden.
    let reader_slot = use_signal(ReaderSlot::default);
    // The reset behind that mask (design D7): the effect writes the default
    // into the signal, so closing the screen never brings the reader back in
    // focus. It reads the screens itself, so their changes reach it.
    let reset_sections = sections.clone();
    use_reader_reset(reader_slot, move || {
        reset_sections.settings.read().is_some()
            || reset_sections.playlists.read().is_some()
            || reset_sections.snapcast.read().screen_open
    });
    let reader = reader_slot
        .cloned()
        .yielded(settings_open || playlists_open || snapcast_open);
    // The state the reader paints and the window's key router moves (design D9
    // of `add-opds-ebook-reader`), so a key and a toolbar pill move one reader.
    let reader_keys = use_signal(ReaderKeys::default);
    // The reader's mount (design D5 of `add-opds-ebook-reader`), which the Read
    // action fills as it opens a book: none open keeps the slot's own box.
    let reader_mount = use_reader_mount(reader_slot, reader_keys);
    reader_wiring::provide_reader_window(reader_slot, reader_mount, reader_keys);
    // The one screen that takes the Library panel's slot.
    let slot = slot_screen(playlists_open, snapcast_open, reader);
    // Whether a screen takes the Library panel's slot.
    let slot_open = reader.shows() || playlists_open || snapcast_open;
    // The screen that shows in place of the Library panel, which the header
    // marks and its own control presses.
    let screen = header_screen(playlists_open, settings_open, snapcast_open);
    let has_library_section = sections.library.read().is_some();
    let container_size = container.cloned();
    let root_height: Signal<Option<f32>> = use_signal(|| None);
    let widths = resize::panel_widths(container_size, &panel, &widths_store.dragged());
    let arrangement = library_arrangement(container_size, widths.queue);
    // The Settings screen's own measure: its fixed 260 px sidebar, never the
    // dragged Queue column's width (design D11).
    let settings_screen_arrangement = settings_arrangement(container_size);
    // The Library panel's one presence fact (design D2, D10, D12): the
    // window holds the active destination's content, whose painters the
    // panel mounts. The key router gates on the same fact. (`libraryShown`
    // of `lib/library/state.ts`; its port lands with task 6.1.)
    let panel_shows = has_library_section || slot_open;
    // The panel row's two columns (design D8): both in every arrangement but
    // Mini, which shows the Mini view's pick. The header's destination press
    // flips that pick while Mini holds; the Playlists screen is the Library
    // pick while it shows, whichever view is mounted.
    let mini_view = use_signal(MiniView::default);
    // The pinned Queue view's pick (design D4, D7 of `gui-pinned-mini-browse`):
    // the Find in Library reveal, the screens that open into the Library slot,
    // and the close of a screen the Queue pick would leave unpainted.
    use_pinned_pick_effects(&sections, pin_state, mini_view, CoreLink::clone(&link));
    let mini = painted_view(mini_view.cloned(), slot_open);
    // While pinned, the pinned view picks the columns in place of the Mini
    // pick (design D6). The rail paints the Queue column alone whatever the
    // pick, and the Library column still needs its content.
    let pin = pin_state.cloned();
    let pinned = matches!(pin, PinState::Pinned { .. });
    // The Mini browse (design D9 of `gui-pinned-mini-browse`): the pinned Queue
    // view's Library pick paints the Library panel without its summary panel,
    // and the Library key map leaves the panel's list to no key. A screen over
    // the panel row — the Settings screen takes it whole — is no Mini browse.
    let mini_browse = mini_browse(pin, settings_open || slot_open);
    // The inner-edge handle paints while the pinned window shows the Queue or
    // the Full view, never on the collapsed rail (design D8).
    let edge_view = match pin {
        PinState::Pinned { view, .. } if !panel.collapsed => Some(view),
        PinState::Pinned { .. } | PinState::Unpinned => None,
    };
    let header_hidden = pinned && panel.collapsed;
    let columns = match pin {
        PinState::Pinned { view, pick } => {
            let columns = pinned_columns(view, pick, panel.collapsed, panel_shows);
            (columns.queue, columns.library)
        }
        PinState::Unpinned => (
            queue_column_shows(panel_shows, arrangement, mini),
            library_column_shows(panel_shows, arrangement, mini),
        ),
    };
    // Focus mode collapses the Queue column, so the reader fills the window
    // (design D7 of `add-opds-ebook-reader`); every other state keeps the
    // columns the arrangement and the pin resolved.
    let (queue_visible, library_visible) = reader_columns(reader, columns);
    let two_columns = queue_visible && library_visible;
    let queue_active = queue_visible && !library_visible;
    // The column that paints the playback panel (`queue-playback-panel` *The
    // Library playback panel renders exactly when the queue column is hidden*):
    // the Queue column paints it whenever it shows, and a section press that
    // takes the Queue column away hands the panel to the Library column instead
    // of dropping it.
    // The Library column's panel paints above the header and the rail, where
    // the Queue column paints it, so it measures the same height the Queue
    // column's panel container has: the whole root column (user report
    // 2026-12-23: the panel moved when the library showed). Focus mode paints
    // none: the reader takes the whole window there (design D7 of
    // `add-opds-ebook-reader`).
    let playback_panel =
        (!queue_visible && !settings_open && !reader.focus()).then(|| LayoutSize {
            height: root_height.cloned().unwrap_or(container_size.height),
            ..container_size
        });
    // The global header's facts (design D7) and its press (design D8): the
    // header reports which destination it opened, and the window flips the
    // same view the panel row reads. The active facts the press reads are this
    // render's, so the toggle answers the destination the frame carries.
    let header = header_facts(&sections);
    let header_current_tab = header.current_tab;
    let header_home_active = header.home_active;
    let mut opened_mini_view = mini_view;
    let mut opened_pin = pin_state;
    // The reader's own facts (design D8): a destination press closes the book a
    // reader holds, and the pin rule reads the same covering fact.
    let mut opened_keys = reader_keys;
    let opened_reader = reader_slot;
    let on_destination_opened = Callback::new(move |press: HeaderPress| {
        destination_opened(
            press,
            opened_reader.peek().shows(),
            &mut opened_keys,
            arrangement,
            &mut opened_pin,
            &mut opened_mini_view,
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
    // The press path's list map: the neutral header dropdowns hold their open
    // fact in `ListStates`, so the same press closes them (design D6).
    let press_lists = list_states.clone();
    let press_anchor = menu_anchor;
    // The press path's Snapcast cards: the row menu and the stream pick close
    // on a press anywhere outside them (user request 2026-12-03).
    let press_snapcast = snapcast.clone();
    // The press path's Search state: an outside press closes the scope menu the
    // Search control opens (change `expand-global-search-services` design D5).
    let press_library = library.clone();
    let release_link = CoreLink::clone(&link);
    let move_link = CoreLink::clone(&link);
    let wheel_link = CoreLink::clone(&link);
    let cancel_link = CoreLink::clone(&link);
    let leave_link = CoreLink::clone(&link);
    // The drag gesture's handlers hold their own copies: a `Signal` store is a
    // handle, so both copies drive the one armed drag.
    let mut gesture_press = drag_gesture;
    let mut gesture_key = drag_gesture;
    // The root's list drag handlers (design D2) hold their own copies too: the
    // session and the gesture are handles, so every copy drives the one drag.
    let gesture_move = drag_gesture;
    let gesture_release = drag_gesture;
    let gesture_lost = drag_gesture;
    let gesture_click = drag_gesture;
    let session_press = drag_session.clone();
    let session_move = drag_session.clone();
    let session_release = drag_session.clone();
    let session_lost = drag_session.clone();
    // The root is the drag's capture site (design D2), so it is the element the
    // crossing motion captures the pointer on. The bind is not mutable: an
    // `onmounted` event is set once, and the capture reads the value.
    let root_capture = root_mounted;
    // The root's inline cursor (design D7): during a started drag the capture
    // target's cursor applies wherever the pointer is, so the window shows the
    // drag's own cursor — `grabbing` over a reorder target, `copy` over the Queue
    // for an enqueue drag, and `no-drop` with no target. A drag that has not
    // started sets no cursor and keeps the control's own.
    let drag_cursor = drag::cursor_style(
        drag_gesture.started(),
        drag_session.kind(),
        drag_session.hover().is_some(),
    );

    // Keep the Queue artwork flush with the top window border: two columns put
    // the tab bar only above the Library & Hero column, the Queue alone puts the
    // reduced Mini tab bar inside the Queue panel above the queue toolbar, and
    // Settings or the Mini Library view spans it across the top of the window.
    let top_bar_in_library = !settings_open && two_columns;
    let top_bar_in_queue = !settings_open && !two_columns && queue_visible;
    let mini_bar = arrangement == GuiArrangement::Mini;
    let queue_mini_bar = (top_bar_in_queue && !header_hidden).then(|| {
        top_bar_props(
            header.clone(),
            screen,
            true,
            queue_active,
            on_destination_opened,
        )
    });
    // The rails beside the Library column (design D3 of
    // `add-miniview-navigation-rail`; design D1 of
    // `gui-library-navigation-sidebar`): the Mini Library view's and the pinned
    // Queue view's left rail, and the right edge's sidebar or rail.
    // The Wide Hero pane's collapse, which decides where the right edge's rail
    // stands and whether its floor carries the pane's expand control (design
    // D1, D4). A `Memo`, so only the collapse itself re-renders the root.
    let hero_ui = library.ui;
    let hero_collapsed = use_hook(move || Memo::new(move || hero_ui.read().hero_collapsed));
    let library_rail_height: Signal<Option<f32>> = use_signal(|| None);
    let rail = rail_facts(
        &sections,
        header.tabs.clone(),
        screen,
        queue_active,
        Some(on_destination_opened),
    );
    let library_rail = library_rail_shows(
        arrangement,
        pin,
        library_visible,
        queue_visible,
        panel.collapsed,
    )
    .then(|| LibraryRail {
        facts: rail.clone(),
        height: library_rail_height,
        fallback_height: container_size.height,
    });
    let right_nav = right_nav_mode(RightNavFacts {
        settings_open,
        settings_arrangement: settings_screen_arrangement,
        arrangement,
        pin,
        slot,
        reader_focus: reader.focus(),
        hero: WideHero::of(
            sections
                .library
                .cloned()
                .is_some_and(|section| section.hero.is_some()),
            hero_collapsed.cloned(),
        ),
    });
    let nav = right_nav.mounted().then(|| LibraryNav {
        mode: right_nav,
        // A screen of the window is the route while it shows, so no destination
        // marks itself current beside it, as the top bar marks the same press.
        facts: RailFacts {
            current_tab: if screen.is_some() {
                None
            } else {
                rail.current_tab
            },
            ..rail
        },
        fallback_height: container_size.height,
    });

    rsx! {
        {root_style_element()}
        ThemeStyle {}
        main {
            id: "{ROOT_ELEMENT_ID}",
            class: "h-dvh w-full overflow-hidden bg-background text-foreground",
            style: "{drag_cursor}",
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
                    snapcast.clone(),
                    sections.clone(),
                    list_states.clone(),
                    key_link.clone(),
                    menu_anchor,
                    arrangement,
                    mini_browse,
                    KeyStores { pointer: pointer_target, reader: reader_keys, reader_slot },
                );
                input::on_keydown(&event, &router, &key_link);
            },
            onpointerdown: move |_event: PointerEvent| {
                pointer::press(
                    &mut gesture_press,
                    session_press.clone(),
                    &press_lists,
                    press_anchor,
                    &press_snapcast,
                    &press_library,
                    &press_link,
                );
            },
            onpointerup: move |event: PointerEvent| {
                pointer::activity(&release_link);
                // The release that ends the session's drag (design D2): it sends
                // the drop, or ends the arm a press that never moved left.
                drag::release(session_release.clone(), gesture_release, &event);
            },
            onpointermove: move |event: PointerEvent| {
                pointer::activity(&move_link);
                // The motion that crosses the threshold captures the pointer on
                // this root (design D2), so the drag outlives the list it
                // started in.
                drag::motion(session_move.clone(), gesture_move, root_capture.cloned(), &event);
            },
            // The wheel scrolls natively, since the panels scroll their own
            // boxes in CSS pixels, so the window reports only the activity.
            onwheel: move |_event: WheelEvent| { pointer::activity(&wheel_link); },
            oncontextmenu: move |event: MouseEvent| {
                // The window's own context menu is turned off
                // (add-tauri-gui-client D11); blitz already emits the right
                // press (D8), so the handler only prevents the default.
                input::on_contextmenu(&event);
            },
            onpointercancel: move |_event: PointerEvent| {
                pointer::activity(&cancel_link);
            },
            onpointerleave: move |_event: PointerEvent| {
                pointer::activity(&leave_link);
            },
            // The capture ended under the drag (design D2): the root is the
            // capture's target, so it is the element that sees the loss, and the
            // drag ends with it.
            onlostpointercapture: move |_event: PointerEvent| {
                drag::lost_capture(session_lost.clone(), gesture_lost);
            },
            // A started drag's release raises its click on the capture's target,
            // this root (design D2): the click is the drag's, not the root's, so
            // it reaches nothing behind the release.
            onclick: move |event: MouseEvent| drag::click(gesture_click, &event),
            // No `onblur` here: Blitz blurs this root whenever a click moves
            // the focus off it (every press on a Queue row does), so a blur
            // is not the window losing the pointer, and forwarding it as a
            // `cancel` erased the core's double-click pair on every press.
            // The main content paints once the core's first batch arrives
            // (design D4 of `gui-attach-before-window`): before that the root
            // paints nothing but its theme background.
            if connected {
                div {
                    class: "flex h-full min-h-0 w-full min-w-0 flex-col",
                    onresize: height_resize(root_height),
                    // The Library column's playback panel (`queue-playback-panel`
                    // *The Library playback panel renders exactly when the queue
                    // column is hidden*): first in the window, above the header
                    // and the rail, where the Queue column paints its own.
                    {library_playback_panel(playback_panel)}
                    if !top_bar_in_library && !top_bar_in_queue {
                        {top_bar(
                            !header_hidden,
                            header.clone(),
                            screen,
                            mini_bar,
                            queue_active,
                            on_destination_opened,
                        )}
                    }
                    div {
                        class: "relative flex min-h-0 flex-1 w-full min-w-0 overflow-hidden",
                        "data-arrangement": arrangement.name(),
                        style: "background: {queue_canvas};",
                        onresize: container_resize,
                        if settings_open {
                            // The Settings screen takes the panel row while its
                            // section is present (add-gui-settings-screen design
                            // D11), below the same global header as every other
                            // screen: no player panel, queue, or Library panel
                            // mounts, and playback continues. The screen's Mini
                            // check measures this row minus its fixed 260 px
                            // sidebar, which the root measures separately from
                            // the Library panel's own arrangement. The right
                            // edge's rail stands beside it (design D7).
                            {settings_screen_row(settings_screen_arrangement, nav)}
                        } else {
                            // Paint order, left to right: Queue column, Queue
                            // divider, Library panel (Queue always on the left).
                            {queue_column(
                                queue_visible,
                                two_columns,
                                queue_column_class(two_columns),
                                widths.queue,
                                container,
                                QueueFacts {
                                    library_visible,
                                    pinned,
                                    mini_bar: queue_mini_bar,
                                    rail: queue_rail_shows(arrangement, pin),
                                },
                            )}
                            if two_columns && !panel.collapsed {
                                {queue_divider(widths.queue, widths_store.clone(), container)}
                            }
                            if top_bar_in_library {
                                // The 1 px `--canvas-border` rule separates the
                                // Queue column from the Library column in both
                                // expanded and collapsed Queue states, matching
                                // the Hero pane's own `border-l`.
                                div {
                                    class: "flex h-full min-h-0 min-w-0 flex-1 flex-col border-l",
                                    style: "border-color: var(--canvas-border);",
                                    {top_bar(
                                        !header_hidden,
                                        header,
                                        screen,
                                        false,
                                        queue_active,
                                        on_destination_opened,
                                    )}
                                    {library_column(
                                        library_visible,
                                        slot,
                                        has_library_section,
                                        arrangement,
                                        widths,
                                        mini_browse,
                                        library_rail,
                                        nav,
                                        reader_mount.cloned(),
                                    )}
                                }
                            } else {
                                {library_column(
                                    library_visible,
                                    slot,
                                    has_library_section,
                                    arrangement,
                                    widths,
                                    mini_browse,
                                    library_rail.clone(),
                                    nav.clone(),
                                    reader_mount.cloned(),
                                )}
                            }
                            if let Some(view) = edge_view {
                                PinEdgeHandle { view, container }
                            }
                        }
                    }
                }
                {overlay_layer(overlay.as_ref())}
                // The floating toast cards (design D7 of `gui-floating-toasts`):
                // mounted last, so they paint over the panels, the Settings
                // screen, and the overlays, and nothing while none is live.
                ToastStack {}
                // The running list drag's card (design D8 of
                // `gui-native-drag-and-drop`): mounted after the toasts, so it
                // paints over every panel, overlay, and toast, and nothing while
                // no drag has started.
                DragPreviewLayer {}
            }
            // The window's hover tooltip (`gui-tooltips` design D4): mounted
            // last and outside the screen switch, so it floats over every
            // panel, scroll container, popup, and toast, and works on every
            // screen the window paints.
            TooltipLayer {}
        }
    }
}

mod drag;
mod drain;
pub(crate) mod key_router;
mod pinned_pick;
mod pointer;
mod reader_wiring;
pub(crate) mod render;
mod reset;
pub mod views;

#[cfg(test)]
mod tests;
