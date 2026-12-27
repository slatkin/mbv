//! The Books destination's projection (change `add-opds-ebook-reader`, design
//! D4): the OPDS catalog as the app's standard library tree — one letter band
//! for each three-letter group of author surnames, one expandable row for each
//! author under its band, and that author's books as leaves.
//!
//! The tree is the Shows and Movies tree's shape, made of their parts: the
//! shared letter grouping ([`GuiLetterGroup`]), the shared accordion band
//! ([`band_row`](super::tree_accordion::band_row)) over the Books marker, the
//! shared branch and leaf row painters, the shared book Hero and its row art,
//! and the shared list header, notice, `/` filter, and launch location. Nothing
//! here paints or styles anything of its own, so the Books list behaves like
//! every other library tree: an open closes its siblings at its own level, the
//! list paints what the window's open set says, and the tree holds no
//! destination-specific control.
//!
//! The author grouping is the audiobook grouping's rule
//! ([`mbv_ui_model::author_group`]): only the first-listed author participates,
//! its surname is the sort key the band and the order read, and a book that
//! names no author goes under one `Unknown author` row in `#`.
//!
//! The catalog itself is the core's, loaded page by page on its workers, so this
//! module only groups what the catalog holds and resolves every act back into a
//! core intent: a press picks a book, a double press opens it in its picked
//! format, a band's open is recorded, and the rows-in-view report queues the
//! painted books' covers through the shared in-view art path.

use std::collections::BTreeMap;
use std::sync::Arc;

use mbv_client_core::App;
use mbv_config::{GuiDestinationCollections, GuiGroupPick, GuiLaunchCollectionTarget};
use mbv_opds::{BookFormat, OpdsAcquisitionLink, OpdsBook};
use mbv_ui_model::author_group::{AuthorGroup, author_credit, author_group};

use super::GuiLibraryCommand;
use super::GuiRowArtScope;
use super::launch::destinations::destination_identity;
use super::letter_group::GuiLetterGroup;
use super::list_notice::{NoticeTexts, list_notice as notice};
use super::list_sort::gui_title_sort_key;
use super::neutral_common::{child_count, heading_mark};
use super::tabs::GuiDestinationKind;
use super::tree_accordion::{BooksTree, GuiTreeSection, band_row};
use crate::art::{GuiArtRef, art_url, card_path};
use crate::bridge::frame::hero::{
    GuiHeroActionFrame, GuiHeroActionId, GuiHeroBodyFrame, GuiHeroFactLabelFrame,
    GuiHeroFactRowFrame, GuiHeroFrame, GuiHeroMetaFrame,
};
use crate::bridge::frame::library::GuiLibrarySection;
use crate::bridge::frame::list::{
    GuiListFilterFrame, GuiListFrame, GuiListHeaderFrame, GuiListId, GuiListRefreshFrame,
    GuiListRowFrame, GuiListShape, GuiMetaKindFrame, GuiMetaSegmentFrame, GuiRowActionsFrame,
    GuiRowCellsFrame, GuiRowKey, GuiRowMediaKind, GuiRowRole, GuiRowThumbFrame,
    GuiServiceMarkFrame,
};
use crate::bridge::intent::{GuiHeroAct, GuiListAct};
use crate::gui_core::GuiCore;

/// The list instance the Books destination paints: one instance for the one
/// catalog, so the window's scroll and open rows survive a refresh.
const OPDS_LIST_ID: &str = "library:opds:tree";

/// The row key prefix one author row carries.
const AUTHOR_PREFIX: &str = "opds-author:";

/// The row key prefix one book leaf carries.
const BOOK_PREFIX: &str = "opds-book:";

/// The Book Hero's Read action id (design D4): the primary action that opens
/// the picked book in the format the selector marks.
pub(crate) const READ_ACTION: &str = "opds:read";

/// The prefix a format pill's Hero action id carries, followed by the format's
/// own slug (`epub`, `cbz`, `pdf`, design D4).
const FORMAT_ACTION_PREFIX: &str = "opds:format:";

/// The label the Read action paints.
const READ_LABEL: &str = "Read";

/// The words the list paints: the load spinner while a page is out, the failure
/// line when the walk failed and holds no book, and the empty line over a
/// catalog that answered nothing.
const TEXTS: NoticeTexts = NoticeTexts {
    loading: "Loading…",
    failed: "Couldn’t load the OPDS catalog.",
    empty: "No books",
};

/// A top-level row of the Books tree: one row for each three-letter group (and
/// `#`) that holds an author. The section type is the one every letter-group
/// tree shares (change `share-tree-accordion-and-view-modes` design D1).
pub(crate) type GuiOpdsSection = GuiTreeSection<BooksTree>;

/// The Books tree's open rows: the one letter band and the one author row the
/// window reported open, which the launch file saves and the frame seeds.
///
/// The window owns the open set itself (design D11); this store holds only what
/// the tree reported, so a restart reopens what the user left open and no
/// Books-specific open state exists anywhere else.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct GuiOpdsOpen {
    /// Whether the session already settled the store, by the user's own open or
    /// by the launch restore: a settled store keeps the choice it holds, so the
    /// restore never reopens a band the user closed.
    settled: bool,
    /// The open letter band, `None` while every band is closed.
    group: Option<GuiOpdsSection>,
    /// The open author row's key, `None` while no author row is open.
    author: Option<String>,
}

impl GuiOpdsOpen {
    /// The open letter band.
    #[must_use]
    pub(crate) fn group(&self) -> Option<GuiOpdsSection> {
        self.group
    }

    /// The open author row's key.
    #[must_use]
    pub(crate) fn author(&self) -> Option<&str> {
        self.author.as_deref()
    }

    /// Record the band the tree reported open: a band the user changed closes
    /// the author under the band it left, which the next paint does not show.
    pub(crate) fn report_group(&mut self, group: Option<GuiOpdsSection>) {
        self.settled = true;
        if group != self.group {
            self.author = None;
        }
        self.group = group;
    }

    /// Record the author row the tree reported open, or closed.
    pub(crate) fn report_author(&mut self, author: Option<String>) {
        self.settled = true;
        self.author = author;
    }

    /// Install the saved band and author unless the session already settled the
    /// store: the launch restore, where the user's own choice wins.
    pub(crate) fn seed(&mut self, group: Option<GuiOpdsSection>, author: Option<String>) {
        if self.settled {
            return;
        }
        self.settled = true;
        self.group = group;
        self.author = author;
    }

    /// Close every row: Reset UI State.
    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    /// The band the launch file saves, `None` while every band is closed.
    #[must_use]
    pub(crate) fn saved_group(&self) -> Option<String> {
        self.group.map(GuiOpdsSection::key)
    }

    /// The author row the launch file saves, `None` while none is open.
    #[must_use]
    pub(crate) fn saved_author(&self) -> Option<&str> {
        self.author.as_deref()
    }
}

/// The Books tree's launch entry (change `add-opds-ebook-reader`, design D4):
/// the open band saves as the entry's one group key, and the open author row
/// saves as its one pick — the shape the Music tree's group pick has — so a
/// restart reopens what the user left open. A destination the session never
/// opened saves nothing and opens every band closed.
#[must_use]
pub(crate) fn launch_entry(
    app: &App,
    gui: &crate::gui_core::gui_client_state::GuiClientState,
) -> Option<GuiDestinationCollections> {
    let group = gui.opds_open.saved_group();
    let author = gui.opds_open.saved_author();
    if group.is_none() && author.is_none() {
        return None;
    }
    Some(GuiDestinationCollections {
        destination: destination_identity(app, GuiDestinationKind::Books)?,
        target: GuiLaunchCollectionTarget::Books,
        group_ids: group.iter().cloned().collect(),
        order: None,
        picks: author
            .zip(group)
            .map(|(author, group)| GuiGroupPick {
                group_id: group,
                album_id: author.to_owned(),
            })
            .into_iter()
            .collect(),
    })
}

/// Apply the Books tree's saved entry: its one group key names the band to open
/// and its one pick names the author row, so a restart reopens what the user
/// left open. A key no Books band carries opens nothing.
pub(crate) fn restore_entry(core: &mut GuiCore, entry: &GuiDestinationCollections) {
    let group = entry
        .group_ids
        .first()
        .and_then(|key| GuiOpdsSection::from_key(key));
    let author = entry.picks.first().map(|pick| pick.album_id.clone());
    core.gui.opds_open.seed(group, author);
}

impl crate::gui_core::gui_client_state::GuiClientState {
    /// Record the author row the tree reported open, or closed (design D4): the
    /// one author row the launch file saves and the frame seeds.
    pub(crate) fn opds_open_report_author(&mut self, open: bool, key: &str) {
        if open {
            self.opds_open.report_author(Some(key.to_owned()));
        } else if self.opds_open.author() == Some(key) {
            self.opds_open.report_author(None);
        }
    }

    /// Record the letter band the tree reported open, or every band closed: the
    /// one band the launch file saves, and the band whose author row the next
    /// paint keeps.
    pub(crate) fn opds_open_report_group(&mut self, key: Option<&str>) {
        let group = key.and_then(GuiOpdsSection::from_row_id);
        self.opds_open.report_group(group);
    }
}

/// The Books destination's section frames (design D4): the catalog's tree, the
/// picked book's Hero, and no summary panel — a tree paints none.
pub(crate) fn section(core: &mut GuiCore, label: Option<&str>) -> GuiLibrarySection {
    let app = &core.app;
    let rows = tree_rows(app);
    let picked = app.opds_catalog_selected();
    GuiLibrarySection::without_chrome(
        list_frame(app, &core.gui.opds_open, label, &rows, picked),
        picked.and_then(|id| hero_frame(core, id)),
        None,
    )
}

/// The tree's rows in paint order: one band for each letter group that holds an
/// author, its authors by surname, and each author's books by title.
fn tree_rows(app: &App) -> Vec<GuiListRowFrame> {
    let mut rows = Vec::new();
    for (group, authors) in by_group(app.opds_catalog_books()) {
        rows.push(band_row(
            GuiOpdsSection::new(group),
            child_count(authors.len(), "author"),
        ));
        for (author, books) in authors {
            rows.push(author_row(&author, books.len()));
            rows.extend(books.into_iter().map(|book| book_row(app, book)));
        }
    }
    rows
}

/// The catalog grouped by band and author (design D4): `A-C` through `Y-Z` with
/// `#` last, an empty group omitted, and each group's authors in surname order.
fn by_group(
    catalog: &[OpdsBook],
) -> BTreeMap<GuiLetterGroup, BTreeMap<AuthorGroup, Vec<&OpdsBook>>> {
    let mut groups: BTreeMap<GuiLetterGroup, BTreeMap<AuthorGroup, Vec<&OpdsBook>>> =
        BTreeMap::new();
    for book in catalog {
        let author = author_group(&book.authors);
        groups
            .entry(GuiLetterGroup::of(author.letter()))
            .or_default()
            .entry(author)
            .or_default()
            .push(book);
    }
    for books in groups.values_mut().flat_map(BTreeMap::values_mut) {
        books.sort_by_cached_key(|book| (gui_title_sort_key(&book.title), book.id.clone()));
    }
    groups
}

/// One author row: a branch under its band that opens to the author's books, and
/// that paints their count. An author holds no detail data, so its open loads
/// nothing and picks nothing.
fn author_row(author: &AuthorGroup, books: usize) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(author_row_id(author)),
        role: GuiRowRole::Branch,
        depth: 1,
        cells: GuiRowCellsFrame {
            number: None,
            title: author.name.clone(),
            subtitle: None,
            facts: Vec::new(),
            trailing: child_count(books, "book"),
        },
        columns: Vec::new(),
        description: None,
        play: None,
        playing: false,
        span: None,
        art: None,
        expandable: true,
        letter_group: false,
        date_added: None,
        hover_actions: GuiRowActionsFrame {
            actions: Vec::new(),
            toggle: true,
        },
    }
}

/// One book leaf: the standard tree row under its author, with the book's cover
/// thumb, its authors, and no hover verb — a book plays nothing (spec
/// `opds-book-browsing` *Books is excluded from playback actions*).
fn book_row(app: &App, book: &OpdsBook) -> GuiListRowFrame {
    GuiListRowFrame {
        key: GuiRowKey::new(book_row_id(&book.id)),
        role: GuiRowRole::Root,
        depth: 2,
        cells: GuiRowCellsFrame {
            number: None,
            title: book.title.clone(),
            subtitle: author_credit(&book.authors),
            facts: Vec::new(),
            trailing: None,
        },
        columns: Vec::new(),
        description: None,
        play: None,
        playing: false,
        span: None,
        art: Some(book_thumb(app, book)),
        expandable: false,
        letter_group: false,
        date_added: None,
        hover_actions: GuiRowActionsFrame {
            actions: Vec::new(),
            toggle: false,
        },
    }
}

/// The row key of one author row.
#[must_use]
fn author_row_id(author: &AuthorGroup) -> String {
    format!("{AUTHOR_PREFIX}{}:{}", author.sort_key, author.name)
}

/// The row key of one book leaf.
#[must_use]
pub(crate) fn book_row_id(id: &str) -> String {
    format!("{BOOK_PREFIX}{id}")
}

/// The catalog id one book row's key names, `None` for every other row.
#[must_use]
pub(crate) fn book_id_of_row(key: &str) -> Option<&str> {
    key.strip_prefix(BOOK_PREFIX)
}

/// Whether `key` names an author row.
#[must_use]
fn is_author_row(key: &str) -> bool {
    key.starts_with(AUTHOR_PREFIX)
}

/// The book's thumb (design D4): the cover the image cache holds, the fetch
/// still to come, or — for a catalog that resolved no cover — the book
/// placeholder, so the row paints a book rather than another medium's icon.
fn book_thumb(app: &App, book: &OpdsBook) -> GuiRowThumbFrame {
    let Some(href) = book.cover_href.as_deref() else {
        return GuiRowThumbFrame::NoSource(GuiRowMediaKind::Book);
    };
    match cover_ref(app, href) {
        Some(art) => GuiRowThumbFrame::Image {
            art,
            square: true,
            media: GuiRowMediaKind::Book,
        },
        None => GuiRowThumbFrame::Loading(GuiRowMediaKind::Book),
    }
}

/// The books list (design D4): the tree under the standard header, with the one
/// notice it paints and the row the pick fills.
fn list_frame(
    app: &App,
    open: &GuiOpdsOpen,
    label: Option<&str>,
    rows: &[GuiListRowFrame],
    picked: Option<&str>,
) -> GuiListFrame {
    // The load line belongs to a walk that has landed no row (change
    // `add-opds-ebook-reader`, review fix for PR #1166, finding 3): a walk that
    // lands page after page paints its rows, and the Refresh that reloads them
    // in place keeps them, so the header's refresh control carries the
    // in-flight fact instead.
    let loading = app.opds_catalog_loading() && rows.is_empty();
    let failed = app.opds_catalog_failed();
    GuiListFrame {
        id: GuiListId::new(OPDS_LIST_ID),
        shape: GuiListShape::Tree,
        selected: picked
            .filter(|id| rows.iter().any(|row| row.key.as_str() == book_row_id(id)))
            .map(|id| GuiRowKey::new(book_row_id(id))),
        header: Box::new(header(label)),
        rows: Arc::from(rows.to_vec()),
        letters: None,
        notice: notice(loading, failed, rows.is_empty() && !loading, &TEXTS),
        open_seed: open_seed(open, rows),
        reveal: None,
    }
}

/// The header's facts (design D4): the Books Service mark with the destination's
/// name, Refresh, and the `/` filter over the painted rows. A tree paints no
/// sort control, no List layout switch, and no column.
fn header(label: Option<&str>) -> GuiListHeaderFrame {
    GuiListHeaderFrame {
        heading: heading_mark(GuiServiceMarkFrame::Opds, label),
        sort: None,
        layout: None,
        columns: Vec::new(),
        choices: Vec::new(),
        filter: Some(GuiListFilterFrame {
            placeholder: "Filter books".to_owned(),
            label: "Filter books".to_owned(),
        }),
        refresh: GuiListRefreshFrame::Idle,
    }
}

/// The row the frame opens one time (design D4): the deepest row the launch
/// restore saved and the catalog still paints — the open author, else the open
/// band — so a restart reopens what the user left open.
fn open_seed(open: &GuiOpdsOpen, rows: &[GuiListRowFrame]) -> Option<GuiRowKey> {
    let held = |key: &str| rows.iter().any(|row| row.key.as_str() == key);
    let authored = open.author().filter(|key| held(key));
    let seeded = authored
        .map(ToOwned::to_owned)
        .or_else(|| open.group().map(GuiOpdsSection::row_id))
        .filter(|key| held(key))?;
    Some(GuiRowKey::new(seeded))
}

/// The picked book's Hero (design D4): its cover, its authors, its published
/// date, its categories, the reading progress this device recorded, the format
/// selector over the acquisitions this build opens, and the Read action.
fn hero_frame(core: &GuiCore, id: &str) -> Option<GuiHeroFrame> {
    let book = core.app.opds_catalog_book(id)?;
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
    Some(GuiHeroFrame {
        title: book.title.clone(),
        title_link: false,
        title_caps: false,
        meta: book_meta(book),
        rows: book_rows(core, book, picked),
        art_shape: crate::bridge::frame::library::GuiArtShapeFrame::Portrait,
        art: cover_art(core, book),
        overview: book.summary.clone(),
        cast: Vec::new(),
        actions,
        menu: Vec::new(),
        favourite: None,
        body: GuiHeroBodyFrame::None,
    })
}

/// The Hero's meta band: the book's authors, then its published date.
fn book_meta(book: &OpdsBook) -> Vec<GuiHeroMetaFrame> {
    let mut meta = Vec::new();
    if let Some(credit) = author_credit(&book.authors) {
        meta.push(GuiHeroMetaFrame {
            segments: vec![segment(&credit, GuiMetaKindFrame::Plain)],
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

/// The Hero's labelled fact rows: the categories, then the reading progress this
/// device recorded for the picked format. A book that names no category and
/// holds no progress paints neither.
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

/// The Hero's cover art: the image the cache holds, else the fetch in flight. A
/// book the catalog resolved no cover for paints the Hero's own placeholder.
fn cover_art(core: &GuiCore, book: &OpdsBook) -> Option<GuiArtRef> {
    let href = book.cover_href.as_deref()?;
    Some(cover_ref(&core.app, href).unwrap_or(GuiArtRef::Loading))
}

/// The art reference one cover URL names: the `mbv-art` URL of the bytes the
/// core's cover fetch landed under its cache key, or `None` while the cache
/// holds no entry.
fn cover_ref(app: &App, href: &str) -> Option<GuiArtRef> {
    let key = mbv_images::opds_cover_cache_key(href);
    app.image_cache().is_cached(&key).then(|| GuiArtRef::Image {
        src: art_url(&card_path(&key)),
    })
}

/// One typed segment of a Hero line.
fn segment(text: &str, kind: GuiMetaKindFrame) -> GuiMetaSegmentFrame {
    GuiMetaSegmentFrame {
        text: text.to_owned(),
        kind,
    }
}

/// Every acquisition this build opens, in `EPUB > CBZ > PDF` order (design D4):
/// the format a link names, paired with the link itself. An entry that offers no
/// format this build reads yields none, so its Read action disables.
fn supported_formats(book: &OpdsBook) -> Vec<(BookFormat, &OpdsAcquisitionLink)> {
    let mut formats: Vec<(BookFormat, &OpdsAcquisitionLink)> = book
        .acquisitions
        .iter()
        .filter_map(|link| BookFormat::from_mime(&link.mime_type).map(|format| (format, link)))
        .collect();
    formats.sort_by_key(|(format, _)| format.priority());
    formats
}

/// The format the Hero's selector marks: the reader's own press while it named
/// one of the book's acquisitions, else the book's highest-priority acquisition.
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

/// The word one format paints.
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
/// double press opens it in its picked format, a band's open is recorded, an
/// author's open records that row, and the rows-in-view report queues the
/// painted books' covers through the shared in-view art path.
pub(crate) fn resolve(core: &mut GuiCore, act: &GuiListAct) -> Option<GuiLibraryCommand> {
    match act {
        GuiListAct::Press(key) => {
            if let Some(id) = book_id_of_row(key.as_str()) {
                core.app.opds_select_book(id);
            }
            None
        }
        GuiListAct::Activate(key) => read_book(core, key),
        GuiListAct::Toggle(key, open) if is_author_row(key.as_str()) => {
            core.gui.opds_open_report_author(*open, key.as_str());
            None
        }
        GuiListAct::OpenCollection(key) => {
            core.gui
                .opds_open_report_group(key.as_ref().map(GuiRowKey::as_str));
            None
        }
        GuiListAct::RowsInView(keys) => {
            let ids: Vec<String> = keys
                .iter()
                .filter_map(|key| book_id_of_row(key.as_str()))
                .map(ToOwned::to_owned)
                .collect();
            core.apply_gui_rows_in_view(GuiRowArtScope::Opds, ids);
            None
        }
        // A tree paints no menu, no rename draft, no reorder, no dropdown, and
        // no Hero body, and its header offers no view switch, no sort, and no
        // layout.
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
        | GuiListAct::OpenRowsInView(..) => None,
    }
}

/// The command one Book Hero act runs (design D4): a format pill marks the
/// format the Read action opens, and Read names the book and that format.
pub(crate) fn resolve_hero(core: &mut GuiCore, act: &GuiHeroAct) -> Option<GuiLibraryCommand> {
    match act {
        GuiHeroAct::Action(id) => hero_action(core, id.as_str()),
        GuiHeroAct::Title
        | GuiHeroAct::Body(..)
        | GuiHeroAct::MenuEntry(..)
        | GuiHeroAct::SetFavourite(..) => None,
    }
}

/// The command one Hero action names.
fn hero_action(core: &mut GuiCore, id: &str) -> Option<GuiLibraryCommand> {
    if let Some(slug) = id.strip_prefix(FORMAT_ACTION_PREFIX) {
        pick_format(core, slug);
        return None;
    }
    (id == READ_ACTION).then(|| read_command(core)).flatten()
}

/// Mark the format a format pill named: the press picks it for the book the Hero
/// paints, so the selector and the Read action follow it. A slug the book does
/// not offer, or a Hero that paints no book, picks nothing.
fn pick_format(core: &mut GuiCore, slug: &str) {
    let Some(book) = picked_book(core) else {
        return;
    };
    let (id, picked) = (
        book.id.clone(),
        supported_formats(book)
            .into_iter()
            .map(|(format, _)| format)
            .find(|format| format.slug() == slug),
    );
    if let Some(format) = picked {
        core.gui.set_opds_format(&id, format);
    }
}

/// The Read command the selected book runs: the book's stable id and the format
/// its selector marks, or `None` while no book is picked or the catalog offers
/// no format this build opens.
fn read_command(core: &GuiCore) -> Option<GuiLibraryCommand> {
    let book = picked_book(core)?;
    let formats = supported_formats(book);
    let format = picked_format(core, book, &formats)?;
    Some(GuiLibraryCommand::OpdsReadBook {
        id: book.id.clone(),
        format,
    })
}

/// The Read command one book row's double press runs: a row that names no book
/// of the catalog opens nothing.
fn read_book(core: &GuiCore, key: &GuiRowKey) -> Option<GuiLibraryCommand> {
    let book = core.app.opds_catalog_book(book_id_of_row(key.as_str())?)?;
    let formats = supported_formats(book);
    let format = picked_format(core, book, &formats)?;
    Some(GuiLibraryCommand::OpdsReadBook {
        id: book.id.clone(),
        format,
    })
}

/// The book the Hero paints: the pick, while the catalog still holds it.
fn picked_book(core: &GuiCore) -> Option<&OpdsBook> {
    core.app
        .opds_catalog_book(core.app.opds_catalog_selected()?)
}
