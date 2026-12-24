//! The book resource host (design D6 of `add-opds-ebook-reader`): the one
//! thread that holds the book a reader has open and answers the
//! `mbv-book://` requests the window's images raise.
//!
//! Rasterizing a PDF page outlasts a frame, so no request is answered where it
//! was made. The window's net provider parses the URL and hands the request
//! here; the host's thread answers it through the request's reply edge:
//!
//! ```text
//! mbv-book://localhost/{session_id}/res/{percent_encoded_zip_path}
//! mbv-book://localhost/{session_id}/page/{page_idx}/{scale_bp}
//! ```
//!
//! The first names a resource of an EPUB or CBZ container, the second a page of
//! a PDF — rasterized at `scale_bp` basis points, of which 10000 is 1.0x — or of
//! a CBZ, as the archive stores it. A request whose session the host has moved
//! past answers empty: that one answer is what clears the URL's pending image
//! entry in Blitz, so it never leaks (gap G8). A dropped answer would leak it.

use std::borrow::Cow;
use std::collections::VecDeque;
use std::io;
use std::sync::mpsc::{self, Receiver, SendError, Sender, TryRecvError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};

use bytes::Bytes;
use mbv_ebook::epub::EpubBook;
use mbv_ebook::{CbzBook, EbookError, PdfBook, PdfPageInfo};
use mbv_opds::BookFormat;
use num_traits::ToPrimitive as _;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};

mod lru;

#[cfg(test)]
mod tests;

use lru::Lru;

/// The scheme and host every `mbv-book` URL names (D6).
const SCHEME_HOST: &str = "mbv-book://localhost";

/// The resource entries the host keeps: a chapter or a page image is a few
/// hundred kilobytes, and a reader asks for the same handful again as it
/// scrolls (D6).
const RESOURCE_CACHE: usize = 16;

/// The rendered pages the host keeps: twelve rasterized PDF pages at a readable
/// zoom is 15–30 MiB, and a reader that prefetches its neighbours never evicts
/// the page it shows (D6).
const PAGE_CACHE: usize = 12;

/// The pixels one rendered page may hold: a page whose `MediaBox` is metres
/// wide would otherwise rasterize into gigabytes (D6).
const MAX_PAGE_PIXELS: f64 = 40_000_000.0;

/// The basis points in one quantized scale step: 500 is 5%, so a resize within
/// half a step keeps the page already rendered at the old zoom (D6).
const SCALE_STEP_BP: u32 = 500;

/// The basis points that spell 1.0x.
const SCALE_BP_ONE: u32 = 10_000;

/// The characters a book path leaves as themselves; every other byte is
/// escaped, so a `/` inside a resource path stays inside one URL segment.
const PATH_ENCODE: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

/// The URL of the resource at `path` in the book `session_id` has open (D6).
#[must_use]
pub fn resource_url(session_id: u64, path: &str) -> String {
    format!(
        "{SCHEME_HOST}/{session_id}/res/{}",
        utf8_percent_encode(path, PATH_ENCODE)
    )
}

/// The URL of the page at `page_idx` of the book `session_id` has open,
/// rendered at `scale_bp` basis points (D6).
#[must_use]
pub fn page_url(session_id: u64, page_idx: usize, scale_bp: u32) -> String {
    format!("{SCHEME_HOST}/{session_id}/page/{page_idx}/{scale_bp}")
}

/// The one-shot edge a book request's answer travels through: the window's net
/// provider wires it to the document's handler, and the host's thread calls it
/// exactly once, empty for a stale session or a missing path (gap G8).
pub type BookReply = Box<dyn FnOnce(Bytes) + Send>;

/// The request a `mbv-book://` URL's path names (D6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BookRoute {
    /// A resource of the open book's container, addressed by its ZIP path.
    Resource {
        /// The session whose book answers the request.
        session_id: u64,
        /// The resource's path inside the archive, percent-decoded.
        path: String,
    },
    /// A page of the open book, a PDF rasterized at the scale asked for.
    Page {
        /// The session whose book answers the request.
        session_id: u64,
        /// The page's index in the document's order.
        page_idx: usize,
        /// The zoom to rasterize at, in basis points.
        scale_bp: u32,
    },
}

impl BookRoute {
    /// The route `path` names, `None` for a path this scheme does not define:
    /// the URL's path as `Url::path` reports it, still percent-encoded.
    #[must_use]
    pub fn parse(path: &str) -> Option<Self> {
        let (session, rest) = path.strip_prefix('/')?.split_once('/')?;
        let session_id = session.parse().ok()?;
        let (kind, rest) = rest.split_once('/')?;
        match kind {
            "res" => Some(Self::Resource {
                session_id,
                path: decode(rest)?,
            }),
            "page" => {
                let (page_idx, scale_bp) = rest.split_once('/')?;
                Some(Self::Page {
                    session_id,
                    page_idx: page_idx.parse().ok()?,
                    scale_bp: scale_bp.parse().ok()?,
                })
            }
            _ => None,
        }
    }
}

/// The bytes `value` escapes, `None` when they are not UTF-8: a ZIP path that
/// no String can name is a resource this build cannot ask for.
fn decode(value: &str) -> Option<String> {
    percent_decode_str(value)
        .decode_utf8()
        .ok()
        .map(Cow::into_owned)
}

/// The nearest quantized step to `scale_bp`, in basis points (D6): a resize
/// that moves the zoom less than half a step keeps the pages already rendered.
fn quantize_scale_bp(scale_bp: u32) -> u32 {
    (scale_bp.saturating_add(SCALE_STEP_BP / 2) / SCALE_STEP_BP).max(1) * SCALE_STEP_BP
}

/// The scale the rasterizer takes for `page` at `scale_bp`: the zoom asked for,
/// reduced to the largest that keeps the page under [`MAX_PAGE_PIXELS`], so a
/// huge `MediaBox` cannot exhaust memory (D6).
fn page_scale(page: PdfPageInfo, scale_bp: u32) -> f32 {
    let asked = f64::from(scale_bp) / f64::from(SCALE_BP_ONE);
    let natural = f64::from(page.width_points) * f64::from(page.height_points);
    if natural <= 0.0 {
        return asked.to_f32().unwrap_or(1.0);
    }
    let pixels = natural * asked * asked;
    let scale = if pixels > MAX_PAGE_PIXELS {
        (MAX_PAGE_PIXELS / natural).sqrt()
    } else {
        asked
    };
    scale.to_f32().unwrap_or(1.0)
}

/// One rendered page: its index and the quantized scale it was rasterized at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PageKey {
    /// The page's index in the document's order.
    page_idx: usize,
    /// The quantized zoom, in basis points; `0` for a page whose bytes do not
    /// depend on the zoom.
    scale_bp: u32,
}

/// The container the host parsed when it opened a book (D6): the window builds
/// its reader's document from it, so no archive is read twice.
#[derive(Debug, Clone)]
pub enum ParsedBook {
    /// An EPUB: its manifest, its spine, and the resources it names.
    Epub(Arc<EpubBook>),
    /// A comic archive: its pages, in the order a reader turns them.
    Cbz(Arc<CbzBook>),
    /// A PDF: its page sizes and outline, rasterized on demand.
    Pdf(Arc<PdfBook>),
}

impl ParsedBook {
    /// Reads `bytes` as a book of `format`.
    fn open(bytes: Arc<Vec<u8>>, format: BookFormat) -> Result<Self, EbookError> {
        Ok(match format {
            BookFormat::Epub => Self::Epub(Arc::new(EpubBook::open(&bytes)?)),
            BookFormat::Cbz => Self::Cbz(Arc::new(CbzBook::open(&bytes)?)),
            BookFormat::Pdf => Self::Pdf(Arc::new(PdfBook::open(bytes)?)),
        })
    }
}

/// The book the host just opened (D6): the session every `mbv-book://` URL of
/// it carries, and the container it parsed for the reader that paints it.
#[derive(Debug, Clone)]
pub struct OpenedBook {
    /// The `mbv-book://` session the book answers on.
    pub session_id: u64,
    /// The container the host parsed.
    pub book: ParsedBook,
}

/// The book the host holds open: the bytes every read takes, and the structure
/// parsed from them once.
struct OpenBook {
    /// The container's own bytes, shared with the reader that paints the book.
    bytes: Arc<Vec<u8>>,
    /// The parsed container, shared with the reader as well.
    parsed: ParsedBook,
}

impl OpenBook {
    /// Opens `bytes` as a book of `format`, answering the container it parsed
    /// for the reader that paints it.
    fn open(bytes: Arc<Vec<u8>>, format: BookFormat) -> Result<(Self, ParsedBook), EbookError> {
        let parsed = ParsedBook::open(Arc::clone(&bytes), format)?;
        Ok((
            Self {
                bytes,
                parsed: parsed.clone(),
            },
            parsed,
        ))
    }

    /// The bytes of the resource at `path`, `None` when the container holds no
    /// such entry or the format has no resources to name.
    fn resource(&self, path: &str) -> Option<Bytes> {
        let bytes = match &self.parsed {
            ParsedBook::Epub(book) => book.read_resource(&self.bytes, path).ok()?,
            // A comic's resources are its page images, named by their path in
            // the archive.
            ParsedBook::Cbz(book) => {
                let page_idx = book.pages.iter().position(|page| page.path == path)?;
                book.read_page(&self.bytes, page_idx).ok()?
            }
            ParsedBook::Pdf(_) => return None,
        };
        Some(Bytes::from(bytes))
    }

    /// The cache key the page at `page_idx` is held under at `scale_bp`.
    fn page_key(&self, page_idx: usize, scale_bp: u32) -> PageKey {
        match &self.parsed {
            // A comic page is the archive's own image, so its bytes do not
            // depend on the zoom: keying it by scale would split one page into
            // as many entries as the reader passed zooms.
            ParsedBook::Cbz(_) => PageKey {
                page_idx,
                scale_bp: 0,
            },
            ParsedBook::Epub(_) | ParsedBook::Pdf(_) => PageKey { page_idx, scale_bp },
        }
    }

    /// The bytes of the page at `page_idx`: a PDF page rasterized at
    /// `scale_bp`, a comic page as the archive stores it.
    fn page(&self, page_idx: usize, scale_bp: u32) -> Option<Bytes> {
        match &self.parsed {
            ParsedBook::Pdf(book) => {
                let page = *book.pages.get(page_idx)?;
                let png = book
                    .render_page_png(page_idx, page_scale(page, scale_bp))
                    .ok()?;
                Some(Bytes::from(png))
            }
            ParsedBook::Cbz(book) => Some(Bytes::from(book.read_page(&self.bytes, page_idx).ok()?)),
            ParsedBook::Epub(_) => None,
        }
    }

    /// Whether the format rasterizes its pages, which is what makes an adjacent
    /// page worth rendering before the reader asks for it (D6).
    fn rasterizes(&self) -> bool {
        matches!(self.parsed, ParsedBook::Pdf(_))
    }

    /// The number of pages the book holds.
    fn page_count(&self) -> usize {
        match &self.parsed {
            ParsedBook::Epub(_) => 0,
            ParsedBook::Cbz(book) => book.page_count(),
            ParsedBook::Pdf(book) => book.page_count(),
        }
    }
}

/// The answers the host's thread has rendered, and the window's requests read
/// (D6): the bounded caches, shared so a probe and the thread see one set.
#[derive(Debug)]
struct HostState {
    /// The extracted ZIP resources, oldest first.
    resources: Lru<String, Bytes>,
    /// The rendered pages, oldest first.
    pages: Lru<PageKey, Bytes>,
}

impl HostState {
    /// Empty caches of the bounds D6 sets.
    fn new() -> Self {
        Self {
            resources: Lru::new(RESOURCE_CACHE),
            pages: Lru::new(PAGE_CACHE),
        }
    }

    /// Forgets every entry of the book that just closed: a path or a page index
    /// names another book's bytes.
    fn clear(&mut self) {
        self.resources.clear();
        self.pages.clear();
    }
}

/// One request the host's thread answers.
enum BookRequest {
    /// Open `bytes` as a book of `format`, answering the session id it answers
    /// under and the container it parsed.
    Open {
        /// The container's bytes.
        bytes: Arc<Vec<u8>>,
        /// The format those bytes open as.
        format: BookFormat,
        /// The edge the open's outcome travels through.
        reply: Sender<Result<OpenedBook, EbookError>>,
    },
    /// Close the open book, so its session answers no more.
    Close,
    /// The bytes of the resource at `path` in the book `session_id` has open.
    Resource {
        /// The session the request names.
        session_id: u64,
        /// The resource's path inside the archive.
        path: String,
        /// The edge the resource's bytes travel through.
        reply: BookReply,
    },
    /// The bytes of the page at `page_idx` in the book `session_id` has open.
    Page {
        /// The session the request names.
        session_id: u64,
        /// The page's index in the document's order.
        page_idx: usize,
        /// The zoom to rasterize at, in basis points.
        scale_bp: u32,
        /// The edge the page's bytes travel through.
        reply: BookReply,
    },
    /// Answer once every request queued before this one is answered, and drain
    /// the prefetch queue first: the barrier a caller that must know the worker
    /// is idle waits on.
    Flush {
        /// The edge the barrier reports on.
        reply: Sender<()>,
    },
    /// Stop: the last handle dropped.
    Shutdown,
}

impl BookRequest {
    /// Answers `self` with no bytes, for a request the host can no longer
    /// answer: the same answer a stale session gives, so Blitz clears the URL's
    /// pending image entry (gap G8).
    fn settle(self) {
        match self {
            Self::Resource { reply, .. } | Self::Page { reply, .. } => reply(Bytes::new()),
            Self::Open { .. } | Self::Close | Self::Flush { .. } | Self::Shutdown => {}
        }
    }
}

/// A page to render before the reader asks for it: the session and the
/// generation it was queued at, so a ticket the book or the zoom has moved past
/// is dropped instead of rendered (D6).
#[derive(Debug, Clone, Copy)]
struct Prefetch {
    /// The session the ticket was queued for.
    session_id: u64,
    /// The generation the ticket was queued at.
    generation: u64,
    /// The page's index in the document's order.
    page_idx: usize,
    /// The zoom to rasterize at, in basis points.
    scale_bp: u32,
}

/// The state the host's thread owns, and every request it answers.
struct Worker {
    /// The pages queued for rendering before the reader asks for them, drained
    /// only while no request waits (D6).
    pending: VecDeque<Prefetch>,
    /// The caches the thread fills.
    state: Arc<Mutex<HostState>>,
    /// The open book, when one is.
    book: Option<OpenBook>,
    /// The session the open book answers under, `0` when none is open.
    session_id: u64,
    /// The last session id handed out, so the next one is larger.
    opened: u64,
    /// The generation the queued prefetch tickets must match (D6).
    generation: u64,
    /// The quantized zoom the last page request named.
    scale_bp: u32,
}

impl Worker {
    /// Answers `request`, `false` when the host must stop.
    fn answer(&mut self, request: BookRequest) -> bool {
        match request {
            BookRequest::Open {
                bytes,
                format,
                reply,
            } => {
                let _ = reply.send(self.open(bytes, format));
            }
            BookRequest::Close => self.close(),
            BookRequest::Resource {
                session_id,
                path,
                reply,
            } => self.resource(session_id, path, reply),
            BookRequest::Page {
                session_id,
                page_idx,
                scale_bp,
                reply,
            } => self.page(session_id, page_idx, scale_bp, reply),
            BookRequest::Flush { reply } => {
                while self.prefetch_one() {}
                let _ = reply.send(());
            }
            BookRequest::Shutdown => return false,
        }
        true
    }

    /// Opens `bytes` as `format`, under a session id larger than every one
    /// handed out before: the new book answers, and nothing cached for the book
    /// it replaces survives.
    fn open(&mut self, bytes: Arc<Vec<u8>>, format: BookFormat) -> Result<OpenedBook, EbookError> {
        let (book, parsed) = OpenBook::open(bytes, format)?;
        self.book = Some(book);
        self.opened += 1;
        self.session_id = self.opened;
        self.forget();
        Ok(OpenedBook {
            session_id: self.session_id,
            book: parsed,
        })
    }

    /// Closes the open book, so every request naming its session answers empty.
    fn close(&mut self) {
        self.book = None;
        self.session_id = 0;
        self.forget();
    }

    /// Drops what the closed book left cached, and cancels the prefetch tickets
    /// still queued for it (D6).
    fn forget(&mut self) {
        self.state().clear();
        self.pending.clear();
        self.generation += 1;
        self.scale_bp = 0;
    }

    /// The cache state, taking a panic on another thread as no harm done: a
    /// cache entry is a copy of bytes the book still holds.
    fn state(&self) -> MutexGuard<'_, HostState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Answers the resource at `path` of the book `session_id` has open.
    fn resource(&mut self, session_id: u64, path: String, reply: BookReply) {
        if !self.answers(session_id) {
            reply(Bytes::new());
            return;
        }
        let cached = self.state().resources.get(&path).cloned();
        if let Some(bytes) = cached {
            reply(bytes);
            return;
        }
        let Some(bytes) = self.book.as_ref().and_then(|book| book.resource(&path)) else {
            reply(Bytes::new());
            return;
        };
        self.state().resources.insert(path, bytes.clone());
        reply(bytes);
    }

    /// Answers the page at `page_idx` of the book `session_id` has open, and
    /// queues its neighbours' prefetch (D6).
    fn page(&mut self, session_id: u64, page_idx: usize, scale_bp: u32, reply: BookReply) {
        if !self.answers(session_id) {
            reply(Bytes::new());
            return;
        }
        let scale_bp = quantize_scale_bp(scale_bp);
        // A new zoom makes every page rendered at the old one useless, and
        // cancels the tickets still queued for it (D6).
        if scale_bp != self.scale_bp {
            self.scale_bp = scale_bp;
            self.generation += 1;
        }
        let bytes = self.page_bytes(page_idx, scale_bp);
        if !bytes.is_empty() {
            self.prefetch_adjacent(page_idx, scale_bp);
        }
        reply(bytes);
    }

    /// Whether the book `session_id` names is the one open.
    fn answers(&self, session_id: u64) -> bool {
        self.book.is_some() && self.session_id == session_id
    }

    /// The bytes of the page at `page_idx`, from the cache or from the book.
    fn page_bytes(&self, page_idx: usize, scale_bp: u32) -> Bytes {
        let Some(book) = self.book.as_ref() else {
            return Bytes::new();
        };
        let key = book.page_key(page_idx, scale_bp);
        let cached = self.state().pages.get(&key).cloned();
        if let Some(bytes) = cached {
            return bytes;
        }
        let Some(bytes) = book.page(page_idx, scale_bp) else {
            return Bytes::new();
        };
        self.state().pages.insert(key, bytes.clone());
        bytes
    }

    /// Queues the pages either side of `page_idx`, so turning a page finds its
    /// bytes already rendered (D6).
    fn prefetch_adjacent(&mut self, page_idx: usize, scale_bp: u32) {
        let Some(book) = self.book.as_ref() else {
            return;
        };
        if !book.rasterizes() {
            return;
        }
        let count = book.page_count();
        let adjacent = [page_idx.checked_add(1), page_idx.checked_sub(1)];
        for page_idx in adjacent.into_iter().flatten() {
            if page_idx >= count {
                continue;
            }
            self.pending.push_back(Prefetch {
                session_id: self.session_id,
                generation: self.generation,
                page_idx,
                scale_bp,
            });
        }
    }

    /// Renders one queued page, or drops its ticket when the book or the zoom
    /// has moved past it (D6); `false` when nothing was queued.
    fn prefetch_one(&mut self) -> bool {
        let Some(ticket) = self.pending.pop_front() else {
            return false;
        };
        if ticket.session_id != self.session_id
            || ticket.generation != self.generation
            || ticket.scale_bp != self.scale_bp
        {
            return true;
        }
        self.page_bytes(ticket.page_idx, ticket.scale_bp);
        true
    }
}

/// The window's book resources, answered by a thread of their own (D6).
///
/// A clone is another handle on the one host: the thread lives until the last
/// handle drops.
#[derive(Debug, Clone)]
pub struct BookResourceHost {
    /// The channel to the thread, the caches it fills, and the thread itself.
    inner: Arc<HostInner>,
}

/// What every handle of one host shares.
#[derive(Debug)]
struct HostInner {
    /// The channel to the host's thread.
    requests: Sender<BookRequest>,
    /// The caches the thread fills. A handle keeps its own reference only so a
    /// test can read what the thread cached: no shipped build reads it here.
    #[cfg(test)]
    state: Arc<Mutex<HostState>>,
    /// The thread, joined when the last handle drops.
    worker: Mutex<Option<JoinHandle<()>>>,
}

impl BookResourceHost {
    /// Spawns the host's thread. A thread that cannot start leaves a host whose
    /// every request settles empty: no reader ever waits on an answer that
    /// cannot come.
    #[must_use]
    pub fn spawn() -> Self {
        let (requests, receiver) = mpsc::channel();
        let state = Arc::new(Mutex::new(HostState::new()));
        let spawned = thread::Builder::new().name("mbv-book".to_owned()).spawn({
            let state = Arc::clone(&state);
            move || run(&receiver, state)
        });
        let worker = match spawned {
            Ok(worker) => Some(worker),
            Err(error) => {
                tracing::debug!(
                    target: "gui_book",
                    error = %error,
                    "the book host's thread did not start; every book request settles empty"
                );
                None
            }
        };
        Self {
            inner: Arc::new(HostInner {
                requests,
                #[cfg(test)]
                state,
                worker: Mutex::new(worker),
            }),
        }
    }

    /// Opens `bytes` as a book of `format`, answering the session id its URLs
    /// carry and the container the host parsed for the reader that paints it.
    pub fn open_book(
        &self,
        bytes: Arc<Vec<u8>>,
        format: BookFormat,
    ) -> Result<OpenedBook, EbookError> {
        let (reply, answer) = mpsc::channel();
        let queued = self.inner.requests.send(BookRequest::Open {
            bytes,
            format,
            reply,
        });
        if queued.is_err() {
            return Err(unthreaded());
        }
        answer.recv().unwrap_or_else(|_| Err(unthreaded()))
    }

    /// Closes the open book, so a request naming its session answers empty.
    pub fn close_book(&self) {
        let _ = self.inner.requests.send(BookRequest::Close);
    }

    /// Answers the `mbv-book://` path `path` through `reply`, empty for a path
    /// the scheme does not define (gap G8).
    pub fn request(&self, path: &str, reply: BookReply) {
        let Some(route) = BookRoute::parse(path) else {
            tracing::debug!(
                target: "gui_book",
                path,
                "the book URL names no route; the request settles empty"
            );
            reply(Bytes::new());
            return;
        };
        let request = match route {
            BookRoute::Resource { session_id, path } => BookRequest::Resource {
                session_id,
                path,
                reply,
            },
            BookRoute::Page {
                session_id,
                page_idx,
                scale_bp,
            } => BookRequest::Page {
                session_id,
                page_idx,
                scale_bp,
                reply,
            },
        };
        if let Err(SendError(request)) = self.inner.requests.send(request) {
            request.settle();
        }
    }

    /// Waits until every request sent before this call is answered.
    pub fn flush(&self) {
        let (reply, answer) = mpsc::channel();
        if self
            .inner
            .requests
            .send(BookRequest::Flush { reply })
            .is_ok()
        {
            let _ = answer.recv();
        }
    }

    /// The cached bytes of the resource at `path`, for the cache's own tests:
    /// `None` once the entry has been evicted or the book that held it closed.
    #[cfg(test)]
    pub(crate) fn cached_resource(&self, path: &str) -> Option<Bytes> {
        let mut state = self
            .inner
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        state.resources.get(&path.to_owned()).cloned()
    }

    /// The cached bytes of the page at `page_idx` rendered at `scale_bp`, for
    /// the cache's own tests.
    #[cfg(test)]
    pub(crate) fn cached_page(&self, page_idx: usize, scale_bp: u32) -> Option<Bytes> {
        let key = PageKey { page_idx, scale_bp };
        let mut state = self
            .inner
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        state.pages.get(&key).cloned()
    }
}

impl Drop for HostInner {
    fn drop(&mut self) {
        let _ = self.requests.send(BookRequest::Shutdown);
        let worker = self
            .worker
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(worker) = worker {
            let _ = worker.join();
        }
    }
}

/// The error a request reports when the host's thread is gone.
fn unthreaded() -> EbookError {
    EbookError::Io(io::Error::other("the book host's thread is gone"))
}

/// The host's thread: answers each request in turn, in the order they arrived,
/// and renders the queued neighbours of the pages it answers while nothing
/// waits.
fn run(requests: &Receiver<BookRequest>, state: Arc<Mutex<HostState>>) {
    let mut worker = Worker {
        pending: VecDeque::new(),
        state,
        book: None,
        session_id: 0,
        opened: 0,
        generation: 0,
        scale_bp: 0,
    };
    loop {
        // A request that waits is answered first, however many pages the reader
        // is about to ask for are queued: the prefetch only runs while the
        // window has nothing to ask (D6).
        let request = match requests.try_recv() {
            Ok(request) => request,
            Err(TryRecvError::Disconnected) => break,
            Err(TryRecvError::Empty) => {
                if worker.prefetch_one() {
                    continue;
                }
                match requests.recv() {
                    Ok(request) => request,
                    Err(_) => break,
                }
            }
        };
        if !worker.answer(request) {
            break;
        }
    }
}
