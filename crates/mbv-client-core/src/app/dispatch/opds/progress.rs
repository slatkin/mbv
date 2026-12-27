//! OPDS reading progress and its `KOSync` reconciliation (change
//! `add-opds-ebook-reader`, task 5.2, design D8): the position a book opens at,
//! the positions this device records while reading, and the uploads they
//! produce.
//!
//! Progress is local first and `KOSync` second. The document is written on
//! every position, so reading it back never depends on the server, and the
//! server only settles which of two records is newer. Nothing here fails a
//! reading: an unreachable `KOSync` endpoint, or a server without one, leaves
//! the local position in charge (`mbv-opds` design D8).
//!
//! The server's record is asked for on a worker
//! ([`crate::app::dispatch::opds::worker`]), never on the core thread: the book
//! opens at the position this device recorded and the worker's answer moves the
//! mount when the server's record is the newer one. A slow endpoint therefore
//! costs the book nothing. A reading that moved before the answer landed keeps
//! its own place (fix for PR #1166): the reader reports its first movement at
//! once, and a record read before that report settles nothing.
//!
//! Uploads are debounced through [`crate::app::state::opds_library::KOSYNC_UPLOAD_IDLE`]:
//! [`App::record_opds_reading_progress`] queues the newest position, and
//! [`App::flush_due_opds_kosync_uploads`] — fired with the Client's tick clock —
//! pushes it once the window passes. A chapter change, a page jump, or a close
//! calls [`App::flush_opds_kosync_uploads`] instead, which pushes at once, and
//! the Client's exit calls [`App::flush_opds_kosync_uploads_at_exit`], which
//! pushes whatever still waits and waits for it within the quit's own timeout.

use crate::app::App;
use crate::app::dispatch::opds::worker::{OpdsJob, OpdsReconcileAsk, OpdsReconciled, OpdsRequest};
use crate::app::state::opds_library::{
    KOSYNC_DEVICE, OpdsOpening, OpdsReadingPosition, kosync_device_id, kosync_position_token,
};
use mbv_opds::{
    BookFormat, KosyncProgress, KosyncStatus, LocalProgress, OpdsClient, ReconcileResult,
};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

impl App {
    /// The position the open book's reading starts at (design D8), settled
    /// against the server's record by [`App::apply_opds_reconcile`].
    ///
    /// This device's record answers at once, so the book opens where the reader
    /// left it whether or not the server answers at all. A book this device
    /// recorded no position in opens at its start.
    pub(in crate::app) fn opds_recorded_position(
        &mut self,
        book_id: &str,
        format: BookFormat,
    ) -> OpdsReadingPosition {
        self.opds_library.ensure_progress();
        self.opds_library
            .progress
            .as_ref()
            .and_then(|store| store.get(book_id, format))
            .map_or_else(OpdsReadingPosition::default, |record| {
                reading_position_of(&record)
            })
    }

    /// Ask a worker for the open book's `KOSync` record (design D8): the one
    /// read of the book told the core the document identity `KOSync` keys its
    /// progress by, so the ask needs nothing of the cache.
    ///
    /// Nothing is asked when the server does not sync progress or the Service
    /// holds no connection: this device's record is then the whole answer, and
    /// the reader already shows it.
    pub(in crate::app) fn settle_opds_reading_position(&mut self) {
        if self.opds_runtime.kosync != KosyncStatus::Available {
            return;
        }
        let Some(client) = self.opds_runtime.gate.committed.clone() else {
            return;
        };
        let Some(book) = self.opds_library.reader.as_ref() else {
            return;
        };
        self.opds_library.next_read_request += 1;
        let request = self.opds_library.next_read_request;
        let ask = OpdsReconcileAsk {
            book_id: book.book_id.clone(),
            format: book.format,
            document: book.partial_md5.clone(),
        };
        self.opds_library.reconciling = Some(OpdsOpening {
            request,
            book_id: ask.book_id.clone(),
            format: ask.format,
        });
        (self.opds_runtime.worker)(
            OpdsJob {
                generation: self.opds_runtime.generation(),
                request,
                asked: OpdsRequest::Reconcile(ask),
                client: Some(client),
            },
            self.channels.lib_tx.clone(),
        );
    }

    /// Apply the record a worker read (design D8): the newer of this device's
    /// position and the server's is the one the book opens at.
    ///
    /// A server record written later is saved locally and moves the mount; a
    /// local record the server has not seen is queued for upload. An answer a
    /// failed read produced, or one for a book the window has closed, settles
    /// nothing: the position on display stays. Neither does an answer that
    /// lands after the reading moved (fix for PR #1166): the reader has already
    /// left the place the answer would settle, and the position it reported is
    /// the one the local document and its own upload carry.
    pub(in crate::app) fn apply_opds_reconcile(&mut self, answered: OpdsReconciled) {
        let OpdsReconciled {
            book_id,
            format,
            remote,
        } = answered;
        let open = self
            .opds_library
            .reader
            .as_ref()
            .is_some_and(|book| book.book_id == book_id && book.format == format);
        if !open {
            return;
        }
        if self.opds_library.reader_moved {
            tracing::debug!(name: "opds.kosync.progress.moved", target: "opds", "left the reading where its reader moved it");
            return;
        }
        let remote = match remote {
            Ok(remote) => remote,
            Err(error) => {
                tracing::debug!(name: "opds.kosync.progress.unread", target: "opds", error = %error, "could not read the OPDS reading position");
                None
            }
        };
        self.opds_library.ensure_progress();
        let local = self
            .opds_library
            .progress
            .as_ref()
            .and_then(|store| store.get(&book_id, format));
        match mbv_opds::ReadingProgressStore::reconcile(local.as_ref(), remote.as_ref()) {
            ReconcileResult::UseRemote(position) => {
                self.save_opds_reading_position(&book_id, format, &position);
                self.opds_library.reader_position = reading_position_of(&position);
            }
            ReconcileResult::PushLocal(position) => self.queue_opds_kosync_upload(&position),
            ReconcileResult::UseLocal(_) | ReconcileResult::Default => {}
        }
    }

    /// Record one reading position and queue it for upload.
    ///
    /// The local document is written first, so a Client that closes before the
    /// upload flushes still opens the book where the reader left it. A position
    /// inside the idle window replaces the one already waiting: the server
    /// receives the newest position once the reader stops, never each step.
    pub fn record_opds_reading_progress(
        &mut self,
        book_id: &str,
        format: BookFormat,
        position: &LocalProgress,
        now: Instant,
    ) {
        self.save_opds_reading_position(book_id, format, position);
        if self.opds_runtime.kosync != KosyncStatus::Available || position.partial_md5.is_empty() {
            return;
        }
        self.opds_library
            .uploads
            .enqueue(kosync_body(position), now);
    }

    /// Push the pending position now: the flush a chapter change, a page jump,
    /// or a reader close asks for.
    pub fn flush_opds_kosync_uploads(&mut self) {
        if let Some(body) = self.opds_library.uploads.take() {
            self.spawn_opds_kosync_upload(body);
        }
    }

    /// Push the pending position and wait for the push, within `budget`: the
    /// flush the Client's exit boundary asks for, so a position the reader left
    /// moments before the quit still reaches the server. The upload runs off
    /// this thread, as every other one does, and the wait never outlives
    /// `budget`, so an endpoint that does not answer cannot hang the quit. A
    /// Client whose Service holds no committed connection has nothing to carry
    /// the position, which then stays in the local document alone.
    pub(in crate::app) fn flush_opds_kosync_uploads_at_exit(&mut self, budget: Duration) {
        let Some(client) = self.opds_runtime.gate.committed.clone() else {
            return;
        };
        let Some(body) = self.opds_library.uploads.take() else {
            return;
        };
        if push_kosync_body(client, body).recv_timeout(budget).is_err() {
            tracing::warn!(name: "opds.kosync.upload.unfinished", target: "opds", timeout_seconds = budget.as_secs(), "the exit outlasted the OPDS reading position's upload");
        }
    }

    /// Push the pending position once its idle window has passed at `now`. The
    /// Client's tick calls this; a window that has not passed leaves the
    /// position waiting.
    pub fn flush_due_opds_kosync_uploads(&mut self, now: Instant) {
        if let Some(body) = self.opds_library.uploads.take_due(now) {
            self.spawn_opds_kosync_upload(body);
        }
    }

    /// Write one position to the local document, reporting a document that
    /// cannot be written without disturbing the reading.
    ///
    /// The store opens here when nothing opened it yet (change
    /// `add-opds-ebook-reader`, review fix for PR #1166, finding 16): a Client
    /// that opened no book still writes the position a reader reports, so no
    /// report is dropped because a different step was expected to open it.
    fn save_opds_reading_position(
        &mut self,
        book_id: &str,
        format: BookFormat,
        position: &LocalProgress,
    ) {
        self.opds_library.ensure_progress();
        let Some(store) = self.opds_library.progress.as_ref() else {
            return;
        };
        if let Err(error) = store.put(book_id, format, position) {
            tracing::warn!(name: "opds.progress.save.failed", target: "opds", error = %error, "could not save the OPDS reading position");
        }
    }

    /// Queue `position` for upload behind the idle timer, when the server syncs
    /// progress at all.
    fn queue_opds_kosync_upload(&mut self, position: &LocalProgress) {
        if self.opds_runtime.kosync != KosyncStatus::Available || position.partial_md5.is_empty() {
            return;
        }
        self.opds_library
            .uploads
            .enqueue(kosync_body(position), Instant::now());
    }

    /// Hand `body` to a worker, or put it back when no client is committed to
    /// carry it: a Service whose connection is not up yet uploads on a later
    /// flush instead of losing the position.
    fn spawn_opds_kosync_upload(&mut self, body: KosyncProgress) {
        let Some(client) = self.opds_runtime.gate.committed.clone() else {
            self.opds_library.uploads.requeue(body);
            return;
        };
        let _ = push_kosync_body(client, body);
    }
}

/// Upload `body` on its own thread, as every `KOSync` push does, and answer the
/// receiver that reports the push's completion: the network never touches the
/// core thread, and a caller that waits for the answer passes the deadline.
fn push_kosync_body(client: OpdsClient, body: KosyncProgress) -> Receiver<()> {
    let (done, pushed) = mpsc::channel();
    std::thread::spawn(move || {
        if let Err(error) = client.put_progress(&body) {
            tracing::warn!(name: "opds.kosync.upload.failed", target: "opds", error = %error, "could not upload the OPDS reading position");
        }
        let _ = done.send(());
    });
    pushed
}

/// The `KOSync` body one recorded position uploads (design D8): the document's
/// partial MD5, the position token, the book's completion, this Client's stable
/// identity, and the instant the position was taken.
#[must_use]
fn kosync_body(position: &LocalProgress) -> KosyncProgress {
    KosyncProgress {
        document: position.partial_md5.clone(),
        progress: kosync_position_token(position),
        percentage: position.percentage,
        device: KOSYNC_DEVICE.to_owned(),
        device_id: kosync_device_id(),
        timestamp: position.updated_at_unix,
    }
}

/// The reading position one recorded position names (design D8): its page for a
/// page book, its chapter and scroll fraction for an EPUB, and the share of the
/// whole book it reports through for a record that names neither — a server
/// record whose token this build reads no place from, which the reader resolves
/// into a chapter or page once it has measured the book.
///
/// A record that names no place never opens its book at the start: the
/// percentage it carries is where the reading is, and a record that carries a
/// percentage of nothing read names the top of the book itself.
#[must_use]
fn reading_position_of(position: &LocalProgress) -> OpdsReadingPosition {
    match (position.page_index, position.epub_spine_idx) {
        (Some(page), _) => OpdsReadingPosition::page(usize::try_from(page).unwrap_or(usize::MAX)),
        (None, Some(spine)) => OpdsReadingPosition::Chapter {
            spine_idx: usize::try_from(spine).unwrap_or(usize::MAX),
            scroll_fraction: position.epub_scroll_fraction.unwrap_or(0.0),
        },
        (None, None) => OpdsReadingPosition::fraction(position.percentage),
    }
}
