//! Tests of the two dividers (D16): the saved widths, the UI-reset epoch, and
//! the one resolution the paint and the thresholds share. The store contracts
//! run over a headless document whose root built the store, so no test opens a
//! window or touches the real state dir (the recording saver stands in for
//! `mbv-config`'s file, whose own contract `mbv-config` tests).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use mbv_config::GuiPanelWidths;
use rstest::rstest;

use super::{
    DraggedWidths, LIBRARY_HERO_RANGE, PLAYLISTS_TREE_RANGE, PaneRange, PanelWidthsStore,
    WidthsSaver, clamp_hero_width, panel_widths,
};
use crate::bridge::frame::GuiPanelToggles;
use crate::window::arrangement::{GuiArrangement, library_arrangement};
use crate::window::layout::viewport_layout_size;

/// The core's toggles: the expanded panel with its queue painted.
fn expanded() -> GuiPanelToggles {
    GuiPanelToggles {
        collapsed: false,
        queue_folded: false,
        ui_reset_epoch: 0,
        user_play_epoch: 0,
        config: mbv_config::PanelConfig::default(),
    }
}

fn container(width: f32, height: f32) -> crate::bridge::layout::LayoutSize {
    crate::bridge::layout::LayoutSize { width, height }
}

fn dragged(queue: Option<f32>, hero: Option<f32>) -> DraggedWidths {
    DraggedWidths { queue, hero }
}

/// The recorded saves of a store's test sink.
type Recorded = Arc<Mutex<Vec<GuiPanelWidths>>>;

/// A saver that records every write, standing in for `mbv-config`'s file.
fn recording_sink(saves: &Recorded) -> WidthsSaver {
    let saves = Arc::clone(saves);
    Arc::new(move |widths: &GuiPanelWidths| {
        saves.lock().expect("the test sink lives").push(*widths);
    })
}

/// The handles a store test drives: the document keeps the store's signals
/// alive, the handle reaches the store, and the sink records every save.
struct Fixture {
    doc: DioxusDocument,
    store: PanelWidthsStore,
    saves: Recorded,
}

#[derive(Clone)]
struct StoreProps {
    saved: GuiPanelWidths,
    handle: Rc<RefCell<Option<PanelWidthsStore>>>,
    saves: Recorded,
}

fn store_app(props: StoreProps) -> Element {
    let StoreProps {
        saved,
        handle,
        saves,
    } = props;
    let store = use_hook(move || PanelWidthsStore::new(saved, recording_sink(&saves)));
    handle.borrow_mut().replace(store);
    rsx! {}
}

/// A document whose root built the store over the recording saver.
fn built_store(saved: GuiPanelWidths) -> Fixture {
    let recorded: Recorded = Arc::new(Mutex::new(Vec::new()));
    let handle = Rc::new(RefCell::new(None));
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            store_app,
            StoreProps {
                saved,
                handle: Rc::clone(&handle),
                saves: Arc::clone(&recorded),
            },
        ),
        DocumentConfig::default(),
    );
    doc.initial_build();
    let store = handle
        .borrow()
        .clone()
        .expect("the root handed the store over");
    Fixture {
        doc,
        store,
        saves: recorded,
    }
}

impl Fixture {
    /// The saves the store wrote, in order.
    fn saved(&self) -> Vec<GuiPanelWidths> {
        self.saves.lock().expect("the test sink lives").clone()
    }
}

/// Contract 7 (the sticky widths): a drag is saved — the sink records the
/// clamped width — and a relaunch reads it back.
#[test]
fn a_dragged_width_is_saved_and_read_back_on_the_next_start() {
    let mut fixture = built_store(GuiPanelWidths::default());
    let mut store = fixture.store.clone();
    let _doc = &mut fixture.doc;

    store.drag_hero_width(420.0, 1400.0, LIBRARY_HERO_RANGE);

    assert_eq!(
        fixture.saved(),
        vec![GuiPanelWidths {
            queue: None,
            hero: Some(420),
            full_view: None,
        }]
    );
    // The next start reads the saved widths back (D14).
    let mut next_start = built_store(GuiPanelWidths {
        queue: None,
        hero: Some(420),
        full_view: None,
    });
    let _doc = &mut next_start.doc;
    assert_eq!(next_start.store.dragged().hero, Some(420.0));
}

/// Contract 9 (the `gui-settings-screen` reset): a new `uiResetEpoch` — the
/// core's Reset UI State — resets both widths and writes the defaults, the
/// first value only seeds the epoch, and a frame carrying the same epoch
/// resets nothing.
#[test]
fn a_new_ui_reset_epoch_resets_both_widths() {
    let mut fixture = built_store(GuiPanelWidths::default());
    let mut store = fixture.store.clone();
    let _doc = &mut fixture.doc;

    assert!(
        !store.note_ui_reset_epoch(11),
        "the first value only seeds it"
    );
    store.drag_queue_width(500.0, 1600.0);
    store.drag_hero_width(500.0, 1200.0, LIBRARY_HERO_RANGE);
    store.drag_full_view_width(960.0);
    assert_eq!(fixture.saved().last().and_then(|w| w.full_view), Some(960));

    assert!(store.note_ui_reset_epoch(12));
    assert_eq!(store.dragged(), DraggedWidths::default());
    assert_eq!(store.full_view(), None);
    assert_eq!(fixture.saved().last(), Some(&GuiPanelWidths::default()));

    // A frame carrying the same epoch resets nothing.
    store.drag_queue_width(500.0, 1600.0);
    assert!(!store.note_ui_reset_epoch(12));
    assert_eq!(store.dragged().queue, Some(500.0));
}

/// Design D8: a pinned Queue drag clamps to the Queue panel's
/// 400..800 px with no container room, so a pinned Queue view is not capped at
/// the 400 px a docked drag keeps.
#[rstest]
#[case::below_the_canvas_width(300.0, 400.0)]
#[case::inside_the_range(640.0, 640.0)]
#[case::above_the_cap(1000.0, 800.0)]
fn a_pinned_queue_drag_clamps_to_the_queue_panel_range(
    #[case] dragged_width: f32,
    #[case] expected: f32,
) {
    let fixture = built_store(GuiPanelWidths::default());
    let mut store = fixture.store.clone();

    store.drag_pinned_queue_width(dragged_width);

    assert_eq!(store.dragged().queue, Some(expected));
}

/// Design D2, and the Hero divider's two consumers (user request 2026-12-15):
/// a drag width is held between the ends of the range its pane names — the Wide
/// Hero pane's 368 px default and minimum up to its 568 px cap, the Playlists
/// tree column's 220..368 px — and never past the room the list column keeps at
/// its 320 px minimum beside the 52 px right-edge Navigation rail (design D6 of
/// `gui-library-navigation-sidebar`), so a drag squeezes no pane away, Playlists
/// keeps its range, and the list keeps its own at the Wide minimum.
#[rstest]
#[case::the_hero_pane_below_its_minimum(LIBRARY_HERO_RANGE, 300.0, 1200.0, 368.0)]
#[case::the_hero_pane_inside_its_range(LIBRARY_HERO_RANGE, 420.0, 1200.0, 420.0)]
#[case::the_hero_pane_above_its_cap(LIBRARY_HERO_RANGE, 600.0, 1600.0, 568.0)]
#[case::the_hero_pane_past_the_lists_room(LIBRARY_HERO_RANGE, 568.0, 900.0, 528.0)]
#[case::the_hero_pane_caps_at_the_wide_minimum(LIBRARY_HERO_RANGE, 568.0, 880.0, 508.0)]
#[case::the_hero_pane_in_a_narrow_column(LIBRARY_HERO_RANGE, 568.0, 600.0, 368.0)]
#[case::the_playlists_tree_below_its_minimum(PLAYLISTS_TREE_RANGE, 100.0, 1000.0, 220.0)]
#[case::the_playlists_tree_above_its_cap(PLAYLISTS_TREE_RANGE, 600.0, 1400.0, 368.0)]
#[case::the_playlists_tree_at_the_wide_minimum(PLAYLISTS_TREE_RANGE, 368.0, 880.0, 368.0)]
fn a_hero_drag_clamps_to_the_pane_range(
    #[case] range: PaneRange,
    #[case] dragged_width: f32,
    #[case] library_column: f32,
    #[case] expected: f32,
) {
    assert_eq!(
        clamp_hero_width(dragged_width, library_column, range),
        expected
    );
}

/// Contract 10 (the live resize jerk of `e978b31aa`, D9): the size the launch
/// copy routes at a resize is the size the container measures — the physical
/// surface over its scale factor — so the arrangement and the painted widths
/// picked from it are the ones a measured container of that size gives. The
/// cases cross each threshold: the Mini maximum, the Wide minimum width, and
/// the Wide minimum height.
#[rstest]
#[case::mini(1600, 1200, 2.0, 800.0, 600.0, GuiArrangement::Mini)]
#[case::narrow_at_the_mini_maximum(1760, 1200, 2.0, 880.0, 600.0, GuiArrangement::Narrow)]
#[case::wide(2560, 1600, 2.0, 1280.0, 800.0, GuiArrangement::Wide)]
#[case::wide_height_one_under(2560, 1198, 2.0, 1280.0, 599.0, GuiArrangement::Narrow)]
#[case::wide_on_a_fractional_scale(2880, 1800, 1.5, 1920.0, 1200.0, GuiArrangement::Wide)]
fn the_size_a_resize_routes_is_the_size_the_container_measures(
    #[case] physical_width: u32,
    #[case] physical_height: u32,
    #[case] scale: f32,
    #[case] measured_width: f32,
    #[case] measured_height: f32,
    #[case] expected: GuiArrangement,
) {
    let routed = viewport_layout_size(&Viewport::new(
        physical_width,
        physical_height,
        scale,
        ColorScheme::Light,
    ));
    let measured = container(measured_width, measured_height);
    let toggles = expanded();

    // The routed size is the container's, to the pixel.
    assert_eq!(routed, measured);
    // One derivation: either source paints and classifies the same columns.
    assert_eq!(
        panel_widths(routed, &toggles, &dragged(None, None)),
        panel_widths(measured, &toggles, &dragged(None, None))
    );
    let widths = panel_widths(measured, &toggles, &dragged(None, None));
    assert_eq!(library_arrangement(measured, widths.queue), expected);
}
