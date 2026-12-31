//! The scroll shell's scroll mirror and pick reveal in a headless document: the
//! hooks the shell mounts (the mounted handle, the scroller's measured resize,
//! the mirror, the pick reveal) driven through Blitz's own poll and layout
//! passes. No window opens, and nothing reaches the core.

use std::cell::RefCell;
use std::rc::Rc;

use blitz_dom::Document as _;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};

use super::reveal::{measured_height_resize, use_pick_reveal};
use super::use_scroll_mirror;
use crate::window::components::list::viewport::scroll::ListScroll;
use crate::window::components::list_drag::resolve::ListBox;

/// The offset the list's scroll store holds when the scroller mounts.
const HELD_OFFSET: f32 = 300.0;

/// Poll and layout passes enough for the mount, the first layout, and the
/// effects and tasks they wake to settle.
const PASSES: usize = 6;

/// A scroller 100 px high over 1000 px of content, wired as the shell wires
/// its scroller, whose list's scroll store holds [`HELD_OFFSET`].
fn mirror_host() -> Element {
    let mut mounted: Signal<Option<Event<MountedData>>> = use_signal(|| None);
    let viewport = use_signal(ListBox::default);
    let laid_out = use_signal(|| 0_u64);
    let resize = measured_height_resize(
        mounted,
        viewport,
        Callback::new(|_: (f32, f32)| {}),
        laid_out,
    );
    use_scroll_mirror(mounted, HELD_OFFSET, laid_out());
    rsx! {
        div {
            "data-scroller": "",
            style: "height: 100px; overflow-y: auto;",
            onmounted: move |event: Event<MountedData>| mounted.set(Some(event)),
            onresize: resize,
            div { style: "height: 1000px;" }
        }
    }
}

/// The host's document after the mount and its first layouts: each pass runs
/// the vdom's queued work before it lays out, as the window's frame loop does.
fn settled() -> DioxusDocument {
    let config = DocumentConfig {
        viewport: Some(Viewport::new(400, 400, 1.0, ColorScheme::Light)),
        ..DocumentConfig::default()
    };
    let mut doc = DioxusDocument::new(VirtualDom::new(mirror_host), config);
    doc.initial_build();
    for _ in 0..PASSES {
        doc.poll(None);
        doc.resolve_and_settle(0.0, None);
    }
    doc
}

/// The scroller's native scroll offset.
fn scroller_offset(doc: &DioxusDocument) -> f64 {
    let dom = doc.inner();
    let scroller = dom
        .query_selector("[data-scroller]")
        .expect("the selector is valid")
        .expect("the scroller is in the document");
    dom.get_node(scroller)
        .expect("the scroller node exists")
        .scroll_offset()
        .y
}

/// Regression (Settings -> Back left the Home and Queue lists blank at the
/// top until a wheel tick): a list that mounts again takes the offset its
/// scroll store held. The mount's mirror write lands before the scroller's
/// first layout, so Blitz clamps it to 0; the mirror must write it again once
/// the scroller has its box.
#[test]
fn a_remounted_scroller_takes_the_held_offset() {
    let doc = settled();
    assert_eq!(scroller_offset(&doc), f64::from(HELD_OFFSET));
}

/// The painted height of the reveal case's list: ten rows of [`ROW_HEIGHT`].
const MOVIES_TOTAL: f32 = 10.0 * ROW_HEIGHT;

/// The height every row of the reveal case's list paints at.
const ROW_HEIGHT: f32 = 44.0;

/// The picked Movies row's span once the window paints it: four rows down.
const PICK_SPAN: (f32, f32) = (4.0 * ROW_HEIGHT, ROW_HEIGHT);

/// The picked row's key: the one Movies row the case picks, whose letter group
/// the case's `toggling` signal opens and closes.
const PICKED: u32 = 7;

/// What a reveal case's list paints as its pick: the picked row's key, and the
/// row's span while the window paints that row.
type PaintedPick = Option<(u32, Option<(f32, f32)>)>;

/// A second row key, representing another expandable row clicked while
/// [`PICKED`] is still selected.
const OTHER: u32 = 8;

/// The signal handles a reveal case drives: the list's scroll store, the pick
/// the window paints, the row a pointer last pressed, and whether a row of the
/// list carries an open or close mark.
#[derive(Clone, Copy)]
struct RevealCase {
    store: Signal<ListScroll>,
    pick: Signal<PaintedPick>,
    pressed: Signal<Option<u32>>,
    toggling: Signal<bool>,
}

/// The case's component: the pick reveal over a list 100 px high.
fn reveal_host(out: Rc<RefCell<Option<RevealCase>>>) -> Element {
    let store = use_signal(|| ListScroll {
        scroll_top: 0.0,
        viewport_height: 100.0,
        viewport_width: 400.0,
    });
    let pick: Signal<PaintedPick> = use_signal(|| None);
    let toggling = use_signal(|| false);
    let pressed = use_signal(|| None::<u32>);
    out.borrow_mut().replace(RevealCase {
        store,
        pick,
        pressed,
        toggling,
    });
    drop(out);
    use_pick_reveal(
        store,
        ("movies".to_owned(), MOVIES_TOTAL),
        pick(),
        true,
        pressed,
        false,
        toggling(),
    );
    rsx! {}
}

/// Poll and lay out enough passes for the reveal's effect to run.
fn settle(doc: &mut DioxusDocument) {
    for _ in 0..PASSES {
        doc.poll(None);
        doc.resolve_and_settle(0.0, None);
    }
}

/// The reveal case's document, settled with no pick.
fn revealed() -> (DioxusDocument, RevealCase) {
    let out: Rc<RefCell<Option<RevealCase>>> = Rc::new(RefCell::new(None));
    let config = DocumentConfig {
        viewport: Some(Viewport::new(400, 400, 1.0, ColorScheme::Light)),
        ..DocumentConfig::default()
    };
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(reveal_host, Rc::clone(&out)),
        config,
    );
    doc.initial_build();
    settle(&mut doc);
    let case = out
        .borrow_mut()
        .take()
        .expect("the reveal host hands its handles out");
    (doc, case)
}

/// Write `change` into the case's signals from inside the vdom's runtime, then
/// render and settle the effect over them.
fn step(doc: &mut DioxusDocument, case: RevealCase, change: impl FnOnce(RevealCase) + 'static) {
    doc.vdom.in_runtime(move || change(case));
    settle(doc);
}

/// The offset the case's scroll store holds.
fn offset(doc: &DioxusDocument, case: RevealCase) -> f32 {
    doc.vdom.in_runtime(move || case.store.peek().scroll_top)
}

/// Regression (live testing: a Movies letter group holding the picked movie,
/// clicked at the top of the scrollbar): a pick the tree hides — its group is
/// closed, so the window paints no such row — is still the pick. Opening the
/// group paints the row in under the accordion's anchor, and the reveal must
/// not read that as a navigation and yank the list into the group.
#[test]
fn a_toggle_that_paints_the_picked_row_in_keeps_the_offset() {
    let (mut doc, case) = revealed();
    step(&mut doc, case, |mut case| {
        case.pick.set(Some((PICKED, None)));
    });
    assert_eq!(
        offset(&doc, case),
        0.0,
        "a pick the tree hides scrolled the list"
    );

    step(&mut doc, case, |mut case| {
        case.toggling.set(true);
        case.pick.set(Some((PICKED, Some(PICK_SPAN))));
    });
    assert_eq!(
        offset(&doc, case),
        0.0,
        "the group's own open scrolled the list to its picked row"
    );

    step(&mut doc, case, |mut case| case.toggling.set(false));
    assert_eq!(
        offset(&doc, case),
        0.0,
        "the retired toggle let the reveal scroll again"
    );
}

/// Regression (live testing: expanding a tree row by clicking jumped the list
/// so the clicked row moved much higher): clicking row A records A as pressed
/// while it is the pick; clicking another expandable row B overwrites `pressed`
/// with B before the core updates `frame.selected` (or permanently when B is a
/// collection band). The reveal must remember A as user-owned and must never
/// jump to A while B toggles or after the toggle retires.
#[test]
fn clicking_another_row_to_toggle_keeps_the_offset() {
    let (mut doc, case) = revealed();
    step(&mut doc, case, |mut case| {
        case.pressed.set(Some(PICKED));
        case.pick.set(Some((PICKED, Some(PICK_SPAN))));
    });
    assert_eq!(
        offset(&doc, case),
        0.0,
        "pressing the picked row scrolled the list"
    );

    step(&mut doc, case, |mut case| {
        case.pressed.set(Some(OTHER));
        case.toggling.set(true);
    });
    assert_eq!(
        offset(&doc, case),
        0.0,
        "clicking another row to toggle jumped the list to the previously pressed pick"
    );

    step(&mut doc, case, |mut case| case.toggling.set(false));
    assert_eq!(
        offset(&doc, case),
        0.0,
        "retiring the toggle jumped the list to the previously pressed pick"
    );
}

/// Contract (design D7): a pick whose row lands after it — the page of Search
/// results the row is on — still scrolls the list to the row, so the reveal
/// waits for the row rather than for the next pick.
#[test]
fn a_pick_whose_row_lands_after_it_reveals() {
    let (mut doc, case) = revealed();
    step(&mut doc, case, |mut case| {
        case.pick.set(Some((PICKED, None)));
    });
    assert_eq!(offset(&doc, case), 0.0);

    step(&mut doc, case, |mut case| {
        case.pick.set(Some((PICKED, Some(PICK_SPAN))));
    });

    assert_eq!(
        offset(&doc, case),
        PICK_SPAN.0,
        "the landed pick was not revealed"
    );
}
