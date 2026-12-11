//! WORKSPACE's view (design D1, D2, D4, D6, D7, D10, D11, D12): the level's one
//! entry, over one neutral body frame.
//!
//! The view paints one of the level's three looks ([`WorkspaceLook`], change
//! `artist-page-album-sections` design D2; change
//! `shows-hero-season-sections` design D4): the `Table` of a Hero's list band,
//! the `Tracklist` of a Music Hero's body (the album page's tracks, or the
//! artist page's albums over their tracks), and the `Seasons` of a Shows
//! series' body (its seasons over their episodes). A grouped body folds each
//! closed section's rows away before the base builds a row, so the layout, the
//! scroll range, and the drag source name only the rows the user sees (design
//! D5).
//!
//! The view builds the table's data — its rows, its stripes, its heights, its
//! sink, and the drag its rows arm — and paints the base's viewport with it,
//! under the level's own header band. The scroll position comes from the
//! window's list map (design D11, keyed by the body frame's own [`GuiListId`]),
//! and the two DOM reports go back into it: the measured viewport and the
//! native offset. The `Seasons` look reports its rows in view for its section
//! images, and the table paints no filter, sort, or tree control — a body's
//! header carries none.
//!
//! The table is an `Enqueue` drag source (`gui-native-drag-and-drop` design D3):
//! a plain primary press on a row whose hover controls offer Enqueue arms the
//! window's drag with that row, and the drop is the row's own `Drop` act.
//!
//! The view also reads the table's own width (design D12) and hands the fit it
//! holds to the header and to every row, so a narrow Hero pane drops the resume
//! run and then the duration as one decision.
//!
//! The sink is the consumer's (design D2): a table paints inside a HERO BASE
//! body, whose send wraps every [`GuiListAct`] into the Hero's own
//! `GuiHeroAct::Body` — the level never names its consumer.

use std::sync::Arc;

use dioxus_native::prelude::*;

use crate::bridge::frame::list::{GuiListFrame, GuiRowKey};
use crate::bridge::intent::GuiListIntent;
use crate::window::components::list::enqueue_source::use_enqueue_source;
use crate::window::components::list::viewport::{
    Collapse, ListRows, ViewportWiring, list_viewport,
};
use crate::window::components::list::{ListRow, ListSink};
use crate::window::components::list_drag::resolve::ListBox;
use crate::window::layout::width_resize;
use crate::window::list_states::{ListStates, default_section};

use super::fit::WorkspaceFit;
use super::header::workspace_header;
use super::heights::workspace_heights;
use super::sections::fold_sections;
use super::source::{WorkspaceCells, WorkspaceSource, workspace_rows};

/// The look one Workspace table paints (change `artist-page-album-sections`
/// design D2; change `shows-hero-season-sections` design D4): the `Table` of a
/// Hero's list band, the `Tracklist` of a Music Hero's body, and the `Seasons`
/// of a Shows series' body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkspaceLook {
    /// A Hero's list band: every row of the frame paints, under the column
    /// header row.
    Table,
    /// A Music Hero's body: an expandable heading (the artist page's albums)
    /// opens and closes the tracks under it, and the view folds the closed
    /// sections away.
    Tracklist,
    /// A Shows series' body (change `shows-hero-season-sections` design D4):
    /// an expandable heading (a season) opens and closes its episodes as the
    /// `Tracklist` does, and its rows paint the detailed look the body's
    /// seasons carry (design D6). It reads the `Tracklist` look's tokens, so a
    /// season's rows paint no card, no stripe, and no playing fill either.
    Seasons,
}

/// The level's look tokens (design D10): the frame divider's `0` — the column
/// header row's own rule separates the band from the rows.
const TOKENS: &str = "--list-frame-divider: 0;";

/// The root marker a grouped body paints (design D2; change
/// `shows-hero-season-sections` design D4): the stylesheet flattens the table's
/// cards and stops its plays-and-stripes fills at it, so a Music tracklist's
/// rows are a plain number, title, and duration under the one mark the playing
/// row carries, and a Shows season's rows the same. A Hero's list band paints
/// no marker and keeps the table's look.
fn look_attr(look: WorkspaceLook) -> Vec<Attribute> {
    match look {
        WorkspaceLook::Table => Vec::new(),
        WorkspaceLook::Tracklist => {
            vec![Attribute::new("data-workspace-tracklist", "", None, false)]
        }
        WorkspaceLook::Seasons => vec![Attribute::new("data-workspace-seasons", "", None, false)],
    }
}

/// One Workspace table (design D1, D4): the header band, the rows over the
/// base's viewport, and no band of its own beyond them.
#[component]
pub fn WorkspaceView(
    frame: GuiListFrame,
    send: Callback<GuiListIntent>,
    look: WorkspaceLook,
) -> Element {
    let states = consume_context::<ListStates>();
    let id = frame.id.clone();
    let state = states.state(&id);
    let heights = workspace_heights(look);

    // A grouped body's fold (design D5; change `shows-hero-season-sections`
    // design D4): the section the list state holds open decides which rows
    // paint, and the frame's own default while no frame has seeded the state,
    // so no frame paints a different state from the one it seeds. The fold runs
    // before the rows are built, so the heights, the virtual window, the scroll
    // extent, and the drag source see only the rows the user sees. The default
    // comes from the whole body, which the fold then narrows (design D4).
    let (frame, open) = match look {
        WorkspaceLook::Table => (frame, None),
        WorkspaceLook::Tracklist | WorkspaceLook::Seasons => {
            let open = state
                .sections
                .clone()
                .unwrap_or_else(|| default_section(&frame.rows));
            let rows = Arc::from(fold_sections(&frame.rows, open.as_ref()));
            (GuiListFrame { rows, ..frame }, open)
        }
    };

    // The table's own width (design D12): the root box reports its border-box
    // width, deduped at half a pixel, and the columns follow the fit that width
    // holds. An unreported box is zero wide and holds every column, so the
    // table never loses one before its first report.
    let width = use_signal(|| 0.0_f32);
    let fit = WorkspaceFit::of(width());

    // The table's acts (design D7): the sink stamps the body list's identity
    // into every act, and the consumer's send carries each one to the core.
    let sink = ListSink::new(id.clone(), send, Callback::new(|key: GuiRowKey| key));

    // The painted rows and the source over them (design D6, D11): the frame's
    // rows, with the stripes the level's painter reads and, on a section header,
    // the facts its press writes. The build takes the sink, so every row carries
    // its box in the list's table — the place a press names to arm the drag
    // (design D3).
    let cached = ListRows::new(
        workspace_rows(&frame, fit, look, open.as_ref()),
        heights,
        Some(&sink),
    );
    let rows: Arc<[ListRow<GuiRowKey, WorkspaceCells>]> = Arc::clone(&cached.rows);
    // The drag the rows arm (`gui-native-drag-and-drop` design D3): every table
    // the window paints is a Hero body's list band, so the level is always an
    // `Enqueue` source, and a row arms a drag only when its hover controls
    // offer Enqueue.
    let drag_source = use_enqueue_source(true, Arc::clone(&rows), &sink);
    let source = WorkspaceSource::new(&frame, Arc::clone(&rows), sink.clone(), drag_source);

    // The two DOM reports (design D11): the measured viewport and the native
    // offset. The table keeps no pick, so no measurement scrolls a row back.
    let measure_states = states.clone();
    let measure_id = id.clone();
    let measure_rows = Arc::clone(&rows);
    let measure_layout = cached.layout.clone();
    let on_measure = Callback::new(move |(width, height): (f32, f32)| {
        measure_states.measure(
            &measure_id,
            &measure_rows,
            &measure_layout,
            None,
            width,
            height,
        );
    });
    let scroll_states = states.clone();
    let scroll_id = id.clone();
    let total = cached.layout.total();
    let on_scroll = Callback::new(move |top: f32| {
        scroll_states.set_scroll(&scroll_id, total, top);
    });
    let wiring = ViewportWiring {
        collapse: Collapse::default(),
        source: &source,
        cached: &cached,
        heights,
        scroll: states.scroll(&id),
        store: states.store(&id),
        viewport: use_signal(ListBox::default),
        padding: "2px 0 0".to_owned(),
        on_measure,
        on_scroll,
        // A season header paints its image, which the core fetches for the
        // rows this report names — the open section's header alone, which the
        // level's source reports.
        report_rows_in_view: look == WorkspaceLook::Seasons,
    };

    rsx! {
        div {
            class: "flex min-h-0 min-w-0 flex-1 flex-col",
            style: "{TOKENS}",
            "data-workspace-list": "",
            onresize: width_resize(width),
            ..look_attr(look),
            {workspace_header(&frame, fit, look)}
            {list_viewport(&wiring)}
        }
    }
}
