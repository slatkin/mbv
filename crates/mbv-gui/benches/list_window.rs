//! Baseline bench for the GUI list window's per-key cost (`gui-list-painted-layout`
//! design D7, `docs/architecture/performance.md`).
//!
//! One open Music tree fixture paints ~10,000 rows: 200 root artists, five
//! albums each, ten tracks each, every expandable node open. The harness mounts
//! one `VirtualDom` so the window's list state can create its signals, primes the
//! fixture list's slot there, and drives the two rules a key press pays for:
//!
//! - the Library list key route with a bare Down key, which measures the step
//!   against the rows the open nodes paint;
//! - a viewport measurement with a selection near the list's end, alternating
//!   the measured height by one pixel per iteration so the reveal path runs.
//!
//! Benches are manual runs, never part of nextest.

use std::cell::RefCell;
use std::hint::black_box;
use std::rc::Rc;
use std::sync::mpsc;

use criterion::{Criterion, criterion_group, criterion_main};
use dioxus_native::prelude::*;

use mbv_gui::bridge::frame::library::GuiLibrarySection;
use mbv_gui::bridge::frame::list::{
    GuiListFrame, GuiListHeaderFrame, GuiListHeadingFrame, GuiListId, GuiListRefreshFrame,
    GuiListRowFrame, GuiListShape, GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey, GuiRowRole,
};
use mbv_gui::bridge::keys::{DomKey, DomModifiers};
use mbv_gui::core_thread::CoreInput;
use mbv_gui::window::channel::CoreLink;
use mbv_gui::window::components::list::ListRow;
use mbv_gui::window::components::list::library::route_library_list_key;
use mbv_gui::window::components::list::viewport::{RowHeights, RowLayout};
use mbv_gui::window::list_states::{ListStates, PaintedLayout};
use mbv_gui::window::pointer_target::{PointerList, PointerTarget};

/// Root artists in the Music fixture; each opens five albums.
const ARTISTS: usize = 200;
/// Albums under one artist; each opens ten tracks.
const ALBUMS_PER_ARTIST: usize = 5;
/// Tracks under one album.
const TRACKS_PER_ALBUM: usize = 10;

/// The list instance the fixture and its state share.
const LIST: &str = "bench-list";

/// The Music tree's role heights, as `library_heights` states them for a tree
/// with no rail.
const HEIGHTS: RowHeights = RowHeights {
    root: 44.0,
    collection: 32.0,
    branch: 30.0,
    leaf: 30.0,
    heading: 28.0,
    spacer: 12.0,
    field: 46.0,
};

/// The viewport height the measurement bench holds near.
const VIEWPORT: f32 = 600.0;

/// One keydown the DOM would name.
fn dom(key: &'static str) -> DomKey {
    DomKey {
        key: key.to_owned(),
        code: String::new(),
        meta_key: false,
        repeat: false,
        modifiers: DomModifiers {
            shift_key: false,
            ctrl_key: false,
            alt_key: false,
        },
    }
}

/// One fixture row.
fn row(key: String, role: GuiRowRole, depth: usize, expandable: bool) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(&key),
        role,
        depth,
        cells: GuiRowCellsFrame {
            number: None,
            title: key,
            subtitle: None,
            facts: Vec::new(),
            trailing: None,
        },
        columns: Vec::new(),
        description: None,
        play: None,
        playing: false,
        span: None,
        art: None,
        expandable,
        date_added: None,
        hover_actions: GuiRowActionsFrame {
            actions: Vec::new(),
            toggle: false,
        },
    }
}

/// The open Music tree (design D7): artists over albums over tracks, every
/// expandable node open, so every fixture row paints.
fn fixture() -> (GuiListFrame, Vec<GuiRowKey>) {
    let mut rows: Vec<GuiListRowFrame> = Vec::new();
    let mut open: Vec<GuiRowKey> = Vec::new();
    for artist in 0..ARTISTS {
        let artist_key = format!("artist:{artist}");
        rows.push(row(artist_key.clone(), GuiRowRole::Root, 0, true));
        open.push(GuiRowKey::new(&artist_key));
        for album in 0..ALBUMS_PER_ARTIST {
            let album_key = format!("album:{artist}:{album}");
            rows.push(row(album_key.clone(), GuiRowRole::Branch, 1, true));
            open.push(GuiRowKey::new(&album_key));
            for track in 0..TRACKS_PER_ALBUM {
                let track_key = format!("track:{artist}:{album}:{track}");
                rows.push(row(track_key, GuiRowRole::Leaf, 2, false));
            }
        }
    }
    let frame = GuiListFrame {
        id: GuiListId::new(LIST),
        shape: GuiListShape::Tree,
        selected: None,
        header: Box::new(GuiListHeaderFrame {
            heading: GuiListHeadingFrame::Title("Music".to_owned()),
            sort: None,
            layout: None,
            columns: Vec::new(),
            choices: Vec::new(),
            filter: None,
            refresh: GuiListRefreshFrame::None,
            view_switch: None,
        }),
        rows: rows.into(),
        letters: None,
        notice: None,
        open_seed: None,
        reveal: None,
    };
    (frame, open)
}

/// The section the window paints: the fixture's one list and no Hero.
fn section(frame: GuiListFrame) -> GuiLibrarySection {
    GuiLibrarySection {
        list: frame,
        hero: None,
        tabs: Vec::new(),
        current_tab: None,
        home_active: false,
        summary: None,
        reveal_panel: 0,
        searchable_services: Vec::new(),
        search_reset_epoch: 0,
        find_clear_filter_id: 0,
        rail_pins: Vec::new(),
        opds: None,
    }
}

/// The pointer over the fixture's list.
fn pointer() -> PointerTarget {
    PointerTarget {
        zone: None,
        list: Some(PointerList::Neutral(GuiListId::new(LIST))),
        row: None,
    }
}

/// The window's list state, mounted once so its signals have a scope.
struct Mounted {
    /// Keeps the scope and its signals alive for the whole bench.
    _vdom: VirtualDom,
    states: ListStates,
    link: CoreLink,
    /// The receiving end of the core link, held so the channel stays open.
    _received: mpsc::Receiver<CoreInput>,
    id: GuiListId,
}

/// The props the one mounted scope takes: the core link's sender, the slot the
/// built state lands in, the fixture's list id, the nodes it opens, and the
/// fixture's painted layout, which the scope publishes once.
#[derive(Clone)]
struct MountProps {
    tx: mpsc::Sender<CoreInput>,
    captured: Rc<RefCell<Option<(ListStates, CoreLink)>>>,
    id: GuiListId,
    open: Vec<GuiRowKey>,
    layout: RowLayout,
}

/// The fixture rows laid out at the Music tree's heights: what the view would
/// publish for a tree whose painted rows are the frame's (every node open).
fn layout(frame: &GuiListFrame) -> RowLayout {
    let rows: Vec<ListRow<GuiRowKey, ()>> = frame
        .rows
        .iter()
        .map(|row| ListRow::from_frame(row.clone(), ()))
        .collect();
    RowLayout::new(&rows, HEIGHTS)
}

/// Mount one `VirtualDom`, build the list state and the core link inside it,
/// prime the list's slot, open every node, publish the painted layout once, and
/// extract the clones.
fn mounted(frame: &GuiListFrame, open: &[GuiRowKey]) -> Mounted {
    let (tx, rx) = mpsc::channel::<CoreInput>();
    let captured: Rc<RefCell<Option<(ListStates, CoreLink)>>> = Rc::new(RefCell::new(None));
    let props = MountProps {
        tx,
        captured: Rc::clone(&captured),
        id: frame.id.clone(),
        open: open.to_vec(),
        layout: layout(frame),
    };
    let id = frame.id.clone();
    let mut vdom = VirtualDom::new_with_props(
        |props: MountProps| {
            let states = use_hook(ListStates::new);
            let link = use_hook(move || CoreLink::new(props.tx));
            let _ = states.store(&props.id);
            states.update(&props.id, |state| state.open = props.open);
            states.publish_painted(
                &props.id,
                PaintedLayout {
                    layout: props.layout,
                    keys: None,
                    open: None,
                    parents: None,
                },
            );
            *props.captured.borrow_mut() = Some((states, link));
            rsx! {}
        },
        props,
    );
    vdom.rebuild_in_place();
    let (states, link) = captured
        .borrow_mut()
        .take()
        .expect("the mounted scope builds the list state");
    Mounted {
        _vdom: vdom,
        states,
        link,
        _received: rx,
        id,
    }
}

/// Time the Library list key route with a bare Down key over the open tree.
fn key_step(c: &mut Criterion) {
    let (frame, open) = fixture();
    let mounted = mounted(&frame, &open);
    let pointer = pointer();
    let section = section(frame);
    let down = dom("ArrowDown");
    c.bench_function("list_window/key_step_down_over_10k_tree", |b| {
        b.iter(|| {
            let outcome = route_library_list_key(
                &down,
                &pointer,
                Some(&section),
                &mounted.states,
                &mounted.link,
                false,
            );
            black_box(outcome);
        });
    });
}

/// The measurement fixture: the same painted rows, a selection near the end,
/// and a scroll offset that shows it.
struct Measure {
    mounted: Mounted,
    rows: Vec<ListRow<GuiRowKey, ()>>,
    layout: RowLayout,
    selected: GuiRowKey,
    /// The measured viewport, alternating by one pixel so the reveal path runs.
    width: f32,
    height: f32,
}

/// Build the measurement fixture and hold its viewport near the list's end.
fn measure_fixture() -> Measure {
    let (frame, open) = fixture();
    let mounted = mounted(&frame, &open);
    let rows: Vec<ListRow<GuiRowKey, ()>> = frame
        .rows
        .iter()
        .map(|row| ListRow::from_frame(row.clone(), ()))
        .collect();
    let total: f32 = rows.iter().map(|row| HEIGHTS.of(row)).sum();
    let laid = RowLayout::new(&rows, HEIGHTS);
    let last = rows
        .last()
        .map(|row| row.key.clone())
        .expect("the fixture paints rows");
    mounted
        .states
        .set_scroll(&mounted.id, total, total - VIEWPORT);
    Measure {
        mounted,
        rows,
        layout: laid,
        selected: last,
        width: VIEWPORT,
        height: VIEWPORT,
    }
}

/// Time a viewport measurement with a selection near the list's end, the
/// measured height alternating by one pixel so the reveal path runs.
fn measure(c: &mut Criterion) {
    let mut fixture = measure_fixture();
    c.bench_function("list_window/measure_selection_near_end", |b| {
        b.iter(|| {
            fixture.height = if fixture.height > VIEWPORT {
                VIEWPORT
            } else {
                VIEWPORT + 1.0
            };
            fixture.mounted.states.measure(
                &fixture.mounted.id,
                &fixture.rows,
                &fixture.layout,
                Some(&fixture.selected),
                fixture.width,
                fixture.height,
            );
        });
    });
}

criterion_group!(benches, key_step, measure);
criterion_main!(benches);
