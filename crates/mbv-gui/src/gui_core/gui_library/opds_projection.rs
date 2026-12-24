//! The Books destination's neutral frames (change `add-opds-ebook-reader`,
//! design D4): the browse band over the book list — the root feed's modes as
//! one pill each, the Back control a drilled-down browse paints, and the
//! placeholder a catalog that cannot present shows — the feed's rows, and the
//! picked book's Hero.
//!
//! The catalog's own state lives in the core's browse session, so this module
//! mints frames from the core's reads and resolves every act back into a core
//! intent: a press picks a book, a double press opens it in its preferred
//! format, and the rows-in-view report asks for the next page while the feed
//! reported a `rel="next"` link and for the cover of every book it paints.
//!
//! The inline search belongs to the list header (design D4): its field sends
//! its text to the catalog's search endpoint, and the rows the catalog answers
//! paint whole, because the catalog already narrowed them. The Book Hero mints
//! the picked book's cover, its authors, its published date, its categories,
//! its summary, its reading progress, and the format selector over the
//! acquisitions this build opens, in `EPUB > CBZ > PDF` order.

use std::sync::Arc;

use super::GuiLibraryCommand;
use super::list_notice::{NoticeTexts, list_notice as notice};
use crate::art::{GuiArtRef, art_url, card_path};
use crate::bridge::frame::hero::{
    GuiHeroActionFrame, GuiHeroActionId, GuiHeroBodyFrame, GuiHeroFactLabelFrame,
    GuiHeroFactRowFrame, GuiHeroFrame, GuiHeroMetaFrame,
};
use crate::bridge::frame::library::{
    GuiArtShapeFrame, GuiLibrarySection, GuiOpdsBandFrame, GuiOpdsModeFrame,
};
use crate::bridge::frame::list::{
    GuiListFilterFrame, GuiListFrame, GuiListHeaderFrame, GuiListHeadingFrame, GuiListId,
    GuiListRefreshFrame, GuiListRowFrame, GuiListShape, GuiMetaKindFrame, GuiMetaSegmentFrame,
    GuiRowActionsFrame, GuiRowCellsFrame, GuiRowKey, GuiRowMediaKind, GuiRowRole, GuiRowThumbFrame,
};
use crate::bridge::intent::GuiHeroAct;
use crate::bridge::intent::GuiListAct;
use crate::gui_core::GuiCore;
use mbv_opds::{BookFormat, OpdsAcquisitionLink, OpdsBook, OpdsNavEntry};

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

/// The prefix a format pill's Hero action id carries, followed by the format's
/// own slug (`epub`, `cbz`, `pdf`, design D4).
pub(in crate::gui_core::gui_library) const FORMAT_ACTION_PREFIX: &str = "opds:format:";

/// The Book Hero's Read action id (design D4): the primary action that opens
/// the picked book in the format the selector marks.
pub(in crate::gui_core::gui_library) const READ_ACTION: &str = "opds:read";

/// The label the Read action paints.
const READ_LABEL: &str = "Read";

/// The Books destination's section frames (design D4): the feed's rows under
/// the browse band, with the picked book's Hero and no summary panel.
pub(crate) fn section(core: &mut GuiCore) -> GuiLibrarySection {
    let hero = hero_frame(core);
    let mut frames = GuiLibrarySection::without_chrome(list_frame(core), hero, None);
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
    let books = feed.map_or_else(Vec::new, |feed| {
        feed.books.iter().map(|book| book_row(app, book)).collect()
    });
    let mut rows = navigations;
    rows.extend(books);
    let empty = rows.is_empty();
    let notice = notice(false, false, empty && feed.is_some(), &TEXTS);
    GuiListFrame {
        id: GuiListId::new(OPDS_LIST_ID),
        shape: GuiListShape::Flat,
        selected: app.opds_browse_selected().map(GuiRowKey::new),
        header: Box::new(header(app)),
        rows: Arc::from(rows),
        letters: None,
        notice,
        open_seed: None,
        reveal: None,
    }
}

/// The list's header (design D4): a title heading, the catalog's search field,
/// and Refresh; the catalog paints no sort, no List layout, no collection
/// dropdown, and no `/` filter over its own rows.
fn header(app: &mbv_client_core::App) -> GuiListHeaderFrame {
    GuiListHeaderFrame {
        heading: GuiListHeadingFrame::Title("Books".to_owned()),
        sort: None,
        layout: None,
        columns: Vec::new(),
        choices: Vec::new(),
        view_switch: None,
        filter: (app.has_opds_books_tab() && app.opds_browse_can_search()).then(|| {
            GuiListFilterFrame {
                placeholder: "Search books".to_owned(),
                label: "Search books".to_owned(),
                search: true,
                value: app.opds_browse_search_query().map(ToOwned::to_owned),
            }
        }),
        refresh: GuiListRefreshFrame::Idle,
    }
}

/// One navigation entry's row (design D4): its title, its subtitle, and the
/// key a double press drills into.
fn navigation_row(entry: &OpdsNavEntry) -> GuiListRowFrame {
    row(
        format!("{NAV_KEY_PREFIX}{}", entry.id),
        entry.title.clone(),
        entry.subtitle.clone(),
    )
}

/// One book's row (design D4): its title, its authors, its own stable id as
/// the key the pick names, and its cover while the feed resolved one.
fn book_row(app: &mbv_client_core::App, book: &OpdsBook) -> GuiListRowFrame {
    let mut built = row(book.id.clone(), book.title.clone(), authors(&book.authors));
    built.art = book
        .cover_href
        .as_deref()
        .map(|href| cover_thumb(app, href));
    built
}

/// The thumb one book's cover paints (design D4): the image the cover's fetch
/// landed under its own cache key, painted whole in the square box a row's
/// thumb reserves, or the fetch still to come. The key carries the cover URL's
/// identity alone, so no credential reaches the frame.
fn cover_thumb(app: &mbv_client_core::App, cover_href: &str) -> GuiRowThumbFrame {
    let key = mbv_images::opds_cover_cache_key(cover_href);
    let media = GuiRowMediaKind::Audio;
    match cover_ref(app, &key) {
        Some(art) => GuiRowThumbFrame::Image {
            art,
            square: true,
            media,
        },
        None => GuiRowThumbFrame::Loading(media),
    }
}

/// The art reference one cover cache key names (design D4): the `mbv-art` URL
/// of the bytes the core's `ImageSource::Opds` fetch landed under it, or `None`
/// while the cache holds no entry and the fetch is still to come.
fn cover_ref(app: &mbv_client_core::App, cache_key: &str) -> Option<GuiArtRef> {
    app.image_cache()
        .is_cached(cache_key)
        .then(|| GuiArtRef::Image {
            src: art_url(&card_path(cache_key)),
        })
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
fn row(key: String, title: String, subtitle: Option<String>) -> GuiListRowFrame {
    GuiListRowFrame {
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
        art: None,
        expandable: false,
        date_added: None,
        hover_actions: GuiRowActionsFrame {
            actions: Vec::new(),
            toggle: false,
        },
    }
}

/// The picked book's Hero (design D4), `None` while no row is picked or the
/// catalog cannot present one. The Hero carries the cover, the authors, the
/// published date, the categories, the summary, the reading progress this
/// device recorded, and the format selector over the acquisitions this build
/// opens, with Read as its primary action.
fn hero_frame(core: &GuiCore) -> Option<GuiHeroFrame> {
    let app = &core.app;
    if !app.has_opds_books_tab() {
        return None;
    }
    let picked = app.opds_browse_selected()?;
    let book = app
        .opds_browse_feed()?
        .books
        .iter()
        .find(|book| book.id == picked)?;
    Some(book_hero(core, book))
}

/// One book's Hero (design D4).
fn book_hero(core: &GuiCore, book: &OpdsBook) -> GuiHeroFrame {
    let formats = supported_formats(book);
    let picked = picked_format(core, book, &formats);
    let mut actions: Vec<GuiHeroActionFrame> = formats
        .iter()
        .map(|(format, _)| GuiHeroActionFrame {
            id: GuiHeroActionId::new(format_action_id(*format)),
            label: format_label(*format).to_owned(),
            active: Some(*format) == picked,
            disabled: false,
        })
        .collect();
    actions.push(GuiHeroActionFrame {
        id: GuiHeroActionId::new(READ_ACTION),
        label: READ_LABEL.to_owned(),
        active: false,
        disabled: picked.is_none(),
    });
    GuiHeroFrame {
        title: book.title.clone(),
        title_link: false,
        title_caps: false,
        meta: book_meta(book),
        rows: book_rows(core, book, picked),
        art_shape: GuiArtShapeFrame::Portrait,
        art: cover_art(core, book),
        overview: book.summary.clone(),
        cast: Vec::new(),
        actions,
        menu: Vec::new(),
        favourite: None,
        body: GuiHeroBodyFrame::None,
    }
}

/// The Hero's meta band (design D4): the book's authors, then its published
/// date.
fn book_meta(book: &OpdsBook) -> Vec<GuiHeroMetaFrame> {
    let names = book
        .authors
        .iter()
        .filter(|author| !author.is_empty())
        .cloned()
        .collect::<Vec<_>>();
    let mut meta = Vec::new();
    if !names.is_empty() {
        meta.push(GuiHeroMetaFrame {
            segments: names
                .iter()
                .map(|name| segment(name, GuiMetaKindFrame::Plain))
                .collect(),
            link: None,
            place: false,
        });
    }
    if let Some(published) = book.published.as_deref().filter(|date| !date.is_empty()) {
        meta.push(GuiHeroMetaFrame {
            segments: vec![segment(published, GuiMetaKindFrame::Date)],
            link: None,
            place: false,
        });
    }
    meta
}

/// The Hero's labelled fact rows (design D4): the categories, then the reading
/// progress this device recorded for the picked format. A book that names no
/// category and holds no progress paints neither.
fn book_rows(
    core: &GuiCore,
    book: &OpdsBook,
    picked: Option<BookFormat>,
) -> Vec<GuiHeroFactRowFrame> {
    let mut rows = Vec::new();
    let categories = book
        .categories
        .iter()
        .filter(|category| !category.is_empty())
        .cloned()
        .collect::<Vec<_>>();
    if !categories.is_empty() {
        rows.push(GuiHeroFactRowFrame {
            label: GuiHeroFactLabelFrame::Categories,
            value: vec![segment(&categories.join(", "), GuiMetaKindFrame::Label)],
        });
    }
    if let Some(percent) =
        picked.and_then(|format| core.app.opds_progress_percent(&book.id, format))
    {
        rows.push(GuiHeroFactRowFrame {
            label: GuiHeroFactLabelFrame::Progress,
            value: vec![segment(&format!("{percent}%"), GuiMetaKindFrame::Count)],
        });
    }
    rows
}

/// The Hero's cover art (design D4): the image the cache holds, else the fetch
/// in flight. A book the feed resolved no cover for paints the Hero's own
/// placeholder.
fn cover_art(core: &GuiCore, book: &OpdsBook) -> Option<GuiArtRef> {
    let href = book.cover_href.as_deref()?;
    let key = mbv_images::opds_cover_cache_key(href);
    Some(cover_ref(&core.app, &key).unwrap_or(GuiArtRef::Loading))
}

/// One typed segment of a Hero line.
fn segment(text: &str, kind: GuiMetaKindFrame) -> GuiMetaSegmentFrame {
    GuiMetaSegmentFrame {
        text: text.to_owned(),
        kind,
    }
}

/// Every acquisition this build opens, in `EPUB > CBZ > PDF` order (design
/// D4): the format a link names, paired with the link itself. An entry that
/// offers no format this build reads yields none, so its Read action disables.
fn supported_formats(book: &OpdsBook) -> Vec<(BookFormat, &OpdsAcquisitionLink)> {
    let mut formats: Vec<(BookFormat, &OpdsAcquisitionLink)> = book
        .acquisitions
        .iter()
        .filter_map(|link| BookFormat::from_mime(&link.mime_type).map(|format| (format, link)))
        .collect();
    formats.sort_by_key(|(format, _)| format.priority());
    formats
}

/// The format the Hero's selector marks (design D4): the reader's own press
/// while it named one of the book's acquisitions, else the book's
/// highest-priority acquisition.
fn picked_format(
    core: &GuiCore,
    book: &OpdsBook,
    formats: &[(BookFormat, &OpdsAcquisitionLink)],
) -> Option<BookFormat> {
    let offered = |format: &BookFormat| formats.iter().any(|(held, _)| held == format);
    core.gui
        .opds_picked_format(&book.id)
        .filter(offered)
        .or_else(|| formats.first().map(|(format, _)| *format))
}

/// The word one format paints (design D4).
fn format_label(format: BookFormat) -> &'static str {
    match format {
        BookFormat::Epub => "EPUB",
        BookFormat::Cbz => "CBZ",
        BookFormat::Pdf => "PDF",
    }
}

/// The Hero action id one format pill carries.
fn format_action_id(format: BookFormat) -> String {
    format!("{FORMAT_ACTION_PREFIX}{}", format.slug())
}

/// The command one Books list act runs (design D4): a press picks the book, a
/// double press opens a book in its picked format or drills into a navigation
/// entry, the search field commits its text to the catalog, and the
/// rows-in-view report asks for the visible covers and the feed's next page.
pub(in crate::gui_core::gui_library) fn resolve(
    core: &mut GuiCore,
    act: &GuiListAct,
) -> Option<GuiLibraryCommand> {
    match act {
        GuiListAct::Press(key) => {
            core.app.opds_select_book(key.as_str());
            None
        }
        GuiListAct::Activate(key) => match navigation_target(core, key) {
            Some(command) => Some(command),
            None => read_book(core, key),
        },
        GuiListAct::Search(query) => Some(match query {
            Some(query) => GuiLibraryCommand::OpdsSearch {
                query: query.clone(),
            },
            None => GuiLibraryCommand::OpdsClearSearch,
        }),
        GuiListAct::RowsInView(keys) => {
            fetch_covers(core, keys);
            next_page(core, keys)
        }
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

/// The command one Book Hero act runs (design D4): a format pill marks the
/// format the Read action opens, and Read names the book and that format. The
/// Hero paints no menu entry, no favourite, and no body, so the other acts
/// resolve to nothing.
pub(in crate::gui_core::gui_library) fn resolve_hero(
    core: &mut GuiCore,
    act: &GuiHeroAct,
) -> Option<GuiLibraryCommand> {
    match act {
        GuiHeroAct::Action(id) => hero_action(core, id.as_str()),
        GuiHeroAct::Title
        | GuiHeroAct::Body(..)
        | GuiHeroAct::MenuEntry(..)
        | GuiHeroAct::SetFavourite(..) => None,
    }
}

/// The command one Hero action names (design D4).
fn hero_action(core: &mut GuiCore, id: &str) -> Option<GuiLibraryCommand> {
    if let Some(slug) = id.strip_prefix(FORMAT_ACTION_PREFIX) {
        pick_format(core, slug);
        return None;
    }
    (id == READ_ACTION).then(|| read_command(core)).flatten()
}

/// Mark the format a format pill named (design D4): the press picks it for the
/// book the Hero paints, so the selector and the Read action follow it. A slug
/// the book does not offer, or a Hero that paints no book, picks nothing.
fn pick_format(core: &mut GuiCore, slug: &str) {
    let Some(book) = picked_book(core).cloned() else {
        return;
    };
    let picked = supported_formats(&book)
        .into_iter()
        .map(|(format, _)| format)
        .find(|format| format.slug() == slug);
    if let Some(format) = picked {
        core.gui.set_opds_format(&book.id, format);
    }
}

/// The Read command the selected book runs (design D4): the book's stable id
/// and the format its selector marks, or `None` while no book is picked or the
/// catalog offers no format this build opens.
fn read_command(core: &GuiCore) -> Option<GuiLibraryCommand> {
    let book = picked_book(core)?;
    let formats = supported_formats(book);
    let format = picked_format(core, book, &formats)?;
    Some(GuiLibraryCommand::OpdsReadBook {
        id: book.id.clone(),
        format,
    })
}

/// The Read command one book row's double press runs (design D4): a row that
/// names no book of the feed on display opens nothing.
fn read_book(core: &GuiCore, key: &GuiRowKey) -> Option<GuiLibraryCommand> {
    let book = core
        .app
        .opds_browse_feed()?
        .books
        .iter()
        .find(|book| book.id == key.as_str())?;
    let formats = supported_formats(book);
    let format = picked_format(core, book, &formats)?;
    Some(GuiLibraryCommand::OpdsReadBook {
        id: book.id.clone(),
        format,
    })
}

/// The book the Hero paints (design D4): the pick, while the feed on display
/// still holds it.
fn picked_book(core: &GuiCore) -> Option<&OpdsBook> {
    let picked = core.app.opds_browse_selected()?;
    core.app
        .opds_browse_feed()?
        .books
        .iter()
        .find(|book| book.id == picked)
}

/// Ask the core for the cover of every painted book that carries one (design
/// D4): the rows in view are the books the reader can see, so their covers are
/// the ones worth fetching. A cover the cache already holds costs no request,
/// and a row that names no book asks for nothing.
fn fetch_covers(core: &mut GuiCore, keys: &[GuiRowKey]) {
    let hrefs: Vec<String> = keys
        .iter()
        .filter_map(|key| {
            core.app
                .opds_browse_feed()?
                .books
                .iter()
                .find(|book| book.id == key.as_str())
                .and_then(|book| book.cover_href.clone())
        })
        .collect();
    for href in hrefs {
        core.app.fetch_opds_cover(&href);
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
    let last = keys.last()?.as_str();
    let navigations = feed.nav_entries.len();
    let index = feed
        .nav_entries
        .iter()
        .position(|entry| last.strip_prefix(NAV_KEY_PREFIX) == Some(entry.id.as_str()))
        .or_else(|| {
            feed.books
                .iter()
                .position(|book| book.id == last)
                .map(|book| navigations + book)
        })?;
    (index + NEXT_PAGE_LEAD >= navigations + feed.books.len())
        .then_some(GuiLibraryCommand::OpdsNextPage)
}
