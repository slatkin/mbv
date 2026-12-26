# Design: OPDS Service and In-Window Ebook Reader

## Context

See `proposal.md` for motivation and scope, and `specs/` for behavioral requirements.

Three existing architectural properties of `mbv` shape this design:

1. **Service vs. queue separation**: `mbv_config::Service` enumerates every singleton Service (`Emby`, `Audiobookshelf`, `Subsonic`, `Feeds`, `Snapcast`), whereas `mbv_queue::ServiceKind` enumerates only playback-queue Services (`Emby`, `Audiobookshelf`, `Subsonic`). `Snapcast` already proves the non-queue Service pattern. OPDS follows that separation: it lives in `mbv_config::Service` and `mbv-client-core`, never enters `mbv_queue::ServiceKind`, and never touches `mbv-owner`, `mbvd`, `mbv-ctrl`, or `mbv-daemon`.
2. **Dioxus Native over Blitz constraints** (`crates/mbv-gui/src/window/app.rs` & `net.rs`):
   - Blitz's `DocumentConfig` in `mbv-gui` keeps `DummyHtmlParserProvider`, so `dangerous_inner_html` is a no-op. Any HTML content must enter the DOM as real Dioxus `rsx!` elements.
   - `MbvNetProvider` already resolves in-process schemes (`mbv-art://localhost/...`, `mbv-asset://localhost/...`) and signals `NetLoads` so Blitz runs a follow-up resolve/layout pass. Missing resources must reply with empty `Bytes::new()` (gap G8) so Blitz clears its pending-image map.
   - Blitz drops an entire CSS selector list on `:has()`, has no JS engine, and does not implement CSS multi-column pagination.
3. **Slot-screen layout** (`crates/mbv-gui/src/window/app/render.rs`): `SlotScreen` (`Playlists`, `Snapcast`) mounts inside `library_column` while `queue_visible` stays `true` beside it. `settings_open` already demonstrates collapsing `queue_visible` to `false` so one surface fills the whole window.
4. **Live CWA contract verified** (against `https://read.poo.town/` and `crocodilestick/calibre-web-automated` `cps/opds.py`, `cps/templates/feed.xml`, `cps/progress_syncing/protocols/kosync.py`):
   - `/opds` and all child feeds return OPDS 1.2 Atom XML guarded by RFC 7617 HTTP Basic Auth.
   - `/kosync/users/auth` returns `401 {"error":2001,"message":"Unauthorized"}` when unauthenticated and `200` when authenticated with RFC 7617 HTTP Basic Auth; when KOSync is disabled in CWA it returns `503 {"error":1000,"message":"KOReader sync is disabled"}`.
   - `GET /kosync/syncs/progress/<partial_md5>` and `PUT /kosync/syncs/progress` use RFC 7617 HTTP Basic Auth (unauthenticated returns `400 {"error":2001,"message":"Unauthorized"}`). `PUT` automatically updates CWA's server-side read/unread state (`update_book_read_status`).
   - CWA's `book_format_checksums` computes KOReader's 12-offset partial MD5 automatically on OPDS download.

## Goals / Non-Goals

**Goals:**
- Keep all OPDS networking, Atom/OPDS parsing, KOSync syncing, book caching, and EPUB/PDF/CBZ parsing in synchronous, GUI-free Rust crates (`mbv-opds`, `mbv-ebook`) with custom domain error types (no `anyhow`/`thiserror`/`tokio`).
- Render EPUB chapters natively in Blitz as sanitized Dioxus elements, and PDF/CBZ pages as `mbv-book://` images with zero C/C++ runtime library dependencies.
- Keep PDF rasterization completely off the window event loop thread with adjacent-page prefetching.
- Maintain zero coupling to `mbv-owner`, `mbvd`, `mbv-queue`, and `mbv-ctrl`.

**Non-Goals:**
- Calibre `metadata.db` direct access or CWA private Flask/AJAX web scraping (shelf editing, server-side conversion triggers, metadata editing).
- Kobo proprietary sync API (`/kobo/<token>/v1/...`).
- Wiring OPDS into Home ("Continue Reading") or Global Search in this change.
- Unsupported ebook formats (`MOBI`, `AZW3`, `CBR`/RAR, password-protected PDFs) or PDF text selection/annotations.
- Android TV ebook reader support.

## Decisions

### D1. Crate Boundaries and Dependency Graph

Add two new workspace crates (both in `members` and `default-members` of root `Cargo.toml`):

```
  crates/mbv-opds/   -> mbv-config, mbv-net, ureq, quick-xml, base64, md-5,
                        serde, serde_json, time, tracing
  crates/mbv-ebook/  -> quick-xml, zip, hayro, hayro-syntax, image, tracing
```

- **`mbv-opds`** owns:
  - Custom `OpdsError` domain error type (`Http`, `Unauthorized`, `Forbidden`, `NotFound`, `ServiceUnavailable`, `Xml`, `Io`, `InvalidUrl`, `Json`).
  - OPDS 1.2 Atom XML parser (`parse_feed`, `parse_opensearch_template`) and synchronous HTTP client (`OpdsClient`) built on `mbv-net` / `ureq` with RFC 7617 HTTP Basic Auth.
  - `BookFormat` enum (`Epub`, `Cbz`, `Pdf`) with preference ordering `Epub > Cbz > Pdf` and MIME mapping (`application/epub+zip`, `application/vnd.comicbook+zip` / `application/x-cbz`, `application/pdf`).
  - KOSync client (`probe_kosync`, `get_progress`, `put_progress`) and 12-offset KOReader partial-MD5 hasher (`koreader_partial_md5`).
  - Local book cache (`BookCache` under `<cache_dir>/opds/books/`, default 512 MiB LRU budget, keyed by `sha256`/sanitized book id + format) and local reading progress store (`ReadingProgressStore` under `<state_dir>/opds/progress.json`, atomic temp-file + rename).
- **`mbv-ebook`** owns:
  - Custom `EbookError` domain error type (`Io`, `Zip`, `Xml`, `InvalidEpub`, `EncryptedPdf`, `InvalidPdf`, `InvalidCbz`, `ImageEncode`, `OutOfRange`).
  - **EPUB**: ZIP reader, `META-INF/container.xml` -> OPF manifest & spine parser, EPUB 3 Nav (`properties="nav"`) + EPUB 2 NCX (`toc.ncx`) TOC parser, relative path resolver, and sanitized XHTML-to-`EpubNode` AST converter.
  - **CBZ**: ZIP reader filtering image entries (`.jpg`, `.jpeg`, `.png`, `.webp`, `.gif`, skipping `__MACOSX/` and dotfiles) with natural numeric path sorting.
  - **PDF**: `hayro` + `hayro-syntax` wrapper exposing page count, outline/TOC extraction (resolving named/explicit page destinations), and `render_page_png(page_idx, scale) -> Result<RenderedPage, EbookError>` encoding unpremultiplied RGBA8 to PNG bytes via `image::codecs::png::PngEncoder`.
- **`mbv-client-core`** links `mbv-opds` (never `mbv-ebook` or any GUI toolkit). It owns OPDS Service lifecycle, setup/validation/test workers, setup generation fencing, OPDS catalog browse state, cover fetches, download orchestration, and KOSync reconciliation.
- **`mbv-gui`** links `mbv-opds` and `mbv-ebook`. It owns the `Books` destination UI, the `SlotScreen::Reader` component tree, the `mbv-book://` net provider route, the background PDF rasterizer/prefetch worker, and reader display preferences.

*Alternative considered*: Putting EPUB/PDF/CBZ parsing inside `mbv-gui` directly. Rejected so `mbv-ebook` can be tested hermetically in default workspace `make test` without compiling Dioxus/Blitz.

### D2. Exact New and Reused Dependencies

All versions verified against crates.io on 2026-12-23 against workspace MSRV `rust-version = "1.96"`:

| Crate | Exact Version | Features | MSRV | Where | Purpose |
|---|---|---|---|---|---|
| `quick-xml` | `"0.43.0"` | `default-features = false` | 1.86 | `[workspace.dependencies]`, `mbv-opds`, `mbv-ebook` | Streaming OPDS Atom XML, OpenSearch XML, EPUB `container.xml`/OPF/NCX/Nav, and EPUB XHTML parsing (only dep: `memchr ^2.1`). |
| `zip` | `"9.10.1"` | `default-features = false, features = ["deflate-flate2-zlib-rs"]` | 1.89 | `[workspace.dependencies]`, `mbv-ebook` | Pure-Rust ZIP extraction for EPUB and CBZ without C `zlib`, `bzip2`, `zstd`, or `lzma` bloat. |
| `hayro` | `"0.10.0"` | `features = ["embed-fonts", "embed-cmaps"]` (default) | 1.92 | `[workspace.dependencies]`, `mbv-ebook` | Pure-Rust (`#![forbid(unsafe_code)]`) PDF CPU rasterizer; zero C/C++ runtime library dependency. |
| `hayro-syntax` | `"0.10.0"` | `default-features = false, features = ["std", "images"]` (default) | 1.92 | `[workspace.dependencies]`, `mbv-ebook` | Peer-matched PDF object/outline reader (same `0.10.0` release as `hayro`). |
| `base64` | `"0.23.1"` | `default-features = false, features = ["std"]` | 1.71 | `[workspace.dependencies]`, `mbv-opds` | Already in `Cargo.lock` at `0.23.1`; RFC 7617 Basic Auth header encoding. |
| `md-5` | workspace (`"0.11"`, `default-features = false`) | existing | — | `mbv-opds` | Already in `[workspace.dependencies]`; KOReader 12-offset partial MD5 checksum. |
| `image` | workspace (`"0.25"`, `default-features = false`) | `features = ["png"]` | — | `mbv-ebook` | Already in `[workspace.dependencies]`; encodes `hayro` PDF `Pixmap` RGBA8 pixels to PNG bytes for `mbv-book://`. |

*Peer-range check*: `hayro 0.10.0` depends on `hayro-interpret ^0.10.0` which depends on `hayro-syntax ^0.10.0`, so pinning both `hayro` and `hayro-syntax` at `0.10.0` unifies cleanly. `zip 9.10.1` depends on `flate2 ^1.1`, `indexmap ^2`, `nix >=0.30.0, <0.33.0`, all of which unify cleanly with `Cargo.lock` (`flate2 1.1.9`, `indexmap 2`, `nix 0.32`).

*Alternative considered for PDF*: `pdfium-render` (bindings to `libpdfium.so`). Rejected because it requires shipping or discovering a C++ shared library at runtime and breaks `mbv`'s self-contained Rust packaging.

### D3. Config, Credentials, and Service Lifecycle

- **`mbv_config::Service`**: Add `Service::Opds` (TOML key `"opds"`, after `Subsonic` and before `Feeds`). `[services] opds` defaults to `true`.
- **`[opds]` table in `config.toml`** (`OpdsSetup` in `crates/mbv-config/src/types_setup.rs`):
  - `server_url: String` (normalized via `normalize_server_url`; accepts either base origin `https://read.poo.town` or explicit `/opds` path `https://read.poo.town/opds`).
  - `username: String`.
  - `revision: u64` (same generation/revision pattern as `SubsonicSetup` / `SnapcastSetup`).
- **Secret file**: Stored at `<credentials_dir>/opds.json` with mode `0600` (`OpdsSecret { password: String }`), written via the same atomic `0600` helper in `crates/mbv-config/src/credentials.rs` without adding OPDS to `mbv_queue::ServiceKind`.
- **Reader display preferences** (`ReaderSettings` under `[reader]` in `config.toml` — kept across OPDS replacement/removal because they name no server item):
  - `epub_font_size_px: u16` (default `18`, clamped `12..=32`).
  - `epub_theme: ReaderTheme` (`Default` | `Sepia` | `Light`, default `Default`).
  - `page_fit_mode: PageFitMode` (`FitWidth` | `FitHeight` | `Custom`, default `FitWidth`).
  - `page_zoom_percent: u16` (default `100`, clamped `50..=300`).
- **Setup & startup flow**:
  - `SetupService::Opds` in `mbv-client-core` mirrors `SetupService::Subsonic` (`opds_test_rx`, `opds_setup_rx`, `opds_startup_rx`, setup generation counter).
  - Validation builds an `OpdsClient`, fetches the resolved OPDS root feed (`<base>/opds` unless URL already ends with `/opds`), verifies it parses as Atom XML, then probes `<origin>/kosync/users/auth` (recording `KosyncStatus::Available` on HTTP 2xx, `KosyncStatus::Unavailable` on 404/503/other non-2xx, without failing OPDS validation).
  - On replacement (server URL change) or removal: delete `opds.json`, purge `<cache_dir>/opds/` and `<state_dir>/opds/progress.json`, close any open reader, clear OPDS catalog state, keep `[reader]` preferences.

### D4. OPDS Catalog Navigation and Books Destination

- **Tab placement**: Add `GuiDestinationKind::Books` (and `TabIdentity::OpdsBooks`) positioned directly after every Subsonic destination and before `Feeds`, using `GuiLibraryIcon::Books`.
- **Root feed -> browse modes**:
  - Fetching `/opds` produces `Vec<OpdsNavEntry>` (`id`, `title`, `href`, `subtitle`).
  - Each root navigation entry maps to a top-level pill/mode in the Books destination's selector bar (with the first entry selected by default — on CWA `/opds/new` or whichever entry comes first in the user's OPDS root order).
  - Drilling into a navigation feed pushes onto a `breadcrumb: Vec<OpdsFeedCrumb>` stack (`title`, `href`); a Back control pops the stack and restores the parent feed.
  - Selecting an acquisition feed displays its `Vec<OpdsBook>` rows in the standard destination-neutral `LibraryPanel` list (opaque `GuiListId::new("library:opds")`), triggering next-page fetches from `GuiListAct::RowsInView` when the reported visible keys approach the end of the loaded list and `feed.next_href` is `Some`.
- **Inline search**:
  - The root feed's `rel="search"` link supplies either a direct template (`/opds/search/{searchTerms}` as in CWA `cps/templates/feed.xml`) or an OpenSearch XML URL (`/opds/osd`), which `OpdsClient` resolves lazily once per session and caches in memory.
  - Add a server-backed query mode on `GuiListFilterFrame` (plus `GuiListAct` submit/clear query variants) so `LibraryListHeader`'s inline field sends queries to the core and `LibraryListView::painted_rows` skips local title-substring filtering when the core owns the filtered result set (preserving author-matched OPDS results). Submitting a query queries the resolved template with percent-encoded `searchTerms` and displays the returned acquisition entries; clearing or dismissing inline search restores the active mode/breadcrumb list.
- **Covers**:
  - Each `OpdsBook` with a cover href uses the existing `mbv-art://localhost/card/<percent_encoded_key>` route (`art_url(&card_path(...))`), reusing `mbv-images`'s memory/disk cache so covers never hit the network from Blitz. Add `ImageSource::Opds` to `mbv-images` and `App`'s background image worker, queuing row and Hero cover fetches through `RowsInView` and Hero projection (matching Subsonic and Audiobookshelf) while keeping `CoreThread::answer_art` strictly read-only.
- **Book Hero & Format Selection**:
  - Selecting a book row populates the Book Hero with cover, title, authors, published date, categories/tags, plain-text summary, local/synced reading progress indicator (percentage when > 0), a format picker listing all supported acquisitions (`EPUB`, `CBZ`, `PDF`) ordered by `EPUB > CBZ > PDF` with the highest-priority format preselected, and a primary `Read` button (disabled when no supported format exists).
  - Double-clicking or pressing Enter on a book row opens it immediately in its default preferred format (`EPUB > CBZ > PDF`).

### D5. EPUB Rendering in Blitz (Sanitized `EpubNode` AST -> Dioxus `rsx!`)

Because Blitz's `DocumentConfig` uses `DummyHtmlParserProvider` (`dangerous_inner_html` is a no-op), `mbv-ebook::epub` parses each spine XHTML document with `quick-xml` into a typed `Vec<EpubNode>` tree:

```rust
pub enum EpubNode {
    Text(String),
    Heading { level: u8, id: Option<String>, children: Vec<EpubNode> },
    Paragraph { id: Option<String>, align: TextAlign, children: Vec<EpubNode> },
    Block { id: Option<String>, children: Vec<EpubNode> },
    BlockQuote { id: Option<String>, children: Vec<EpubNode> },
    Pre { id: Option<String>, text: String },
    Code { text: String },
    List { ordered: bool, id: Option<String>, items: Vec<Vec<EpubNode>> },
    Inline { kind: InlineKind, id: Option<String>, children: Vec<EpubNode> },
    Link { href: EpubHref, id: Option<String>, children: Vec<EpubNode> },
    Image { src_zip_path: String, alt: String, id: Option<String> },
    Table { id: Option<String>, rows: Vec<EpubTableRow> },
    LineBreak,
    HorizontalRule,
}
```

- **Sanitization**: `<script>`, `<style>`, `<iframe>`, `<object>`, `<embed>`, `<form>`, `<input>`, `<svg>` scripts are dropped completely during parse; `<title>` / `<head>` are ignored.
- **Relative path resolution**: `<img src>` and `<a href>` resolve against the chapter's directory inside the ZIP archive.
  - Images become `mbv-book://localhost/{session_id}/res/{percent_encoded_zip_path}`.
  - Internal links resolve to `EpubHref::Internal { spine_idx, fragment: Option<String> }` and bind `onclick` to emit `GuiReaderCommand::NavigateEpub { spine_idx, fragment }`.
  - External `http://`/`https://` links become `EpubHref::External(url)` (rendered cleanly as non-navigating or external indicator; Blitz never performs external navigation).
- **Styling**: Scoped `.reader-prose` rules in `assets/app.css` (compiled into `assets/app.generated.css` via `make gui-css`) govern headings, paragraphs, blockquotes, lists, tables, code blocks, images (`max-width: 100%; height: auto`), max reading measure (`68ch` centered), font size via inline `font-size: {px}px`, and theme classes (`reader-theme-default`, `reader-theme-sepia`, `reader-theme-light`). No `:has()` selector anywhere.
- **Anchor & scroll tracking**: Each top-level block carries a sequential block index (and optional `id` attribute). Fragment navigation resolves the matching `id` to its block index/scroll offset; scroll position tracks chapter scroll fraction (`0.0..=1.0`) to compute overall book percentage across weighted spine byte lengths.

### D6. PDF and CBZ Rendering via `mbv-book://` and Background Worker

Extend `MbvNetProvider` (`crates/mbv-gui/src/window/net.rs`) with a third route:

```
  mbv-book://localhost/{session_id}/res/{zip_path}        -> EPUB/CBZ resource bytes
  mbv-book://localhost/{session_id}/page/{idx}/{scale_bp} -> PDF PNG / CBZ raw image bytes
```

- **In-process `BookResourceHost`** (owned by a dedicated synchronous worker thread spawned by `mbv-gui`, or coordinated cleanly with the core thread so `CoreInput` never stalls on PDF rasterization):
  - Holds the currently opened `OpenBook` (`Epub`, `Cbz`, or `Pdf`) tagged with a monotonic `session_id: u64`.
  - A request with a stale `session_id` or missing path immediately replies with `Bytes::new()` (gap G8), preventing Blitz from leaking pending image entries.
  - **EPUB / CBZ resource requests**: Fast ZIP entry extraction (with a small bounded in-memory LRU cache of 16 entries) -> `NetLoads::deliver`.
  - **PDF page requests**: Look up `(page_idx, scale_bp)` in a bounded in-memory LRU cache (capacity 12 rendered pages, ~15–30 MiB). On miss, rasterize with `hayro::render` -> unpremultiply RGBA8 -> PNG encode via `image::codecs::png::PngEncoder` -> cache -> `NetLoads::deliver`.
  - **Adjacent-page prefetch**: Whenever page `N` is selected in a PDF, enqueue low-priority prefetch jobs for `N + 1` and `N - 1` at the active `scale_bp` so turning pages hits the in-memory PNG cache instantaneously. Changing zoom or closing the book cancels pending prefetch jobs via a generation counter.
  - **Scale calculation**: `scale_bp` (basis points, e.g. `10000` = 1.0x, `15000` = 1.5x) computes from viewport size (`onresize` border-box width/height already standard in `mbv-gui`), PDF page natural points, display scale factor, and active `PageFitMode` (`FitWidth`, `FitHeight`, `Custom` zoom), quantized to 5% steps so minor resizes don't thrash rasterization.

### D7. `SlotScreen::Reader` Layout and Focus Toggle (3B Default + 3A Toggle)

- Add `SlotScreen::Reader` alongside `SlotScreen::Playlists` and `SlotScreen::Snapcast` in `crates/mbv-gui/src/window/app/render.rs`.
- In `crates/mbv-gui/src/window/app.rs`:
  - `let reader_open = sections.reader.read().open;`
  - `let reader_focus = reader_open && sections.reader.read().focus_mode;`
  - When `reader_open && !reader_focus` (default, 3B): `SlotScreen::Reader` renders inside `library_column` while `queue_visible` stays `true` (two-column layout, identical to Snapcast and Playlists).
  - When `reader_focus` (3A): `queue_visible` evaluates to `false` and `library_visible` stays `true`, collapsing the Queue column so `SlotScreen::Reader` fills the entire window width (no playback panel is injected above the reader in Focus mode — audio controls remain in the tray / global keybinds / toggling Focus back off).
  - When `settings_open`, `playlists_open`, or `snapcast_open` becomes `true`: flush current reading progress and close `reader_open` (or yield the slot cleanly, resetting `focus_mode` on close so closing Settings never strands the window with Queue hidden).
- Reader toolbar contains: Back/Close, Book title + location (`Ch 4/18` or `Page 42/310`, completion `%`), TOC drawer toggle (when TOC is non-empty), format controls (EPUB: Font `-`/`+`, Theme cycle; PDF/CBZ: Prev/Next page, Fit Width, Fit Height, Zoom `-`/`+`), and Focus toggle (3B <-> 3A).
- TOC drawer renders as an anchored side pane inside `ReaderScreen` (never overlapping the Queue column), showing indented TOC entries clickable to jump directly.

### D8. Reading Progress Schema and KOSync Reconciliation

- **Document hash**: `mbv_opds::koreader_partial_md5(path: &Path) -> Result<String, OpdsError>` implements the exact KOReader algorithm (`step = 1024`, 12 offsets: `0` plus `1024 << (2 * i)` for `i in 0..=10`, i.e. `0`, `1 KiB`, `4 KiB`, …, `1 GiB`, matching `cps/progress_syncing/checksums/koreader.py`), returning 32-char lowercase hex.
- **Local persistence** (`<state_dir>/opds/progress.json`):
  ```json
  {
    "version": 1,
    "books": {
      "<book_id>::<format>": {
        "partial_md5": "9e107d9d372bb6826bd81d3542a419d6",
        "percentage": 0.42,
        "epub_spine_idx": 5,
        "epub_scroll_fraction": 0.35,
        "page_index": null,
        "updated_at_unix": 1798034400
      }
    }
  }
  ```
- **Reconciliation on open**:
  1. Compute `partial_md5` of the cached book file.
  2. Read local record (if any).
  3. If KOSync is `Available`, fetch `GET /kosync/syncs/progress/<partial_md5>` asynchronously on a worker thread (non-blocking — book opens immediately at local position and updates smoothly if remote arrives newer, or waits briefly up to 400 ms before first paint).
  4. Compare `remote.timestamp` vs `local.updated_at_unix`:
     - If remote is newer: map `remote.percentage` to the nearest EPUB spine chapter + scroll fraction (using cumulative spine lengths) or PDF/CBZ page index (`(percentage * (page_count - 1)).round()`), jump there, and save locally.
     - If local is newer: keep local position and enqueue a `PUT /kosync/syncs/progress`.
- **Uploading progress**:
  - `PUT /kosync/syncs/progress` body: `{ "document": partial_md5, "progress": position_token, "percentage": f64, "device": "mbv", "device_id": stable_local_device_id }` where `position_token` is `mbv:epub:{spine}:{scroll_bp}` or `mbv:page:{page_idx}`.
  - Debounced on a 3-second idle timer (via the core tick / window `Clock` seam — no `thread::sleep`) while scrolling/turning pages, and flushed immediately on chapter change, page jump, or reader close.

### D9. Keyboard Routing and Reader Controls

Follow the `Add a keybind action` recipe (`docs/recipes.md`) and `mbv-gui/AGENTS.md` key-routing rules:
- When `SlotScreen::Reader` is open, the window's reader key handler consumes reader navigation keys first (just as the GUI Library panel and Settings screen consume their own keys in `crates/mbv-gui/src/window/app/key_router.rs`), so pressing `j`/`k`, `h`/`l`, `Left`/`Right`, `Space`, `[`/`]`, `t`, `f`, `+`/`-`, `0`, or `Esc` acts on the reader and never leaks to Queue or Library shortcuts:
  - `Esc`: closes TOC drawer if open, otherwise closes Reader back to Books destination.
  - `f`: toggles Focus mode (3B <-> 3A).
  - `t`: toggles TOC drawer.
  - EPUB: `j`/`Down` & `k`/`Up` scroll line/step, `Space`/`PageDown` & `Shift+Space`/`PageUp` page scroll, `[` / `h` / `Left` previous chapter, `]` / `l` / `Right` next chapter, `+`/`=` & `-` adjust font size.
  - PDF / CBZ: `Left`/`h`/`PageUp` previous page, `Right`/`l`/`Space`/`PageDown` next page, `j`/`k`/`Up`/`Down` scroll zoomed page, `w` Fit Width, `H` Fit Height, `+`/`=` & `-` zoom in/out, `0` reset zoom.
- Every action has an identical pointer button/control in the reader toolbar.

### D10. Module Layout & Testing Boundaries

- Follow `AGENTS.md` module rules: one file per module (`foo.rs` + `foo/` directory, never `mod.rs`, never `include!`, no file over 800 lines, no `allow`/`expect` attributes, custom error types, synchronous first).
- **Test contracts** (per `docs/invariants/14-test-ownership.md`):
  - `crates/mbv-opds/tests/opds.rs`: OPDS 1.2 Atom XML parsing (navigation, acquisition, pagination, multi-format, relative URL resolution, OpenSearch template), KOReader partial-MD5 test vectors (small < 1 KiB, multi-offset, exact boundary), `BookCache` LRU eviction, `ReadingProgressStore` atomic round-trip, and mocked HTTP tests for OPDS Basic Auth & KOSync `200`/`400`/`401`/`404`/`503` handling.
  - `crates/mbv-ebook/tests/ebook.rs`: synthetic in-memory ZIP EPUB parsing (OPF spine, EPUB3 nav + EPUB2 NCX TOC, relative image & internal link resolution, script/style sanitization), CBZ natural numeric sorting and non-image filtering, PDF page count & `hayro` PNG rasterization on a minimal valid synthetic PDF fixture, and encrypted PDF error handling.
  - `crates/mbv-config/tests/` (existing integration test binary): `[services] opds` default & round-trip, `[opds]` setup persistence, `0600` secret isolation, `[reader]` preference persistence.
  - `crates/mbv-client-core/src/app/tests/`: OPDS setup validation/commit/failure/replacement/removal, setup generation fencing, startup independence, and KOSync timestamp conflict reconciliation.
  - `crates/mbv-gui/src/window/**/tests.rs` & `crates/mbv-gui/tests/`: `SlotScreen::Reader` + Focus mode column visibility, `mbv-book://` net provider miss/hit/stale-session settlement, EPUB `EpubNode` painted structure through `DioxusDocument`, and reader keyboard routing precedence. No live network calls, no sleeps, no window opens.

## Risks / Trade-offs

- **PDF rendering performance on very large or complex vector PDFs** -> Running `hayro` on a dedicated background worker thread + 12-page LRU cache + quantized scale steps + adjacent-page prefetching keeps the UI thread completely responsive and makes sequential reading fast.
- **EPUB CSS fidelity vs. safety/readability** -> Stripping arbitrary publisher `<style>` sheets and rendering semantic XHTML elements with `.reader-prose` guarantees Blitz stability (no `:has()` failures, no invisible black-on-dark text) at the cost of ignoring exotic publisher CSS positioning (e.g., fixed-layout EPUBs). Fixed-layout EPUBs are uncommon in Calibre libraries; if ever needed, they can be added later.
- **KOReader XPointer interoperability** -> `mbv` writes and reads `percentage` (`0.0..=1.0`) reliably with KOSync; real KOReader devices use XPointer strings in `progress` alongside `percentage`. Reading `percentage` gives chapter/page-level sync across KOReader and `mbv` without implementing a full DOM XPointer engine, though exact mid-paragraph sync from a real KOReader device maps approximately via chapter byte weights.
- **Blitz scroll-position observation** -> Verify how `mbv-gui` reads/sets scroll offset on scrolling elements in Blitz (via `onscroll` / `scroll_top` or virtualized/anchored scroll container) during the reader UI task; if Blitz lacks programmatic `scroll_top` setting on a container, EPUB mid-chapter restoration can anchor via block slicing or scroll-to-anchor offset cleanly without changing the external contract.
- **Workspace compile time** -> `hayro` and `zip` add compile time to `default-members`; keeping `zip` stripped to `deflate-flate2-zlib-rs` only and `hayro` pure-Rust minimizes impact.
