//! The Search control's contracts (user request 2026-11-19, expanded inline by
//! user request 2026-11-30): the icon paints at rest, the field paints inline
//! while the expansion holds, the field's mount and focus facts follow the
//! expansion, and focus armed before the mount reaches the field's DOM focus.
//! The expansion's own writes are the store's (`window/library/search/tests.rs`,
//! `window/library/state/tests.rs`); these tests own what the control paints on
//! them. The results paint through LIBRARY LIST (`gui-component-architecture`
//! task 6.4c), so the rows, their fill, and the notices are that level's
//! contracts. No test opens a window, sleeps, or reaches the core.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, mpsc};

use blitz_dom::Document as _;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};

use super::LibrarySearchControl;
use crate::core_thread::CoreInput;
use crate::window::channel::CoreLink;
use crate::window::clock::{Clock, RecordingClock};
use crate::window::library::state::LibraryState;
use crate::window::list_states::ListStates;
use crate::window::sections::Sections;

/// The context handles the root hands the test: the Library store and the
/// conditional-mount toggle the unmount test drives.
type FixtureHandles = (LibraryState, Signal<bool>);

/// The harness's props: the mock core sender and the handle the test reads the
/// store through.
#[derive(Clone)]
struct FixtureProps {
    sender: mpsc::Sender<CoreInput>,
    handle: Rc<RefCell<Option<FixtureHandles>>>,
}

/// The root: provides the Library store over the mock core link and paints the
/// control, as the top bar composes it.
fn control_app(props: FixtureProps) -> Element {
    let FixtureProps { sender, handle } = props;
    let clock: Arc<dyn Clock> = Arc::new(RecordingClock::new());
    // The two contexts the mounted list level reads: the window's list state,
    // and the core link a list act goes through. The tests hold no act's
    // command; the field's own sends are the state layer's contracts
    // (`window/library/search/tests.rs`).
    let lists = use_hook(ListStates::new);
    provide_context(lists);
    let list_sender = sender.clone();
    provide_context(CoreLink::new(list_sender));
    let state = use_hook(move || {
        // The playhead position the Search state reads: none — the tests hold
        // it at 0.
        let playhead_position = Memo::new(|| 0.0);
        LibraryState::new(
            Sections::new(),
            CoreLink::new(sender),
            playhead_position,
            Arc::clone(&clock),
        )
    });
    provide_context(state.clone());
    let show = use_signal(|| true);
    handle.borrow_mut().replace((state, show));
    if show.cloned() {
        rsx! {
            LibrarySearchControl {}
        }
    } else {
        rsx! {}
    }
}

struct Fixture {
    doc: DioxusDocument,
    state: LibraryState,
    show: Signal<bool>,
    /// The mock core channel's receiver, held so the link's sends land.
    _receiver: mpsc::Receiver<CoreInput>,
}

impl Fixture {
    /// Poll the document until the effects have run and their re-renders
    /// landed (a fixed poll count with a tripwire: never an unbounded wait).
    fn poll_until_idle(&mut self) {
        for _ in 0..8 {
            if !self.doc.poll(None) {
                return;
            }
        }
        panic!("document did not become idle");
    }

    /// Run `f` inside the virtual dom's runtime, so the signal writes mark
    /// their subscribers.
    fn in_runtime(&mut self, f: impl FnOnce() + 'static) {
        self.doc.vdom.in_runtime(f);
        self.poll_until_idle();
    }

    /// Whether the selector names a node in the painted tree.
    fn presents(&self, selector: &str) -> bool {
        matches!(self.doc.inner().query_selector(selector), Ok(Some(_)))
    }
}

/// Build the document over the control and let its first render and effects
/// land. The control starts collapsed: the store holds no expansion.
fn built() -> Fixture {
    let (sender, receiver) = mpsc::channel::<CoreInput>();
    let handle = Rc::new(RefCell::new(None));
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            control_app,
            FixtureProps {
                sender,
                handle: Rc::clone(&handle),
            },
        ),
        DocumentConfig {
            viewport: Some(Viewport::new(1200, 900, 1.0, ColorScheme::Light)),
            ua_stylesheets: vec![
                blitz_dom::UserAgentStylesheet::default_sheet(),
                // The utilities the control tree sizes its boxes with, as the
                // status bar's harness carried them.
                blitz_dom::UserAgentStylesheet::parse(concat!(
                    ".w-full { width: 100%; }",
                    ".flex { display: flex; }",
                    ".flex-col { flex-direction: column; }",
                    ".flex-none { flex: none; }",
                    ".items-center { align-items: center; }",
                    ".justify-center { justify-content: center; }",
                    ".min-w-0 { min-width: 0; }",
                    ".overflow-hidden { overflow: hidden; }",
                    ".relative { position: relative; }",
                    ".absolute { position: absolute; }",
                    ".z-20 { z-index: 20; }",
                )),
            ],
            ..DocumentConfig::default()
        },
    );
    doc.initial_build();
    let (state, show) = handle
        .borrow_mut()
        .take()
        .expect("the root handed the store over");
    let mut fixture = Fixture {
        doc,
        state,
        show,
        _receiver: receiver,
    };
    fixture.poll_until_idle();
    fixture
}

/// Contract (user request 2026-11-30): at rest the control paints the Search
/// icon and no field, and the field is not mounted.
#[test]
fn the_icon_paints_at_rest_with_no_field() {
    let fixture = built();

    assert!(
        fixture.presents("[data-library-search-control]"),
        "the icon paints"
    );
    assert!(
        !fixture.presents("[data-library-search-input]"),
        "no field paints"
    );
    assert!(
        !fixture.state.search.peek().mounted,
        "the field is not mounted"
    );
}

/// Contract (user request 2026-11-30): the expansion paints the field inline in
/// the bar in place of the icon, and mounts it.
#[test]
fn the_expansion_paints_the_field_inline_and_mounts_it() {
    let mut fixture = built();

    let state = fixture.state.clone();
    fixture.in_runtime(move || state.expand_search());

    assert!(
        fixture.presents("[data-library-search-input]"),
        "the field paints"
    );
    assert!(
        !fixture.presents("[data-library-search-control]"),
        "the icon gives way to the field"
    );
    assert!(fixture.state.search.peek().mounted, "the field mounts");
}

/// Contract (user request 2026-11-30): focus armed before the field mounts lands
/// in the field's DOM focus once it paints, so the icon's press and `Ctrl+K`
/// reach the keyboard on the same frame they expand the control.
#[test]
fn focus_armed_with_the_expansion_lands_in_the_field() {
    let mut fixture = built();

    let state = fixture.state.clone();
    fixture.in_runtime(move || {
        state.expand_search();
        state.focus_search_field();
    });

    let dom = fixture.doc.inner();
    let focused = dom.get_focussed_node_id();
    let input = dom
        .query_selector("[data-library-search-input]")
        .expect("the selector is valid");
    assert_eq!(focused, input, "the field holds the DOM focus");
}

/// Contract (user request 2026-11-30): a collapse back to the icon removes the
/// field and retracts its mount and focus facts, so no keyboard stays armed on
/// an element nothing paints.
#[test]
fn collapsing_removes_the_field_and_retracts_its_facts() {
    let mut fixture = built();

    let state = fixture.state.clone();
    fixture.in_runtime(move || {
        state.expand_search();
        state.focus_search_field();
    });
    let state = fixture.state.clone();
    fixture.in_runtime(move || state.collapse_search());

    assert!(
        !fixture.presents("[data-library-search-input]"),
        "the field leaves the bar"
    );
    assert!(
        fixture.presents("[data-library-search-control]"),
        "the icon paints again"
    );
    let held = fixture.state.search.peek().clone();
    assert!(!held.mounted, "the field unmounts");
    assert!(!held.focused, "the focus fact retracts");
}

/// Contract (the moved contract): unmounting the control retracts the mount and
/// focus facts, so an arrangement change never leaves the keyboard armed on a
/// field whose element nothing paints.
#[test]
fn unmounting_the_control_retracts_the_mount_and_focus_facts() {
    let mut fixture = built();

    let state = fixture.state.clone();
    fixture.in_runtime(move || {
        state.expand_search();
        state.focus_search_field();
    });
    assert!(fixture.state.search.peek().focused);

    let mut show = fixture.show;
    fixture.in_runtime(move || show.set(false));

    let held = fixture.state.search.peek().clone();
    assert!(!held.mounted);
    assert!(!held.focused);
}
