# Tasks

## 1. Workspace Dependencies and Crate Scaffolding

- [ ] 1.1 Add pinned workspace dependencies in `Cargo.toml` (`quick-xml = { version = "0.43.0", default-features = false }`, `zip = { version = "9.10.1", default-features = false, features = ["deflate-flate2-zlib-rs"] }`, `hayro = "0.10.0"`, `hayro-syntax = "0.10.0"`, `base64 = { version = "0.23.1", default-features = false, features = ["std"] }`) and scaffold `crates/mbv-opds` and `crates/mbv-ebook` in workspace `members` and `default-members`; verify with `make checks PKG=mbv-opds && make checks PKG=mbv-ebook`.

## 2. OPDS Service Crate (`mbv-opds`)

- [ ] 2.1 Implement `OpdsError` and the OPDS 1.2 Atom XML + OpenSearch parser (`parse_feed`, `parse_opensearch_template`, navigation entries, acquisition entries, pagination `rel="next"`, cover links, relative href resolution, supported format filtering `EPUB > CBZ > PDF`) in `crates/mbv-opds/src/`; verify with contract tests in `crates/mbv-opds/tests/opds.rs` covering navigation, acquisition, pagination, multi-format priority, relative URL resolution, and OpenSearch parsing (`make test PKG=mbv-opds`).
- [ ] 2.2 Implement the synchronous `OpdsClient` (RFC 7617 HTTP Basic Auth over `mbv-net`/`ureq`) for root validation, feed fetching, search, cover bytes, and streaming book download, plus the KOReader 12-offset partial-MD5 hasher (`koreader_partial_md5`) and KOSync client (`probe_kosync`, `get_progress`, `put_progress` handling HTTP `200`/`400`/`401`/`404`/`503`); verify with hermetic mocked HTTP and partial-MD5 vector tests in `crates/mbv-opds/tests/opds.rs` (`make test PKG=mbv-opds`).
- [ ] 2.3 Implement `BookCache` (bounded 512 MiB LRU book file cache under `<cache_dir>/opds/books/`, purge helper) and `ReadingProgressStore` (atomic temp-file + rename persistence under `<state_dir>/opds/progress.json`, timestamp reconciliation helper); verify with temp-dir unit/integration contract tests in `crates/mbv-opds/tests/opds.rs` (`make test PKG=mbv-opds && make checks PKG=mbv-opds`).

## 3. Ebook Format Crate (`mbv-ebook`)

- [ ] 3.1 Implement `EbookError`, `BookFormat` (`Epub`, `Cbz`, `Pdf`), and the EPUB reader (`META-INF/container.xml` -> OPF manifest & spine, EPUB 3 Nav + EPUB 2 NCX TOC parsing, ZIP resource extraction, relative path resolution, and sanitized XHTML-to-`EpubNode` AST conversion dropping `<script>`/`<style>`/`<iframe>`/`<form>`) in `crates/mbv-ebook/src/epub.rs` + `epub/`; verify with synthetic in-memory ZIP EPUB contract tests in `crates/mbv-ebook/tests/ebook.rs` (`make test PKG=mbv-ebook`).
- [ ] 3.2 Implement the CBZ reader (ZIP image filtering for JPEG/PNG/WebP/GIF, ignoring `__MACOSX/` and dotfiles, natural numeric path sorting, page byte extraction) in `crates/mbv-ebook/src/cbz.rs`; verify with natural-ordering and non-image-filtering contract tests in `crates/mbv-ebook/tests/ebook.rs` (`make test PKG=mbv-ebook`).
- [ ] 3.3 Implement the PDF reader using `hayro 0.10.0` and `hayro-syntax 0.10.0` (page count, natural page dimensions, outline/TOC extraction, encrypted-PDF error reporting, and `render_page_png` unpremultiplied RGBA8 -> PNG encoding via workspace `image` `png` feature) in `crates/mbv-ebook/src/pdf.rs`; verify with synthetic valid-PDF rasterization and encrypted-PDF error contract tests in `crates/mbv-ebook/tests/ebook.rs` (`make test PKG=mbv-ebook && make checks PKG=mbv-ebook`).

## 4. Configuration and Credentials (`mbv-config`)

- [ ] 4.1 Add `Service::Opds` (`"opds"`, defaulting to enabled in `[services]`), `OpdsSetup` (`[opds]` table: `server_url`, `username`, `revision`), `ReaderSettings` (`[reader]` table: `epub_font_size_px`, `epub_theme`, `page_fit_mode`, `page_zoom_percent`), `TabIdentity::OpdsBooks`, and `0600` isolated `opds.json` credential persistence + `save_opds_setup` / `remove_opds_setup` in `crates/mbv-config/src/` without modifying `mbv_queue::ServiceKind`; verify with config round-trip, default-enabled, and `0600` secret isolation contract tests in `crates/mbv-config/src/tests/` (`make test PKG=mbv-config && make checks PKG=mbv-config`).

## 5. Client Core OPDS Service and Browse State (`mbv-client-core`)

- [ ] 5.1 Wire `Opds` Service runtime, setup generation counter, `SetupService::Opds` validation/test/save/remove/enablement workers, independent startup (counting enabled configured OPDS for empty-setup routing), and replacement/removal purge of `<cache_dir>/opds/` and `<state_dir>/opds/progress.json` into `crates/mbv-client-core/src/app/`; verify with core lifecycle, validation failure, generation-fence, and startup-independence contract tests in `crates/mbv-client-core/src/app/tests/` (`make test PKG=mbv-client-core`).
- [ ] 5.2 Add OPDS catalog browse state, root navigation feed loading, breadcrumb stack navigation, paginated acquisition fetching, inline OPDS search, `ImageSource::Opds` authenticated cover art fetching into `mbv-images`, book download orchestration, and KOSync reconciliation/debounced upload workers to `crates/mbv-images/src/` and `crates/mbv-client-core/src/app/`; verify with browse dispatch, pagination, download-cache reuse, and KOSync timestamp-reconciliation contract tests in `crates/mbv-client-core/src/app/tests/` (`make test PKG=mbv-client-core && make checks PKG=mbv-client-core`).

## 6. Settings Page and Books Destination (`mbv-gui` + `mbv-ui-model` / `mbv-ui-msg`)

- [ ] 6.1 Add `GuiSettingsSection::ServiceOpds` beneath the Services group heading directly after Subsonic and before Feeds, carrying the OPDS Service state, Enable toggle, URL/username/password form (Save, Test, Remove, never echoing password in frames), and KOSync availability indicator; verify with Settings sidebar order and OPDS form contract tests in `crates/mbv-gui/src/window/settings/tests.rs` (`make test PKG=mbv-gui`).
- [ ] 6.2 Add `GuiDestinationKind::Books` (positioned after Subsonic and before Feeds with `GuiLibraryIcon::Books`, excluded from Home and from playback/queue actions), OPDS root-mode selector pills, breadcrumb Back control, paginated book list (`GuiListId::new("library:opds")` with `GuiListAct::RowsInView` next-page loading), server-backed inline search on `GuiListFilterFrame` / `LibraryListHeader` (bypassing local title-substring filtering in `painted_rows` for server-owned results), `mbv-art://localhost/card/...` cover loading via `RowsInView` + `ImageSource::Opds`, and Book Hero (metadata, description, reading progress, `EPUB > CBZ > PDF` format selector, and Read action); verify with destination ordering, icon mapping, format-priority, and stale-destination normalization tests in `crates/mbv-gui/` (`make test PKG=mbv-gui && make checks PKG=mbv-gui`).

## 7. `mbv-book://` NetProvider and Background Book Resource Host (`mbv-gui`)

- [ ] 7.1 Implement the in-process `BookResourceHost` worker thread (owning the active `OpenBook` tagged by monotonic `session_id`, bounded 16-entry ZIP resource LRU, bounded 12-page PDF PNG LRU, quantized scale-step rendering, and cancellable `N+1`/`N-1` adjacent-page prefetch) and wire `mbv-book://localhost/...` into `MbvNetProvider` in `crates/mbv-gui/src/window/net.rs` (settling stale/missing requests with `Bytes::new()`); verify with `MbvNetProvider` hit, miss, stale-session, and PDF prefetch contract tests in `crates/mbv-gui/src/window/net/tests.rs` (`make test PKG=mbv-gui`).

## 8. Ebook Reader Screen (`SlotScreen::Reader`), Focus Mode, and Controls (`mbv-gui`)

- [ ] 8.1 Add `SlotScreen::Reader` to `crates/mbv-gui/src/window/app/render.rs` and `crates/mbv-gui/src/window/app.rs` (mounted in the Library panel slot beside Queue by default, with `focus_mode` collapsing `queue_visible` to `false` for full-window reading and restoring two columns on toggle-off, reader close, or superseding by Settings/Playlists/Snapcast); verify with headless layout-visibility tests in `crates/mbv-gui/src/window/app/tests/` (`make test PKG=mbv-gui`).
- [ ] 8.2 Implement the Reader component tree (`crates/mbv-gui/src/window/components/reader.rs` + `reader/`) for EPUB chapter-by-chapter vertical scroll (`EpubNode` -> native Dioxus `rsx!`, `mbv-book://` images, internal link navigation, font-size & theme controls), PDF & CBZ page-by-page viewing (`mbv-book://` pages, Fit Width / Fit Height / Zoom controls, page navigation, encrypted-PDF error state), TOC drawer, toolbar controls, and debounced/flush-on-close progress reporting; add scoped `.reader-prose` and theme CSS rules in `crates/mbv-gui/assets/app.css` and regenerate `assets/app.generated.css` with `make gui-css`; verify with headless `DioxusDocument` painted-structure tests in `crates/mbv-gui/src/window/components/reader/tests.rs` (`make test PKG=mbv-gui`).
- [ ] 8.3 Wire reader keyboard routing into `crates/mbv-gui/src/window/app/key_router.rs` so active reader keys (`Esc`, `f`, `t`, scroll/page/chapter navigation, zoom/fit, font size) execute cleanly without leaking to Queue or Library shortcuts; verify with reader key-routing precedence contract tests in `crates/mbv-gui/src/gui_core/input/tests.rs` (`make test PKG=mbv-gui && make checks PKG=mbv-gui`).

## 9. Vocabulary and Full Workspace Verification

- [ ] 9.1 Update `CONTEXT.md` with the new domain terms (`OPDS Service`, `KOSync`, `Ebook Reader`) and ensure `Service` / `Remote Service` / `Services view` definitions include OPDS; verify with `make docs-links`.
- [ ] 9.2 Run full workspace formatting, lint, test, and line-count gates (`make format && make checks && make test && make check-code-file-lines && make docs-links`) and resolve any failures before handoff.

## Workflow follow-up

- After user review and live acceptance testing against `https://read.poo.town/`, sync deltas and archive the change via `/openspec-archive-change` as the final commit before merge.
