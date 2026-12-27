//! The book the reader has open (change `add-opds-ebook-reader`, design D4,
//! D8): the Read action's download and file read on a worker, the bytes the
//! window projects into the reader's mount, and the position the reading reports
//! under that book's identity.
//!
//! One window holds one open book: opening another replaces the bytes a reader
//! paints, and closing drops them, so a report that arrives after the close
//! names no book and records nothing.
//!
//! The open runs on a worker (change `add-opds-ebook-reader`, review fix for PR
//! #1166, finding 5): a download, a book of any size, and its `KOReader` partial
//! MD5 cost the core thread nothing. A second press on the book already on its
//! way starts no second download, a press on another book takes over, and the
//! reader shows the latest answer alone.

use crate::app::App;
use crate::app::dispatch::notify::ToastSeverity;
use crate::app::dispatch::opds::worker::{OpdsJob, OpdsRequest};
use crate::app::state::opds_library::{OpdsOpening, OpdsReaderBook, OpdsReadingPosition};
use mbv_config::ReaderSettings;
use mbv_opds::{BookFormat, LocalProgress, OpdsError};
use mbv_ui_model::tab_selection::TabSelection;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// The word a Read paints while its book downloads and opens: the neutral
/// progress line, as a Service's setup speaks while it validates.
const OPENING: &str = "Opening the book…";

impl App {
    /// Open the catalog book `book_id` in `format` for reading (design D4): a
    /// worker takes the cached file, or downloads the acquisition link the feed
    /// advertises, and reads the bytes a reader paints.
    ///
    /// The book's `KOReader` partial MD5 is measured from the cached file, so
    /// every position the reading records uploads under the document identity
    /// `KOSync` syncs by.
    ///
    /// A press on the book already on its way starts no second download, and a
    /// press on another book takes over: the newer request's serial retires the
    /// older one's answer, so the reader opens when the latest request
    /// completes. A request that fails is reported and leaves the book already
    /// open as it was, so a second Read that cannot download never blanks the
    /// reader it would replace.
    pub fn open_opds_reader_book(&mut self, book_id: &str, format: BookFormat) {
        if self
            .opds_library
            .opening
            .as_ref()
            .is_some_and(|opening| opening.book_id == book_id && opening.format == format)
        {
            return;
        }
        self.opds_library.next_read_request += 1;
        let request = self.opds_library.next_read_request;
        let ask = self.opds_read_ask(book_id, format);
        let client = self.opds_runtime.gate.committed.clone();
        self.opds_library.opening = Some(OpdsOpening {
            request,
            book_id: book_id.to_owned(),
            format,
        });
        (self.opds_runtime.worker)(
            OpdsJob {
                generation: self.opds_runtime.generation(),
                request,
                asked: OpdsRequest::Read(ask),
                client,
            },
            self.channels.lib_tx.clone(),
        );
        // The book's progress feedback, in the neutral toast every long Service
        // step already speaks in: the download, the read, and the checksum run
        // off this thread, and the reader shows the book when they finish.
        self.flash(OPENING.to_owned(), ToastSeverity::Neutral);
    }

    /// Apply the book one read request answered (design D4): the reader shows
    /// it, at the position this device recorded, and a worker settles that
    /// position against the server's (design D8). A failure is reported and the
    /// book already open stays.
    ///
    /// The reader opens only while the Books destination is the one the window
    /// shows (change `add-opds-ebook-reader`, review fix for PR #1166, finding
    /// 2): a Read that lands after the user left the destination drops its open
    /// silently rather than mounting the reader over Movies, or any other
    /// destination's panel. The book stays in the cache either way, so the next
    /// Read of it is immediate. The other full screens need no fact here: the
    /// window paints Settings over the panel row and the Playlists and Snapcast
    /// screens before the reader, so no open can cover them.
    pub(in crate::app) fn apply_opds_read(&mut self, book: Result<OpdsReaderBook, OpdsError>) {
        match book {
            Ok(book) if self.opds_books_destination_shows() => {
                let position = self.opds_recorded_position(&book.book_id, book.format);
                self.opds_library.reader_position = position;
                self.opds_library.reader = Some(book);
                // This Read opens a reading that has not moved yet (fix for PR
                // #1166): the settle it asks for may still move the mount, and
                // the window shows the slot again for this Read's own serial.
                self.opds_library.reader_moved = false;
                self.opds_library.reader_serial += 1;
                self.settle_opds_reading_position();
            }
            Ok(_) => {
                tracing::debug!(name: "opds.reader.open_dropped", target: "opds", "dropped a book the reader would open off the Books destination");
            }
            Err(error) => self.report_opds_read_failure(&error),
        }
    }

    /// Whether the Books destination is the one the window shows (change
    /// `add-opds-ebook-reader`, review fix for PR #1166, finding 2): the tab the
    /// core holds is the Books one, and the Service still presents it. Every
    /// other destination's panel has the Library panel's slot then, so a book
    /// opened for this one would cover it.
    fn opds_books_destination_shows(&self) -> bool {
        self.has_opds_books_tab() && self.active_tab() == TabSelection::OpdsBooks
    }

    /// Close the book the reader has open (design D4): its bytes go, and a
    /// position reported after this records nothing. The position the open
    /// settled goes with it, so the next book never opens at this one's place.
    ///
    /// The position the reading left is pushed here rather than left waiting
    /// out the idle window (fix for PR #1166): a Client that quits after the
    /// close would otherwise drop the upload with the book.
    pub fn close_opds_reader_book(&mut self) {
        self.opds_library.reader = None;
        self.opds_library.reader_position = OpdsReadingPosition::default();
        self.opds_library.reconciling = None;
        self.flush_opds_kosync_uploads();
    }

    /// The book the reader has open, `None` while the window has opened none.
    #[must_use]
    pub fn opds_reader_book(&self) -> Option<&OpdsReaderBook> {
        self.opds_library.reader.as_ref()
    }

    /// The position the open book's reading starts at (design D8): the record
    /// the open settled, which the window builds the reader's mount from.
    #[must_use]
    pub fn opds_reader_position(&self) -> OpdsReadingPosition {
        self.opds_library.reader_position
    }

    /// The serial of the Read that opened the book the reader shows (design D4,
    /// fix for PR #1166): every Read that opens a book takes the next one, so
    /// the window shows the reader's slot again for a serial it has not shown
    /// yet and leaves a screen that took the slot alone when only the position
    /// the core settled changed. `0` while no Read has opened a book.
    #[must_use]
    pub fn opds_reader_serial(&self) -> u64 {
        self.opds_library.reader_serial
    }

    /// Record the position a reader reported for the book it has open (design
    /// D8): the local document carries it at once, and its `KOSync` upload
    /// waits for the idle window.
    ///
    /// A report that names no open book records nothing, so a frame the window
    /// sent as the reader closed never records a position for a book that is
    /// gone. A report of a place other than the one the book opened at is the
    /// reading moving (fix for PR #1166): a `KOSync` answer that lands after it
    /// then settles nothing, because the reader already left the place the
    /// answer would move it to.
    pub fn record_opds_reader_position(&mut self, position: OpdsReadingPosition, percentage: f64) {
        let Some(open) = self.opds_library.reader.as_ref() else {
            return;
        };
        let book_id = open.book_id.clone();
        let format = open.format;
        let record = LocalProgress {
            partial_md5: open.partial_md5.clone(),
            percentage: percentage.clamp(0.0, 1.0),
            epub_spine_idx: position.spine_idx().map(|idx| idx as u64),
            epub_scroll_fraction: position.scroll_fraction(),
            page_index: position.page_index().map(|idx| idx as u64),
            updated_at_unix: unix_now(),
        };
        self.opds_library.reader_moved |= position != self.opds_library.reader_position;
        self.record_opds_reading_progress(&book_id, format, &record, Instant::now());
    }

    /// Report a book this press could not open: the reason reaches the user in
    /// the toast a failed catalog load raises, not in a log the window's reader
    /// never shows (change `add-opds-ebook-reader`, review fix for PR #1166,
    /// finding 15). The press itself returns, so the reader the window already
    /// shows stays as it was.
    fn report_opds_read_failure(&mut self, error: &OpdsError) {
        self.flash(
            format!("Could not open the book: {error}"),
            ToastSeverity::Warning,
        );
    }

    /// Store the display preferences the reader's controls changed (design D3):
    /// the `[reader]` values the reader paints with become the ones the next
    /// book this window opens, and the next launch, read a book at.
    ///
    /// The save writes `[reader]` alone, as every other per-screen save does, so
    /// a snapshot this window loaded earlier never puts another client's tables
    /// back over it. A failed save is reported and otherwise ignored: the
    /// reading keeps the preference it already paints with.
    pub fn save_opds_reader_settings(&mut self, settings: ReaderSettings) {
        let cfg = {
            let mut config = self
                .config
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            config.reader = settings.clamped();
            config.clone()
        };
        if let Err(error) =
            crate::app::config::save_config_section(&cfg, mbv_config::ConfigSection::Reader)
        {
            tracing::warn!(
                name: "config.save.failed",
                target: "config",
                error = %error,
                "config save failed"
            );
        }
    }
}

/// The instant this device recorded a position, in Unix seconds: the stamp
/// `KOSync` settles which of two records is newer by.
fn unix_now() -> i64 {
    let Ok(since) = SystemTime::now().duration_since(UNIX_EPOCH) else {
        return 0;
    };
    i64::try_from(since.as_secs()).unwrap_or(i64::MAX)
}
