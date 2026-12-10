//! Headless test of the playing mark's paint (change
//! `artist-page-album-sections` design D9): a playing row's mark paints the
//! heights of the step the window's phase holds, and the rest shape while
//! playback is paused. The clock records and the timers arrive as the root's
//! drain would forward them, so no test sleeps and no window opens.
//!
//! The fixture mounts the level with a `MarkPhase` beside the playhead's
//! anchor; the rest of the table's fixture is the parent module's.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use blitz_dom::Document as _;
use blitz_dom::UserAgentStylesheet;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};

use super::{FIXTURE_CSS, playing_body};
use crate::bridge::frame::list::GuiListFrame;
use crate::bridge::frame::playback::GuiPlayhead;
use crate::bridge::intent::GuiListIntent;
use crate::window::clock::{Clock, FiredTimers, RecordingClock};
use crate::window::components::gesture::DragGesture;
use crate::window::components::list::WorkspaceView;
use crate::window::components::list::workspace::WorkspaceLook;
use crate::window::components::list_drag::ListDragSession;
use crate::window::list_states::ListStates;
use crate::window::playhead::mark::{MarkPhase, use_step_rule};
use crate::window::test_fixture::poll_until_idle;

/// The mark's rest shape: the three bar heights the mark painted before the
/// steps existed.
const REST: [&str; 3] = ["16.8", "24", "12"];

/// The shape one step in: the same three heights, one place round.
const ONE_STEP: [&str; 3] = ["24", "12", "16.8"];

/// The handles the root hands the test: the phase, the playhead's anchor, and
/// the timers the root's drain would forward.
type MarkHandles = (MarkPhase, Signal<Option<GuiPlayhead>>, FiredTimers);

/// The mounted table's props: the body frame it paints, the recording clock,
/// and the handle the root fills.
#[derive(Clone)]
struct MarkTableProps {
    frame: GuiListFrame,
    clock: Arc<RecordingClock>,
    mark: Rc<RefCell<Option<MarkHandles>>>,
}

/// The mounted table: the contexts a Workspace table reads, the mark's phase
/// beside them, and the Tracklist look.
fn mark_table_app(props: MarkTableProps) -> Element {
    let MarkTableProps { frame, clock, mark } = props;
    let states = use_hook(ListStates::new);
    provide_context(states.clone());
    let gesture = use_hook(DragGesture::new);
    provide_context(gesture);
    let table_clock: Arc<dyn Clock> = Arc::clone(&clock) as Arc<dyn Clock>;
    let session = use_hook(|| ListDragSession::new(Some(gesture), Arc::clone(&table_clock)));
    provide_context(session.clone());
    let anchor: Signal<Option<GuiPlayhead>> = use_signal(|| None);
    let fired = use_hook(FiredTimers::new);
    provide_context(fired);
    let phase = use_hook(|| MarkPhase::new(Arc::clone(&table_clock), anchor));
    provide_context(phase.clone());
    use_step_rule(phase.clone());
    mark.borrow_mut().replace((phase, anchor, fired));
    let send = use_callback(|_intent: GuiListIntent| {});
    rsx! {
        WorkspaceView { frame, send, look: WorkspaceLook::Tracklist }
    }
}

/// A mounted Workspace table with the mark's phase, over a laid-out headless
/// document.
struct MarkTable {
    doc: DioxusDocument,
    clock: Arc<RecordingClock>,
    phase: MarkPhase,
    anchor: Signal<Option<GuiPlayhead>>,
    fired: FiredTimers,
}

/// The mounted table, laid out.
fn mark_table(frame: GuiListFrame) -> MarkTable {
    let clock = Arc::new(RecordingClock::new());
    let mark = Rc::new(RefCell::new(None));
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            mark_table_app,
            MarkTableProps {
                frame,
                clock: Arc::clone(&clock),
                mark: Rc::clone(&mark),
            },
        ),
        DocumentConfig {
            viewport: Some(Viewport::new(600, 600, 1.0, ColorScheme::Light)),
            ua_stylesheets: vec![
                UserAgentStylesheet::default_sheet(),
                UserAgentStylesheet::parse(FIXTURE_CSS),
            ],
            ..DocumentConfig::default()
        },
    );
    doc.initial_build();
    doc.inner.borrow_mut().resolve(0.0);
    poll_until_idle(&mut doc);
    let (phase, anchor, fired) = mark
        .borrow_mut()
        .take()
        .expect("the table handed its mark over");
    MarkTable {
        doc,
        clock,
        phase,
        anchor,
        fired,
    }
}

impl MarkTable {
    /// Let the pending renders and effects land.
    fn settle(&mut self) {
        poll_until_idle(&mut self.doc);
        self.doc.inner.borrow_mut().resolve(0.0);
    }

    /// Stamp the playhead's anchor, as the playhead's stamp does, and let the
    /// rule and the paint follow.
    fn stamp(&mut self, anchor: GuiPlayhead) {
        let mut signal = self.anchor;
        self.doc.vdom.in_runtime(move || signal.set(Some(anchor)));
        self.settle();
    }

    /// Fire the armed timers into the phase, as the root's drain forwards them.
    fn fire_step(&mut self) {
        let ids = self
            .clock
            .fire_due(Instant::now() + Duration::from_secs(3600));
        let mut fired = self.fired;
        let mut phase = self.phase.clone();
        self.doc.vdom.in_runtime(move || {
            for id in ids {
                fired.push(id);
            }
            phase.on_fired(&mut fired);
        });
        self.settle();
    }

    /// The playing row's three bar heights, in paint order.
    fn heights(&self) -> Vec<String> {
        let dom = self.doc.inner();
        let ids: Vec<_> = dom
            .query_selector_all("[data-list-playing] [data-list-number] .playing-bars rect")
            .expect("the selector is valid")
            .into_iter()
            .collect();
        ids.into_iter()
            .filter_map(|id| dom.get_node(id))
            .filter_map(|node| node.attr("height".into()).map(str::to_owned))
            .collect()
    }
}

/// An anchor playing an item in slot 7.
fn playing() -> GuiPlayhead {
    GuiPlayhead {
        active: true,
        active_slot: Some(7),
        position_ticks: 0,
        runtime_ticks: 10_000_000,
        paused: false,
    }
}

/// Contract (change `artist-page-album-sections` design D9): the playing row's
/// mark paints the heights of the current step and the rest shape while paused.
#[test]
fn the_playing_rows_mark_paints_the_current_step_and_the_rest_shape_while_paused() {
    let mut table = mark_table(playing_body());

    table.stamp(playing());
    assert_eq!(
        table.heights(),
        REST,
        "the playing mark left the rest shape"
    );

    table.fire_step();
    assert_eq!(table.heights(), ONE_STEP, "the mark painted no step shape");

    table.stamp(GuiPlayhead {
        paused: true,
        ..playing()
    });
    assert_eq!(table.heights(), REST, "a paused mark kept its step");
}
