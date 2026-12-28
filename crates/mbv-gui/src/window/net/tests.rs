//! Headless tests of the net provider (D16): one per contract of task 1.5 —
//! a `Found` answer gives the `img` node a raster and reports the source
//! size, a `Missing` answer leaves the node unloaded and reports the
//! failure, and an inline `@font-face` source is requested through the
//! provider — plus the retry contract of task 3.6: a missed URL is requested
//! again once the `img` is recreated, and the `mbv-book` contracts of task 7.1
//! (`add-opds-ebook-reader`, design D6): a resource hit and miss, a stale
//! session, a PDF page at the scale asked for, its adjacent-page prefetch, the
//! quantized steps that share one page, and the resource cache's bound. No test
//! opens a window or sleeps, and every book fixture is built in memory.

use std::cell::RefCell;
use std::io::{Cursor, Write as _};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};

use blitz_dom::Document as _;
use blitz_traits::net::{NetProvider as _, Request, Url};
use bytes::Bytes;
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use futures_channel::mpsc::unbounded;
use mbv_opds::BookFormat;
use zip::CompressionMethod;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use super::{ArtEvent, MbvNetProvider, NetLoads};
use crate::art::{ArtRequest, ArtResponse};
use crate::book::{BookResourceHost, page_url, resource_url};
use crate::core_thread::CoreInput;
use crate::window::channel::WindowEvent;

/// The font URL the inline `@font-face` rule requests.
const FONT_URL: &str = "mbv-asset://localhost/font/lexend-deca-latin-400-normal.woff2";

/// The art URL the `img` element requests.
const ART_URL: &str = "mbv-art://localhost/card/abc";

#[component]
fn art_app() -> Element {
    rsx! { img { src: ART_URL } }
}

#[component]
fn font_app() -> Element {
    rsx! {
        style { "@font-face {{ font-family: 'Lexend Deca'; src: url('{FONT_URL}') format('woff2'); font-weight: 400; }}" }
        div { "text" }
    }
}

/// A PNG of the given size, the source an art answer carries.
fn source_png(width: u32, height: u32) -> Vec<u8> {
    let image = image::RgbaImage::from_pixel(width, height, image::Rgba([10, 20, 30, 255]));
    let mut out = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(image)
        .write_to(&mut out, image::ImageFormat::Png)
        .expect("the test source encodes");
    out.into_inner()
}

/// A document that loads through a fresh provider: the core channel's two
/// ends come back, and the window channel's receiver comes back, so the test
/// can answer the request and read the reported events.
fn built_document(
    app: fn() -> Element,
) -> (
    DioxusDocument,
    Receiver<CoreInput>,
    UnboundedReceiver<WindowEvent>,
) {
    let (core, core_receiver) = channel();
    let (events, event_receiver) = unbounded();
    let mut doc = DioxusDocument::new(
        VirtualDom::new(app),
        DocumentConfig {
            net_provider: Some(Arc::new(MbvNetProvider::new(core, events, NetLoads::new()))),
            ..Default::default()
        },
    );
    doc.initial_build();
    (doc, core_receiver, event_receiver)
}

/// The one art request the core received.
fn art_request(core: &Receiver<CoreInput>) -> ArtRequest {
    match core.try_recv() {
        Ok(CoreInput::Art(request)) => request,
        other => panic!("the image load reached the core as an art request: {other:?}"),
    }
}

/// The raster the `img` node holds, if any, as its width and height.
fn image_raster(doc: &DioxusDocument) -> Option<(u32, u32)> {
    let inner = doc.inner();
    let node = inner
        .query_selector("img")
        .expect("the selector is valid")
        .expect("the img node exists");
    inner
        .get_node(node)
        .expect("the img node is in the document")
        .element_data()
        .expect("the img node is an element")
        .raster_image_data()
        .map(|raster| (raster.width, raster.height))
}

/// The one event the window channel received.
fn reported(events: &mut UnboundedReceiver<WindowEvent>) -> ArtEvent {
    match events.try_recv() {
        Ok(WindowEvent::Art(event)) => event,
        other => panic!("the provider reported one art event on the window channel: {other:?}"),
    }
}

/// Contract 1 (task 1.5): a `Found` answer gives the `img` node a raster at
/// the source's own size — the bytes stay unchanged (D7) — and reports
/// `Loaded` with the source size the image header names.
#[test]
fn found_artwork_gives_the_img_node_a_raster_and_reports_the_source_size() {
    let (mut doc, core, mut events) = built_document(art_app);
    let request = art_request(&core);
    assert_eq!(request.path, "card/abc");
    (request.reply)(ArtResponse::Found {
        mime: "image/png",
        bytes: Bytes::from(source_png(64, 48)),
        dimensions: Some((64, 48)),
    });
    doc.inner_mut().handle_messages();

    assert_eq!(image_raster(&doc), Some((64, 48)));
    assert_eq!(
        reported(&mut events),
        ArtEvent::Loaded {
            url: ART_URL.to_owned(),
            width: 64,
            height: 48,
        }
    );
}

/// Contract 2 (task 1.5): a `Missing` answer leaves the node unloaded — the
/// handler drops, so no placeholder raster lands (D7) — and reports `Failed`.
#[test]
fn missing_artwork_leaves_the_node_unloaded_and_reports_the_failure() {
    let (mut doc, core, mut events) = built_document(art_app);
    (art_request(&core).reply)(ArtResponse::Missing);
    doc.inner_mut().handle_messages();

    assert_eq!(image_raster(&doc), None);
    assert_eq!(
        reported(&mut events),
        ArtEvent::Failed {
            url: ART_URL.to_owned(),
        }
    );
}

/// Records each URL the document asks the provider for, then delegates.
struct Recording {
    inner: MbvNetProvider,
    requested: Arc<Mutex<Vec<String>>>,
}

impl blitz_traits::net::NetProvider for Recording {
    fn fetch(
        &self,
        doc_id: usize,
        request: blitz_traits::net::Request,
        handler: Box<dyn blitz_traits::net::NetHandler>,
    ) {
        self.requested
            .lock()
            .expect("the request log is not poisoned")
            .push(request.url.to_string());
        self.inner.fetch(doc_id, request, handler);
    }
}

/// Contract 3 (task 1.5): an inline `@font-face` source is requested through
/// the provider, so a font the binary bundles (task 2.1) loads in process.
#[test]
fn inline_font_face_is_requested_through_the_provider() {
    let (core, _core_receiver) = channel();
    let (events, _event_receiver) = unbounded();
    let requested = Arc::new(Mutex::new(Vec::new()));
    let provider = Recording {
        inner: MbvNetProvider::new(core, events, NetLoads::new()),
        requested: Arc::clone(&requested),
    };
    let mut doc = DioxusDocument::new(
        VirtualDom::new(font_app),
        DocumentConfig {
            net_provider: Some(Arc::new(provider)),
            ..Default::default()
        },
    );
    doc.initial_build();
    doc.inner_mut().handle_messages();

    let urls = requested
        .lock()
        .expect("the request log is not poisoned")
        .clone();
    assert!(urls.iter().any(|url| url == FONT_URL), "{urls:?}");
}

/// An `img` that mounts and unmounts on a signal, so a test recreates the node
/// the way `ArtImage`'s retry does.
#[component]
fn retry_app(props: RetryProps) -> Element {
    let visible = use_signal(|| true);
    props.handle.borrow_mut().replace(visible);
    if visible.cloned() {
        rsx! { img { src: ART_URL } }
    } else {
        rsx! { div { "hidden" } }
    }
}

/// The toggle handle the root hands the test.
#[derive(Clone)]
struct RetryProps {
    handle: Rc<RefCell<Option<Signal<bool>>>>,
}

/// The handles `built_retry_document` returns: the document, the core
/// channel's receive end, the window channel's receive end, the request log,
/// and the mount toggle.
type RetryFixture = (
    DioxusDocument,
    Receiver<CoreInput>,
    UnboundedReceiver<WindowEvent>,
    Arc<Mutex<Vec<String>>>,
    Signal<bool>,
);

/// A document whose `img` loads through a recording provider, and the toggle
/// that recreates its node.
fn built_retry_document() -> RetryFixture {
    let (core, core_receiver) = channel();
    let (events, event_receiver) = unbounded();
    let requested = Arc::new(Mutex::new(Vec::new()));
    let provider = Recording {
        inner: MbvNetProvider::new(core, events, NetLoads::new()),
        requested: Arc::clone(&requested),
    };
    let handle = Rc::new(RefCell::new(None));
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            retry_app,
            RetryProps {
                handle: Rc::clone(&handle),
            },
        ),
        DocumentConfig {
            net_provider: Some(Arc::new(provider)),
            ..Default::default()
        },
    );
    doc.initial_build();
    let visible = handle
        .borrow()
        .as_ref()
        .expect("the root handed the toggle over")
        .to_owned();
    (doc, core_receiver, event_receiver, requested, visible)
}

/// Retry contract (task 3.6): a miss answers the handler, so Blitz clears the
/// URL's pending-images entry — after the retry recreates the `img`, the
/// provider is asked again for the same URL, and the second miss reports
/// `Failed` again. An unanswered miss would leave the entry pending forever:
/// the recreated `img` would join a dead waiting list, and no fetch, no
/// `Failed`, and no second retry would ever come (D7, invariant 27).
#[test]
fn a_missed_url_is_requested_again_after_the_retry_recreates_the_img() {
    let (mut doc, core, mut events, requested, mut visible) = built_retry_document();

    // The first load: the miss answers the handler and reports `Failed`.
    (art_request(&core).reply)(ArtResponse::Missing);
    doc.inner_mut().handle_messages();
    assert_eq!(
        reported(&mut events),
        ArtEvent::Failed {
            url: ART_URL.to_owned(),
        }
    );

    // The retry recreates the `img`: the provider is asked again for the same
    // URL, and the second miss reports `Failed` again.
    doc.vdom.in_runtime(|| visible.set(false));
    assert!(doc.poll(None));
    doc.vdom.in_runtime(|| visible.set(true));
    assert!(doc.poll(None));

    (art_request(&core).reply)(ArtResponse::Missing);
    doc.inner_mut().handle_messages();

    let urls = requested
        .lock()
        .expect("the request log is not poisoned")
        .clone();
    assert_eq!(urls, vec![ART_URL.to_owned(), ART_URL.to_owned()]);
    assert_eq!(
        reported(&mut events),
        ArtEvent::Failed {
            url: ART_URL.to_owned(),
        }
    );
    assert_eq!(image_raster(&doc), None);
}

/// The chapter every EPUB fixture carries.
const CHAPTER_ONE: &[u8] = br#"<?xml version="1.0" encoding="utf-8"?>
<html xmlns="http://www.w3.org/1999/xhtml"><head><title>Kindling</title></head>
<body><h1>One</h1><p>The house on the hill was quiet.</p></body></html>"#;

/// US Letter in points: the page size every PDF fixture's `/MediaBox` names.
const LETTER: &str = "[0 0 612 792]";

/// One ZIP entry of a synthetic container.
fn entry(path: &str, body: &[u8]) -> (String, Vec<u8>) {
    (path.to_owned(), body.to_vec())
}

/// Builds an in-memory ZIP holding `entries`.
fn zip_bytes(entries: Vec<(String, Vec<u8>)>) -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    for (path, body) in entries {
        writer
            .start_file(path, options)
            .expect("the fixture names each entry once");
        writer
            .write_all(&body)
            .expect("the fixture writes its entry");
    }
    writer.finish().expect("the fixture finishes").into_inner()
}

/// A synthetic EPUB with one chapter, and `images` extra archive entries for
/// the resource cache's bound to be measured against.
fn epub_bytes(images: usize) -> Vec<u8> {
    let container = r#"<?xml version="1.0" encoding="utf-8"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
  <rootfiles>
    <rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/>
  </rootfiles>
</container>"#;
    let opf = r#"<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="bookid">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
    <dc:identifier id="bookid">urn:uuid:1f2a9c3e</dc:identifier>
    <dc:title>Kindling</dc:title>
  </metadata>
  <manifest>
    <item id="c1" href="text/chapter1.xhtml" media-type="application/xhtml+xml"/>
  </manifest>
  <spine><itemref idref="c1"/></spine>
</package>"#;
    let mut entries = vec![
        entry("mimetype", b"application/epub+zip"),
        entry("META-INF/container.xml", container.as_bytes()),
        entry("OEBPS/content.opf", opf.as_bytes()),
        entry("OEBPS/text/chapter1.xhtml", CHAPTER_ONE),
    ];
    entries.extend(
        (0..images).map(|index| entry(&format!("OEBPS/images/cover{index}.png"), b"png bytes")),
    );
    zip_bytes(entries)
}

/// Assembles a PDF from object bodies, numbered from 1 in the order given, with
/// a cross-reference table pointing at where each body landed.
fn build_pdf(objects: &[String]) -> Vec<u8> {
    let mut pdf = Vec::new();
    pdf.extend_from_slice(b"%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", index + 1).as_bytes());
    }
    let xref = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    pdf.extend_from_slice(b"0000000000 65535 f \n");
    for offset in offsets {
        pdf.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    pdf
}

/// The content stream that shows `text` in Helvetica.
fn content_stream(text: &str) -> String {
    let content = format!("BT /F1 24 Tf 72 700 Td ({text}) Tj ET");
    format!(
        "<< /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    )
}

/// A two-page US Letter PDF, each page showing `Hello`.
fn two_page_pdf() -> Vec<u8> {
    let page = |contents: usize| {
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox {LETTER} /Resources << /Font << /F1 7 0 R \
             >> >> /Contents {contents} 0 R >>"
        )
    };
    let content = content_stream("Hello");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R 5 0 R] /Count 2 >>".to_owned(),
        page(4),
        content.clone(),
        page(6),
        content,
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
    ];
    build_pdf(&objects)
}

/// The header size of the image `png` holds, in pixels.
fn image_dimensions(png: &Bytes) -> (u32, u32) {
    image::ImageReader::new(Cursor::new(png))
        .with_guessed_format()
        .expect("the image's format is guessed from its header")
        .into_dimensions()
        .expect("the image's header reads")
}

/// The provider and the book host it answers `mbv-book` requests from.
struct BookNet {
    provider: MbvNetProvider,
    host: BookResourceHost,
}

/// What one request answered: the handler the provider owns writes the bytes
/// here, and the test reads them once the host's queue drained.
#[derive(Clone, Default)]
struct Delivered(Arc<Mutex<Option<Bytes>>>);

impl Delivered {
    /// The bytes the provider answered the request with.
    fn bytes(&self) -> Bytes {
        self.0
            .lock()
            .expect("the delivered bytes are not poisoned")
            .clone()
            .expect("the provider answered the request")
    }
}

impl blitz_traits::net::NetHandler for Delivered {
    fn bytes(self: Box<Self>, _resolved_url: String, bytes: Bytes) {
        *self.0.lock().expect("the delivered bytes are not poisoned") = Some(bytes);
    }
}

impl BookNet {
    /// A provider whose book host is its own, with no window and no core, so
    /// only the `mbv-book` route answers.
    fn new() -> Self {
        let (core, _core_receiver) = channel();
        let (events, _event_receiver) = unbounded();
        let provider = MbvNetProvider::new(core, events, NetLoads::new());
        let host = provider.book().clone();
        Self { provider, host }
    }

    /// Sends the provider's request for `url`, and hands back the edge its
    /// answer arrives on: the host answers from its own thread, so a test that
    /// queues two requests sends both before either answer.
    fn request(&self, url: &str) -> Delivered {
        let delivered = Delivered::default();
        let url = Url::parse(url).expect("the test URL parses");
        self.provider
            .fetch(0, Request::get(url), Box::new(delivered.clone()));
        delivered
    }

    /// The bytes the provider answers `url` with, read once the host's queue
    /// drained: a barrier, not a wait on a clock.
    fn fetch(&self, url: &str) -> Bytes {
        let delivered = self.request(url);
        self.host.flush();
        delivered.bytes()
    }
}

/// A `mbv-book` resource hit (task 7.1): the chapter the open EPUB holds
/// answers its own bytes, and the cache the host's thread filled holds them.
#[test]
fn a_book_resource_request_answers_the_archive_bytes() {
    let net = BookNet::new();
    let session = net
        .host
        .open_book(Arc::new(epub_bytes(0)), BookFormat::Epub)
        .expect("the EPUB opens")
        .session_id;
    let bytes = net.fetch(&resource_url(session, "OEBPS/text/chapter1.xhtml"));

    assert_eq!(bytes, Bytes::from_static(CHAPTER_ONE));
    assert_eq!(
        net.host.cached_resource("OEBPS/text/chapter1.xhtml"),
        Some(bytes)
    );
}

/// A resource the archive does not hold settles empty, the one answer that
/// clears Blitz's pending-image entry (gap G8).
#[test]
fn a_missing_book_resource_settles_empty() {
    let net = BookNet::new();
    let session = net
        .host
        .open_book(Arc::new(epub_bytes(0)), BookFormat::Epub)
        .expect("the EPUB opens")
        .session_id;
    let bytes = net.fetch(&resource_url(session, "OEBPS/nothing.xhtml"));

    assert!(bytes.is_empty());
}

/// A request naming a session the host has moved past settles empty (task
/// 7.1): the second book answers, and the first one's URLs answer nothing.
#[test]
fn a_request_naming_a_superseded_session_settles_empty() {
    let net = BookNet::new();
    let first = net
        .host
        .open_book(Arc::new(epub_bytes(0)), BookFormat::Epub)
        .expect("the first EPUB opens")
        .session_id;
    let second = net
        .host
        .open_book(Arc::new(epub_bytes(1)), BookFormat::Epub)
        .expect("the second EPUB opens")
        .session_id;
    assert!(second > first, "the session ids only grow");

    assert!(
        net.fetch(&resource_url(first, "OEBPS/text/chapter1.xhtml"))
            .is_empty()
    );
    assert_eq!(
        net.fetch(&resource_url(second, "OEBPS/text/chapter1.xhtml")),
        Bytes::from_static(CHAPTER_ONE)
    );
}

/// A closed book answers nothing, so a reader that closes one leaves no
/// request pending (gap G8).
#[test]
fn a_closed_book_settles_every_request_empty() {
    let net = BookNet::new();
    let session = net
        .host
        .open_book(Arc::new(epub_bytes(0)), BookFormat::Epub)
        .expect("the EPUB opens")
        .session_id;
    net.host.close_book();

    assert!(
        net.fetch(&resource_url(session, "OEBPS/text/chapter1.xhtml"))
            .is_empty()
    );
    assert!(net.fetch(&page_url(session, 0, 10_000)).is_empty());
}

/// A PDF page request answers a PNG at the scale asked for: 1.0x of a US Letter
/// page is its own 612 by 792 points (task 7.1).
#[test]
fn a_pdf_page_request_answers_a_png_at_the_scale_asked_for() {
    let net = BookNet::new();
    let session = net
        .host
        .open_book(Arc::new(two_page_pdf()), BookFormat::Pdf)
        .expect("the PDF opens")
        .session_id;
    let bytes = net.fetch(&page_url(session, 0, 10_000));

    assert_eq!(image_dimensions(&bytes), (612, 792));
    assert_eq!(net.host.cached_page(0, 10_000), Some(bytes));
}

/// A page past the last one settles empty instead of failing the request.
#[test]
fn a_page_past_the_last_pdf_page_settles_empty() {
    let net = BookNet::new();
    let session = net
        .host
        .open_book(Arc::new(two_page_pdf()), BookFormat::Pdf)
        .expect("the PDF opens")
        .session_id;

    assert!(net.fetch(&page_url(session, 999, 10_000)).is_empty());
}

/// The adjacent-page prefetch (task 7.1): asking for a page renders the one
/// after it at the same scale, so turning the page finds its bytes already
/// rendered (D6).
#[test]
fn a_pdf_page_request_prefetches_the_page_after_it() {
    let net = BookNet::new();
    let session = net
        .host
        .open_book(Arc::new(two_page_pdf()), BookFormat::Pdf)
        .expect("the PDF opens")
        .session_id;
    net.fetch(&page_url(session, 0, 10_000));
    let prefetched = net
        .host
        .cached_page(1, 10_000)
        .expect("the page after the one requested is prefetched");

    assert_eq!(net.fetch(&page_url(session, 1, 10_000)), prefetched);
    assert!(net.host.cached_page(0, 10_000).is_some());
}

/// A zoom change cancels the prefetches still queued for the old one (D6): the
/// page-one ticket is queued before the change and answers nothing after it.
#[test]
fn a_zoom_change_drops_the_prefetches_queued_for_the_old_one() {
    let net = BookNet::new();
    let session = net
        .host
        .open_book(Arc::new(two_page_pdf()), BookFormat::Pdf)
        .expect("the PDF opens")
        .session_id;
    net.request(&page_url(session, 0, 10_000));
    net.request(&page_url(session, 1, 20_000));
    net.host.flush();

    assert_eq!(
        net.host.cached_page(1, 10_000),
        None,
        "the old zoom's prefetch is dropped"
    );
    assert!(net.host.cached_page(0, 10_000).is_some());
    assert!(net.host.cached_page(1, 20_000).is_some());
}

/// Two scales within half a step share one rendered page (task 7.1): 10100 and
/// 10200 basis points both quantize to the 1.0x step (D6).
#[test]
fn scales_within_half_a_step_share_one_rendered_page() {
    let net = BookNet::new();
    let session = net
        .host
        .open_book(Arc::new(two_page_pdf()), BookFormat::Pdf)
        .expect("the PDF opens")
        .session_id;
    let first = net.fetch(&page_url(session, 0, 10_100));
    assert_eq!(
        net.host.cached_page(0, 10_000),
        Some(first.clone()),
        "the scale quantized to the 1.0x step"
    );

    assert_eq!(net.fetch(&page_url(session, 0, 10_200)), first);
}

/// The resource cache holds sixteen entries (task 7.1): the seventeenth
/// resource evicts the one nobody has asked for longest (D6).
#[test]
fn the_resource_cache_evicts_the_least_recently_used_entry() {
    let net = BookNet::new();
    let session = net
        .host
        .open_book(Arc::new(epub_bytes(17)), BookFormat::Epub)
        .expect("the EPUB opens")
        .session_id;
    let paths: Vec<String> = (0..17)
        .map(|index| format!("OEBPS/images/cover{index}.png"))
        .collect();
    for path in &paths {
        assert_eq!(
            net.fetch(&resource_url(session, path)),
            Bytes::from_static(b"png bytes")
        );
    }

    assert_eq!(
        net.host.cached_resource(&paths[0]),
        None,
        "the seventeenth resource evicts the first"
    );
    assert!(net.host.cached_resource(&paths[16]).is_some());
}

/// An `img` whose source is a `mbv-book` page URL.
#[component]
fn page_app(props: PageProps) -> Element {
    rsx! { img { src: props.url } }
}

/// The page URL the test hands the root.
#[derive(Clone, PartialEq)]
struct PageProps {
    url: String,
}

/// The route in a document (task 7.1): a comic's page URL gives the `img` node
/// its raster, so a reader paints a page without parsing anything itself.
#[test]
fn a_comic_page_url_gives_an_img_node_its_raster() {
    let (core, _core_receiver) = channel();
    let (events, _event_receiver) = unbounded();
    let provider = MbvNetProvider::new(core, events, NetLoads::new());
    let host = provider.book().clone();
    let page = source_png(2, 3);
    let session = host
        .open_book(
            Arc::new(zip_bytes(vec![entry("page1.png", &page)])),
            BookFormat::Cbz,
        )
        .expect("the comic opens")
        .session_id;
    let mut doc = DioxusDocument::new(
        VirtualDom::new_with_props(
            page_app,
            PageProps {
                url: page_url(session, 0, 10_000),
            },
        ),
        DocumentConfig {
            net_provider: Some(Arc::new(provider)),
            ..Default::default()
        },
    );
    doc.initial_build();
    host.flush();
    doc.inner_mut().handle_messages();

    assert_eq!(image_raster(&doc), Some((2, 3)));
}
