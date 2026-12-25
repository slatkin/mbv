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
//! Uploads are debounced through [`crate::app::state::opds_library::KOSYNC_UPLOAD_IDLE`]:
//! [`App::record_opds_reading_progress`] queues the newest position, and
//! [`App::flush_due_opds_kosync_uploads`] — fired with the Client's tick clock —
//! pushes it once the window passes. A chapter change, a page jump, or a close
//! calls [`App::flush_opds_kosync_uploads`] instead, which pushes at once.

use crate::app::App;
use crate::app::dispatch::opds::download::opds_book_key;
use crate::app::state::opds_library::{KOSYNC_DEVICE, kosync_device_id, kosync_position_token};
use mbv_opds::{BookFormat, KosyncProgress, KosyncStatus, LocalProgress, ReconcileResult};
use std::time::Instant;

impl App {
    /// The position the reader of `book_id` opens at, once this device's record
    /// and the server's are settled (design D8).
    ///
    /// The book file's `KOReader` partial MD5 is the identity `KOSync` syncs by,
    /// so it is measured from the cached download; without a cached file the
    /// recorded position's own checksum names the document, which is the only
    /// identity a book purged from the cache still has. A server whose probe
    /// answered no `KOSync`, or an endpoint that fails, leaves the local record
    /// in charge.
    ///
    /// The newer record wins: a server record written later is saved locally and
    /// returned for the reader to jump to, and a local record the server has not
    /// seen is kept and queued for upload.
    pub fn reconcile_opds_reading_position(
        &mut self,
        book_id: &str,
        format: BookFormat,
    ) -> ReconcileResult {
        self.opds_library.ensure_books();
        self.opds_library.ensure_progress();
        let local = self
            .opds_library
            .progress
            .as_ref()
            .and_then(|store| store.get(book_id, format));
        let document = self.opds_reading_document(book_id, format, local.as_ref());
        let remote = self.opds_remote_progress(document.as_deref());
        let result = mbv_opds::ReadingProgressStore::reconcile(local.as_ref(), remote.as_ref());
        match &result {
            ReconcileResult::UseRemote(position) => {
                self.save_opds_reading_position(book_id, format, position);
            }
            ReconcileResult::PushLocal(position) => self.queue_opds_kosync_upload(position),
            ReconcileResult::UseLocal(_) | ReconcileResult::Default => {}
        }
        result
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

    /// Push the pending position once its idle window has passed at `now`. The
    /// Client's tick calls this; a window that has not passed leaves the
    /// position waiting.
    pub fn flush_due_opds_kosync_uploads(&mut self, now: Instant) {
        if let Some(body) = self.opds_library.uploads.take_due(now) {
            self.spawn_opds_kosync_upload(body);
        }
    }

    /// The `KOReader` partial MD5 of the cached book, or the checksum the
    /// recorded position carries when the cache no longer holds the file.
    fn opds_reading_document(
        &self,
        book_id: &str,
        format: BookFormat,
        local: Option<&LocalProgress>,
    ) -> Option<String> {
        let cached = self
            .opds_library
            .books
            .as_ref()
            .and_then(|cache| cache.get(&opds_book_key(book_id, format), format));
        match cached {
            Some(path) => mbv_opds::koreader_partial_md5(&path).ok(),
            None => local
                .map(|record| record.partial_md5.clone())
                .filter(|document| !document.is_empty()),
        }
    }

    /// The server's record for `document`, or `None` when the Service is not
    /// connected, the server answered no `KOSync`, or the read failed: every
    /// one of those leaves the local position in charge.
    fn opds_remote_progress(&self, document: Option<&str>) -> Option<KosyncProgress> {
        if self.opds_runtime.kosync != KosyncStatus::Available {
            return None;
        }
        let document = document?;
        let client = self.opds_runtime.gate.committed.as_ref()?;
        client.get_progress(document).ok().flatten()
    }

    /// Write one position to the local document, reporting a document that
    /// cannot be written without disturbing the reading.
    fn save_opds_reading_position(
        &self,
        book_id: &str,
        format: BookFormat,
        position: &LocalProgress,
    ) {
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
        std::thread::spawn(move || {
            if let Err(error) = client.put_progress(&body) {
                tracing::warn!(name: "opds.kosync.upload.failed", target: "opds", error = %error, "could not upload the OPDS reading position");
            }
        });
    }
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
