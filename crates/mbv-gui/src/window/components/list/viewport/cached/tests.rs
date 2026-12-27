//! Headless tests of LIST BASE's row cache (design D3, D11): the rows are built
//! once per revision of the level's data, so a scroll — which re-renders the
//! level's view — paints the rows it already built. The build is a counter the
//! test reads, and the re-renders come from a signal the root writes, so no test
//! opens a window or waits.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use blitz_dom::Document as _;
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};

use crate::bridge::frame::list::{
    GuiListRowFrame, GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey, GuiRowRole,
};
use crate::window::components::list::ListRow;
use crate::window::components::list::viewport::RowHeights;
use crate::window::components::list::viewport::cached::use_list_rows;

/// The height every row of the fixture list paints at.
const ROW_HEIGHT: f32 = 20.0;

/// One fixture row, titled with its key.
fn row(key: &str) -> ListRow<GuiRowKey, ()> {
    ListRow::from_frame(
        GuiListRowFrame {
            key: GuiRowKey::new(key),
            role: GuiRowRole::Root,
            depth: 0,
            cells: GuiRowCellsFrame {
                number: None,
                title: key.to_owned(),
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
            expandable: false,
            letter_group: false,
            date_added: None,
            hover_actions: GuiRowActionsFrame {
                actions: Vec::new(),
                toggle: false,
            },
        },
        (),
    )
}

/// The root's props: the level's data the rows are built from travels out
/// through the handle, so the test drives the revisions.
#[derive(Clone)]
struct CacheProps {
    /// The root's dependency signal, handed to the test.
    deps: Rc<RefCell<Option<Signal<u32>>>>,
    /// How many times the rows were built.
    builds: Rc<Cell<usize>>,
    /// How many times the root rendered.
    renders: Rc<Cell<usize>>,
    /// Whether the root has forced its one re-render.
    rerendered: Rc<Cell<bool>>,
}

fn cache_app(props: CacheProps) -> Element {
    let CacheProps {
        deps,
        builds,
        renders,
        rerendered,
    } = props;
    renders.set(renders.get() + 1);
    let revision = use_signal(|| 0u32);
    deps.borrow_mut().replace(revision);
    let mut tick = use_signal(|| 0u32);
    // One re-render with the same dependencies: the scroll tick a view sees.
    let bumped = Rc::clone(&rerendered);
    use_effect(move || {
        if bumped.replace(true) {
            return;
        }
        tick.set(1);
    });
    let _tick = tick.read();
    let revision_value = *revision.read();
    let rows = use_list_rows(
        revision_value,
        RowHeights::uniform(ROW_HEIGHT),
        None,
        || {
            builds.set(builds.get() + 1);
            vec![row("row:0"), row("row:1")]
        },
    );
    rsx! {
        div { "{rows.rows.len()}" }
    }
}

/// The document over [`cache_app`], and the handles the test drives.
struct Fixture {
    doc: DioxusDocument,
    deps: Signal<u32>,
    builds: Rc<Cell<usize>>,
    renders: Rc<Cell<usize>>,
}

fn built_cache() -> Fixture {
    let handle: Rc<RefCell<Option<Signal<u32>>>> = Rc::new(RefCell::new(None));
    let builds = Rc::new(Cell::new(0));
    let renders = Rc::new(Cell::new(0));
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            cache_app,
            CacheProps {
                deps: Rc::clone(&handle),
                builds: Rc::clone(&builds),
                renders: Rc::clone(&renders),
                rerendered: Rc::new(Cell::new(false)),
            },
        ),
        DocumentConfig::default(),
    );
    doc.initial_build();
    poll_until_idle(&mut doc);
    let deps = handle
        .borrow()
        .expect("the root handed its dependency signal over");
    Fixture {
        doc,
        deps,
        builds,
        renders,
    }
}

/// Poll the document until its effects have run and their re-renders landed.
fn poll_until_idle(doc: &mut DioxusDocument) {
    for _ in 0..8 {
        if !doc.poll(None) {
            return;
        }
    }
    panic!("document did not become idle");
}

/// The cache's one contract (design D3, D11): the rows are built once per
/// revision of the level's data, so a re-render that leaves the dependencies
/// alone builds nothing, and a new revision builds once more.
#[test]
fn the_rows_are_built_once_per_revision() {
    let mut fixture = built_cache();
    assert_eq!(fixture.builds.get(), 1, "the first render builds the rows");

    poll_until_idle(&mut fixture.doc);
    assert!(fixture.renders.get() > 1, "the view rendered again");
    assert_eq!(
        fixture.builds.get(),
        1,
        "the same dependencies build no second time"
    );

    fixture.deps.set(1);
    poll_until_idle(&mut fixture.doc);
    assert_eq!(
        fixture.builds.get(),
        2,
        "a new revision builds the rows again"
    );
}
