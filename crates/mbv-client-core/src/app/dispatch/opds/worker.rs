//! The OPDS Service's fetch workers (change `add-opds-ebook-reader`, review fix
//! for PR #1166, finding 5): every catalog request, the book download, the book
//! file the reader opens, and the `KOSync` record it opens at run here, off the
//! core thread, and report one completion the Client's tick drains.
//!
//! A completion is fenced twice: by the Service setup generation it was issued
//! under, and by the request serial the browse session or the reading state
//! holds for it. A replaced or removed Service, a request the user has already
//! left, and a page whose feed has changed all commit nothing, so a late answer
//! never overwrites the state a newer one produced. What a completion still does
//! in every one of those cases is retire its request's mark, which
//! [`crate::app::dispatch::opds::catalog`] does before it fences anything.
//!
//! One request and its answer are one type. [`OpdsRequest`] names what an intent
//! asks for, and [`OpdsReply`] carries that request's own answer in the variant
//! the request named, so an applier cannot be handed an answer of another kind
//! and no applier needs a wildcard arm.
//!
//! Every job answers exactly one completion, whatever happens to it
//! (finding 5): a catalog request the Service cannot serve, a job that panics,
//! and a thread the process cannot start all answer their own request with an
//! error, because a mark left set by a worker that died never comes off. The
//! release profile unwinds — `Cargo.toml` sets no `panic = "abort"` — so a panic
//! is caught here rather than aborting the process.
//!
//! [`run_opds_job`] is the whole of a worker: it is what the production seam
//! runs on a thread ([`spawn_opds_job`]), and what a test's own seam runs on the
//! test's thread, so the production path and every test share one body.
//!
//! The book cache opens here too (finding 7): the first job that needs it creates
//! and scans the directory on a worker, and every later job shares that instance,
//! so no core-thread step waits for the cache's own lock or touches its
//! directory.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use mbv_core::service_runtime::SetupGeneration;
use mbv_opds::books_feed::{ALL_BOOKS_HOPS, AllBooksStep};
use mbv_opds::{BookCache, BookFormat, KosyncProgress, OpdsClient, OpdsError, OpdsFeed};

use crate::app::LibEvent;

use crate::app::state::opds_library::{BookCacheHandle, OpdsPublishGate, OpdsReaderBook, fnv1a};

/// The worker seam (change `add-opds-ebook-reader`, review fix for PR #1166,
/// finding 5): a job handed to a worker, with the channel its one completion
/// rides. Production builds it over [`spawn_opds_job`]; a test installs
/// [`run_opds_job`] itself, so every intent answers at once with no thread and
/// no wait.
pub(in crate::app) type OpdsWorker =
    Box<dyn Fn(OpdsJob, crate::app::inbox::FamilySender<LibEvent>) + Send>;

/// One request a worker answers.
#[derive(Debug, Clone)]
pub(in crate::app) enum OpdsRequest {
    /// The entry ask of the whole catalog: `/opds`, and the book feed it names,
    /// followed over at most [`mbv_opds::books_feed::ALL_BOOKS_HOPS`]
    /// navigation links (change `add-opds-ebook-reader`, design D4). One job,
    /// so a launch asks its server once for the catalog and lands the first
    /// page with the same answer.
    Catalog,
    /// One page of the catalog walk.
    Page {
        /// The page's own `rel="next"` URL.
        url: String,
    },
    /// One book for the reader: the file the cache holds, or the download of
    /// the acquisition link, and the bytes a reader paints.
    Read(OpdsReadAsk),
    /// The reading position one book opens at (design D8): the server's
    /// `KOSync` record of the book's document, which the core settles against
    /// the position this device recorded.
    Reconcile(OpdsReconcileAsk),
}

/// The feed a catalog walk starts at (change `add-opds-ebook-reader`, design
/// D4): the URL it was fetched from, which the walk's loop guard remembers, and
/// the feed itself, whose first page publishes with it.
#[derive(Debug)]
pub(in crate::app) struct OpdsCatalogStart {
    /// The URL of the feed that holds the whole catalog.
    pub(in crate::app) url: String,
    /// That feed's first page.
    pub(in crate::app) feed: OpdsFeed,
}

/// One book the reader asks for.
#[derive(Debug, Clone)]
pub(in crate::app) struct OpdsReadAsk {
    /// The book's stable catalog id.
    pub(in crate::app) book_id: String,
    /// The title the reader's toolbar paints.
    pub(in crate::app) title: String,
    /// The format the bytes open as.
    pub(in crate::app) format: BookFormat,
    /// The cache key the book's file lives under.
    pub(in crate::app) key: String,
    /// The acquisition link a cache miss downloads, `None` while the feed
    /// offers no such link: only a cached file opens the book then.
    pub(in crate::app) href: Option<String>,
    /// The bounded book cache the file lives in, opened by the worker that first
    /// needs it.
    pub(in crate::app) cache: BookCacheHandle,
    /// The gate this book's download publishes through: a Service replaced or
    /// removed before it publishes leaves the cache purged.
    pub(in crate::app) publish: Arc<OpdsPublishGate>,
}

/// One book whose reading position is settled against `KOSync` (design D8): the
/// identity its answer names the book by, and the document the server keeps the
/// record under — the book's `KOReader` partial MD5, measured by the worker that
/// opened it.
#[derive(Debug, Clone)]
pub(in crate::app) struct OpdsReconcileAsk {
    /// The book's stable catalog id.
    pub(in crate::app) book_id: String,
    /// The format the book was opened in.
    pub(in crate::app) format: BookFormat,
    /// The book file's `KOReader` partial MD5.
    pub(in crate::app) document: String,
}

/// One worker's job: the identity its completion is fenced by, what was asked,
/// and the committed client that answers it.
pub(in crate::app) struct OpdsJob {
    /// The Service setup generation the request was issued under: a completion
    /// a replaced or removed Service outlived commits nothing.
    pub(in crate::app) generation: SetupGeneration,
    /// The request's serial within its slot, which the browse session or the
    /// reading state holds until the answer lands.
    pub(in crate::app) request: u64,
    /// What the caller asked for, carried back so the answer commits without the
    /// core keeping a second copy of the request.
    pub(in crate::app) asked: OpdsRequest,
    /// The committed client, `None` while the Service holds no connection.
    pub(in crate::app) client: Option<OpdsClient>,
}

/// The answer one worker sends: the fenced identity, the request it answers, and
/// the reply that commits it. It rides [`LibEvent`], whose enum is public, so the
/// type is too; its fields stay the App's own.
#[derive(Debug)]
pub struct OpdsCompletion {
    /// The generation the request was issued under.
    pub(in crate::app) generation: SetupGeneration,
    /// The request's serial.
    pub(in crate::app) request: u64,
    /// The answer, in the variant the request named.
    pub(in crate::app) reply: OpdsReply,
}

/// One request's answer, in the variant that request named (change
/// `add-opds-ebook-reader`, review fix for PR #1166, finding 5): an applier reads
/// the payload of one variant, so an answer can never be applied to a request of
/// another kind.
#[derive(Debug)]
pub(in crate::app) enum OpdsReply {
    /// The feed that holds the whole catalog, and its first page.
    Catalog(Result<OpdsCatalogStart, OpdsError>),
    /// One page of the catalog walk.
    Page(Result<OpdsFeed, OpdsError>),
    /// One book, opened.
    Read(Result<OpdsReaderBook, OpdsError>),
    /// One book's `KOSync` record, and the book it belongs to.
    Reconcile(OpdsReconciled),
}

/// One reconciliation's answer (design D8): the book it names and the server's
/// record of it, `Err` when the endpoint could not be asked and `Ok(None)` when
/// it holds no record. Either one leaves the position this device recorded in
/// charge.
#[derive(Debug)]
pub(in crate::app) struct OpdsReconciled {
    /// The book's stable catalog id.
    pub(in crate::app) book_id: String,
    /// The format the book was opened in.
    pub(in crate::app) format: BookFormat,
    /// The server's record, or the reason it could not be read.
    pub(in crate::app) remote: Result<Option<KosyncProgress>, OpdsError>,
}

impl OpdsReply {
    /// The reply a request that never got an answer names: the request's own
    /// variant, carrying `error`.
    #[must_use]
    pub(in crate::app) fn failed(request: &OpdsRequest, error: OpdsError) -> Self {
        match request {
            OpdsRequest::Catalog => Self::Catalog(Err(error)),
            OpdsRequest::Page { .. } => Self::Page(Err(error)),
            OpdsRequest::Read(_) => Self::Read(Err(error)),
            OpdsRequest::Reconcile(ask) => Self::Reconcile(OpdsReconciled {
                book_id: ask.book_id.clone(),
                format: ask.format,
                remote: Err(error),
            }),
        }
    }
}

/// The production seam: one thread per job, which exits after its one
/// completion. A thread that cannot send — the Client is gone — exits all the
/// same.
///
/// A job that panics answers its request with an error instead of dying
/// silently, and a thread the process cannot start answers the same way: a spawn
/// failure would otherwise panic the core thread that asked, and a completion
/// that never arrives would leave its mark set for good (change
/// `add-opds-ebook-reader`, review fix for PR #1166, finding 5).
pub(in crate::app) fn spawn_opds_job(job: OpdsJob, tx: crate::app::inbox::FamilySender<LibEvent>) {
    let unanswered = tx.clone();
    let generation = job.generation;
    let request = job.request;
    let asked = job.asked.clone();
    let spawned = std::thread::Builder::new()
        .name("mbv-opds".to_owned())
        .spawn(move || {
            let completion = run_opds_job(&job);
            let _ = tx.send(LibEvent::Opds(Box::new(completion)));
        });
    if let Err(error) = spawned {
        let completion = OpdsCompletion {
            generation,
            request,
            reply: OpdsReply::failed(
                &asked,
                OpdsError::Worker {
                    detail: format!("no worker thread could start: {error}"),
                },
            ),
        };
        let _ = unanswered.send(LibEvent::Opds(Box::new(completion)));
    }
}

/// Run one job to its completion, exactly as a worker thread does.
pub(in crate::app) fn run_opds_job(job: &OpdsJob) -> OpdsCompletion {
    let reply = settle(&job.asked, || fetch(job));
    OpdsCompletion {
        generation: job.generation,
        request: job.request,
        reply,
    }
}

/// One job's reply, or the error its panic answers in its place (change
/// `add-opds-ebook-reader`, review fix for PR #1166, finding 5): a worker that
/// dies without answering leaves its request's mark set for ever, so the panic
/// answers the same request with an error the drain retires.
pub(in crate::app) fn settle(asked: &OpdsRequest, body: impl FnOnce() -> OpdsReply) -> OpdsReply {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(body)).unwrap_or_else(|_| {
        OpdsReply::failed(
            asked,
            OpdsError::Worker {
                detail: "the request panicked".to_owned(),
            },
        )
    })
}

/// The request one job makes.
fn fetch(job: &OpdsJob) -> OpdsReply {
    match &job.asked {
        OpdsRequest::Catalog => OpdsReply::Catalog(catalog_start(job)),
        OpdsRequest::Page { url } => {
            OpdsReply::Page(client(job).and_then(|client| client.fetch_feed(url)))
        }
        OpdsRequest::Read(ask) => OpdsReply::Read(read_book(job, ask)),
        OpdsRequest::Reconcile(ask) => OpdsReply::Reconcile(reconciled(job, ask)),
    }
}

/// The client one job requests through. A Service that holds no connection
/// answers [`OpdsError::NotFound`]: no request was sent, so nothing answered.
fn client(job: &OpdsJob) -> Result<&OpdsClient, OpdsError> {
    job.client.as_ref().ok_or(OpdsError::NotFound)
}

/// The feed that holds the whole catalog (change `add-opds-ebook-reader`, design
/// D4): `/opds` when it holds books itself, else the book feed its navigation
/// links name, followed by [`all_books_step`] over at most [`ALL_BOOKS_HOPS`]
/// links and never by a URL this walk builds. A catalog whose root names no book
/// feed within that bound fails, because a fragment of it would be a lie on the
/// tree.
fn catalog_start(job: &OpdsJob) -> Result<OpdsCatalogStart, OpdsError> {
    let client = client(job)?;
    let mut url = client.root_url();
    let mut feed = client.fetch_root_feed()?;
    let mut visited = std::collections::HashSet::new();
    visited.insert(url.clone());
    for hops in 0..=ALL_BOOKS_HOPS {
        match mbv_opds::books_feed::all_books_step(&feed) {
            Some(AllBooksStep::Here) => return Ok(OpdsCatalogStart { url, feed }),
            Some(AllBooksStep::Follow(href)) if hops < ALL_BOOKS_HOPS => {
                if !visited.insert(href.clone()) {
                    break;
                }
                url.clone_from(&href);
                feed = client.fetch_feed(&href)?;
            }
            Some(AllBooksStep::Follow(_)) | None => break,
        }
    }
    Err(OpdsError::NotFound)
}

/// One book's `KOSync` record (design D8): the server's own answer to the
/// document the ask names. A Service that holds no connection, an endpoint that
/// fails, and a server that keeps no record all leave the position this device
/// recorded in charge, so the book opens at it.
fn reconciled(job: &OpdsJob, ask: &OpdsReconcileAsk) -> OpdsReconciled {
    OpdsReconciled {
        book_id: ask.book_id.clone(),
        format: ask.format,
        remote: client(job).and_then(|client| client.get_progress(&ask.document)),
    }
}

/// One book: the file the cache holds, else the download of the acquisition link
/// published into it, and the bytes and `KOReader` partial MD5 a reader opens.
///
/// The cache opens here (change `add-opds-ebook-reader`, review fix for PR #1166,
/// finding 7), so the first Read of a session creates and scans no directory on
/// the core thread.
fn read_book(job: &OpdsJob, ask: &OpdsReadAsk) -> Result<OpdsReaderBook, OpdsError> {
    let cache = ask.cache.open()?;
    let path = match cache.get(&ask.key, ask.format) {
        Some(cached) => cached,
        None => download(job, ask, &cache)?,
    };
    let bytes = std::fs::read(&path)?;
    // The book's `KOSync` identity comes from the bytes the reader opens, so no
    // second read of the file stands between Read and the first page.
    let partial_md5 = mbv_opds::koreader_partial_md5(&bytes);
    Ok(OpdsReaderBook {
        book_id: ask.book_id.clone(),
        title: ask.title.clone(),
        format: ask.format,
        bytes: Arc::new(bytes),
        partial_md5,
    })
}

/// Download the acquisition link `ask` names and move it into the cache. A
/// download that fails leaves no temporary file and no cache entry.
fn download(job: &OpdsJob, ask: &OpdsReadAsk, cache: &BookCache) -> Result<PathBuf, OpdsError> {
    let href = ask.href.as_deref().ok_or(OpdsError::NotFound)?;
    let temporary = download_file(cache.root(), &ask.book_id, ask.format, job.request);
    let downloaded = client(job)
        .and_then(|client| client.download_book(href, &temporary))
        .and_then(|()| publish(ask, cache, &temporary));
    // The file is inside the cache now, whether the move landed or not; the
    // temporary file is never the cache's answer.
    let _ = std::fs::remove_file(&temporary);
    downloaded
}

/// Move one download into the cache through the Service generation's gate
/// (change `add-opds-ebook-reader`, review fix for PR #1166, finding 9): a claim
/// the purge already cancelled publishes nothing, and the claim holds the gate
/// while the file moves, so that purge waits for the move instead of racing it.
pub(in crate::app) fn publish(
    ask: &OpdsReadAsk,
    cache: &BookCache,
    temporary: &Path,
) -> Result<PathBuf, OpdsError> {
    let _publishing = ask.publish.claim().ok_or(OpdsError::Cancelled)?;
    cache.put_file(&ask.key, ask.format, temporary)
}

/// The file one request streams a download into: inside the cache root, named
/// after the request so two workers never write one file, and removed whether
/// the download published or failed.
#[must_use]
fn download_file(root: &Path, book_id: &str, format: BookFormat, request: u64) -> PathBuf {
    root.join(format!(
        "download-{request:016x}-{:016x}.{}.tmp",
        fnv1a(book_id),
        format.slug()
    ))
}
