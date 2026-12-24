//! The Books destination's neutral frames (change `add-opds-ebook-reader`,
//! design D4): the browse band over the book list — the root feed's modes as
//! one pill each, the Back control a drilled-down browse paints, and the
//! placeholder a catalog that cannot present shows — and the feed's rows.
//!
//! The catalog's own state lives in the core's browse session, so this module
//! mints frames from the core's reads and resolves every act back into a core
//! intent: a press picks a book, a double press drills into a navigation entry,
//! and the rows-in-view report asks for the next page while the feed reported a
//! `rel="next"` link. Covers and the Book Hero are the destination's own later
//! work, so a book row carries its title and authors and no art.

use std::sync::Arc;

use super::GuiLibraryCommand;
use super::list_notice::{NoticeTexts, list_notice as notice};
use crate::bridge::frame::library::{GuiLibrarySection, GuiOpdsBandFrame, GuiOpdsModeFrame};
use crate::bridge::frame::list::{
    GuiListFrame, GuiListHeaderFrame, GuiListHeadingFrame, GuiListId, GuiListRefreshFrame,
    GuiListShape, GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey, GuiRowRole, GuiRowThumbFrame,
};
use crate::bridge::intent::GuiListAct;
use crate::gui_core::GuiCore;
use mbv_opds::{OpdsBook, OpdsNavEntry};

/// The list instance the Books destination paints: one instance for the one
/// catalog, so the window's scroll survives a mode change.
pub(in crate::gui_core::gui_library) const OPDS_LIST_ID: &str = "library:opds";

/// The word the band paints while the catalog cannot present a book list.
const NOT_READY: &str = "OPDS is not configured";

/// The words the list paints: a feed that answered no row still paints its
/// empty line, and no load or failure line paints apart from it.
const TEXTS: NoticeTexts = NoticeTexts {
    loading: "",
    failed: "Couldn’t load the OPDS catalog.",
    empty: "No books",
};

/// How many trailing rows of the loaded list still trigger the next page: the
/// last visible row this close to the end asks for the feed's next page.
pub(in crate::gui_core::gui_library) const NEXT_PAGE_LEAD: usize = 3;

/// The prefix a navigation row's key carries, so a press on it drills into the
/// entry and a press on a book row picks the book: one flat list paints both,
/// and the key names which the row is.
pub(in crate::gui_core::gui_library) const NAV_KEY_PREFIX: &str = "nav:";

/// The Books destination's section frames (design D4): the feed's rows under
/// the browse band, with no Hero and no summary panel.
pub(crate) fn section(core: &mut GuiCore) -> GuiLibrarySection {
    let mut frames = GuiLibrarySection::without_chrome(list_frame(core), None, None);
    frames.opds = Some(band(core));
    frames
}

/// The browse band (design D4): the root feed's modes as pills, the Back
/// control's parent title, and the placeholder a catalog that cannot present
/// shows instead of the book list.
fn band(core: &GuiCore) -> GuiOpdsBandFrame {
    let app = &core.app;
    let ready = app.has_opds_books_tab();
    let active = app.opds_browse_active_mode();
    GuiOpdsBandFrame {
        modes: app
            .opds_browse_modes()
            .iter()
            .enumerate()
            .map(|(index, entry)| GuiOpdsModeFrame {
                index,
                label: entry.title.clone(),
                active: ready && index == active,
            })
            .collect(),
        back: ready
            .then(|| app.opds_browse_back_title())
            .flatten()
            .map(ToOwned::to_owned),
        placeholder: (!ready).then(|| NOT_READY.to_owned()),
    }
}

/// The feed's list (design D4): the navigation entries first, then the books,
/// each keyed by the stable identity its own act resolves.
fn list_frame(core: &GuiCore) -> GuiListFrame {
    let app = &core.app;
    let feed = app.opds_browse_feed().filter(|_| app.has_opds_books_tab());
    let navigations = feed.map_or_else(Vec::new, |feed| {
        feed.nav_entries.iter().map(navigation_row).collect()
    });
    let books = feed.map_or_else(Vec::new, |feed| feed.books.iter().map(book_row).collect());
    let mut rows = navigations;
    rows.extend(books);
    let empty = rows.is_empty();
    let notice = notice(false, false, empty && feed.is_some(), &TEXTS);
    GuiListFrame {
        id: GuiListId::new(OPDS_LIST_ID),
        shape: GuiListShape::Flat,
        selected: app.opds_browse_selected().map(GuiRowKey::new),
        header: Box::new(header()),
        rows: Arc::from(rows),
        letters: None,
        notice,
        open_seed: None,
        reveal: None,
    }
}

/// The list's header (design D4): a title heading and Refresh; the catalog
/// paints no sort, no List layout, no collection dropdown, and no filter.
fn header() -> GuiListHeaderFrame {
    GuiListHeaderFrame {
        heading: GuiListHeadingFrame::Title("Books".to_owned()),
        sort: None,
        layout: None,
        columns: Vec::new(),
        choices: Vec::new(),
        view_switch: None,
        filter: None,
        refresh: GuiListRefreshFrame::Idle,
    }
}

/// One navigation entry's row (design D4): its title, its subtitle, and the
/// key a double press drills into.
fn navigation_row(entry: &OpdsNavEntry) -> GuiRowRow {
    row(
        format!("{NAV_KEY_PREFIX}{}", entry.id),
        entry.title.clone(),
        entry.subtitle.clone(),
    )
}

/// One book's row (design D4): its title, its authors, and its own stable id
/// as the key the pick names. Covers and the Hero are the destination's later
/// work, so the row carries no art.
fn book_row(book: &OpdsBook) -> GuiRowRow {
    row(book.id.clone(), book.title.clone(), authors(&book.authors))
}

/// The authors line a book row paints, `None` when the entry names none.
fn authors(authors: &[String]) -> Option<String> {
    let joined = authors
        .iter()
        .filter(|author| !author.is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    (!joined.is_empty()).then_some(joined)
}

/// One flat row of the catalog list: its key, its title, and its subtitle.
fn row(key: String, title: String, subtitle: Option<String>) -> GuiRowRow {
    GuiRowRow {
        key: GuiRowKey::new(key),
        role: GuiRowRole::Leaf,
        depth: 0,
        cells: GuiRowCellsFrame {
            number: None,
            title,
            subtitle,
            facts: Vec::new(),
            trailing: None,
        },
        columns: Vec::new(),
        description: None,
        play: None,
        playing: false,
        span: None,
        art: None::<GuiRowThumbFrame>,
        expandable: false,
        date_added: None,
        hover_actions: GuiRowActionsFrame {
            actions: Vec::new(),
            toggle: false,
        },
    }
}

/// The command one Books list act runs today (design D4): a press picks the
/// book, a double press drills into the navigation entry, and the rows-in-view
/// report asks for the feed's next page while it reported one.
pub(in crate::gui_core::gui_library) fn resolve(
    core: &mut GuiCore,
    act: &GuiListAct,
) -> Option<GuiLibraryCommand> {
    match act {
        GuiListAct::Press(key) => {
            core.app.opds_select_book(key.as_str());
            None
        }
        GuiListAct::Activate(key) => navigation_target(core, key),
        GuiListAct::RowsInView(keys) => next_page(core, keys),
        // The list is flat: it carries no open control, no rename draft, no
        // reorder, and no dropdown, and it paints no Hero body.
        GuiListAct::Toggle(..)
        | GuiListAct::Menu(..)
        | GuiListAct::RowAction(..)
        | GuiListAct::Rename(..)
        | GuiListAct::Reorder(..)
        | GuiListAct::Drop(..)
        | GuiListAct::Header(..)
        | GuiListAct::Choose(..)
        | GuiListAct::Layout(..)
        | GuiListAct::SetMarks(..)
        | GuiListAct::OpenCollection(..)
        | GuiListAct::OpenRowsInView(..) => None,
    }
}

/// The drill-down a double press on a navigation row runs (design D4): the
/// entry the row's key names in the feed on display, or nothing when the
/// repaint replaced that entry.
fn navigation_target(core: &GuiCore, key: &GuiRowKey) -> Option<GuiLibraryCommand> {
    let id = key.as_str().strip_prefix(NAV_KEY_PREFIX)?;
    let held = core
        .app
        .opds_browse_feed()?
        .nav_entries
        .iter()
        .any(|entry| entry.id == id);
    held.then(|| GuiLibraryCommand::OpdsNavigateInto { id: id.to_owned() })
}

/// The next page a rows-in-view report asks for (design D4): the feed's
/// `rel="next"` link fires once the last painted row stands within
/// [`NEXT_PAGE_LEAD`] of the loaded rows' end, so a scroll toward the foot of
/// the list loads the page the reader is about to reach.
fn next_page(core: &GuiCore, keys: &[GuiRowKey]) -> Option<GuiLibraryCommand> {
    let feed = core.app.opds_browse_feed()?;
    feed.next_href.as_ref()?;
    let last = keys.last()?;
    let total = feed.nav_entries.len() + feed.books.len();
    let position = |prefix: &str, id: &str| format!("{prefix}{id}");
    let index = feed
        .nav_entries
        .iter()
        .map(|entry| position(NAV_KEY_PREFIX, &entry.id))
        .chain(feed.books.iter().map(|book| book.id.clone()))
        .position(|key| key == last.as_str())?;
    (index + NEXT_PAGE_LEAD >= total).then_some(GuiLibraryCommand::OpdsNextPage)
}

/// The row type this module mints: one flat row.
type GuiRowRow = crate::bridge::frame::list::GuiListRowFrame;
