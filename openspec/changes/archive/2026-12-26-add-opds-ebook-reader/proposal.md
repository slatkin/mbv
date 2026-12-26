# Proposal

## Why

`mbv` already unifies media browsing across Emby, Audiobookshelf, Subsonic, and Feeds in a single native Blitz window, and its Blitz HTML/CSS rendering engine can display ebooks natively without embedding a browser or disturbing audio/video playback in `mbv-owner`. Adding an OPDS ebook Service (with optional KOSync progress sync as exposed by Calibre-Web-Automated) and an in-window EPUB/PDF/CBZ reader lets users browse and read their Calibre-Web-Automated library right inside `mbv` while listening to audio in the background.

## What Changes

- **New `mbv-opds` crate**: Protocol-level OPDS 1.2 Atom XML client (HTTP Basic Auth) for root catalog discovery, navigation and acquisition feeds, pagination, OpenSearch queries, cover fetching, and ebook downloads, plus an optional KOSync client (`/kosync/users/auth`, `GET/PUT /kosync/syncs/progress`) using the same HTTP Basic Auth credentials and the 12-offset KOReader partial-MD5 document checksum, plus local book caching and local reading-progress persistence.
- **New `mbv-ebook` crate**: Pure-Rust format parsing and page/chapter preparation for **EPUB** (ZIP + OPF spine + NCX/EPUB3 Nav TOC + sanitized XHTML-to-AST converter), **CBZ** (ZIP + naturally sorted image pages), and **PDF** (`hayro` pure-Rust CPU rasterizer + PDF outline extraction), completely free of GUI toolkit dependencies.
- **Singleton OPDS Service in `mbv-config` and `mbv-client-core`**:
  - Persist `[opds]` setup (`server_url`, `username`, optional KOSync flag) and `[services] opds` enablement in `config.toml`, with the password stored only in a `0600` Service secret file (`opds.json`), never in `config.toml`, logs, or frames.
  - Validate setup against `/opds` before commit; auto-detect `/kosync` availability on startup/setup without failing when disabled (`503`) or absent (`404`).
  - Keep OPDS completely decoupled from playback and queue authority: no `QueueItem`, no `mbv_queue::ServiceKind` variant, and no changes to `mbv-owner`, `mbvd`, `mbv-ctrl`, or `mbv-daemon`.
- **Books Library destination in `mbv-gui` / `mbv-client-core`**:
  - Present one `Books` destination tab (ordered after Subsonic and before Feeds) with the books icon when OPDS is enabled and Ready.
  - Drive browse modes from the server's OPDS root navigation feed (New, All Books, Authors, Series, Categories, Shelves, etc.), support paginated book lists, inline library search, cover artwork through the image cache, and a Book Hero showing metadata, description, reading progress, format selector (defaulting to `EPUB > CBZ > PDF`), and a Read action.
  - Explicitly NOT wired into Home ("Continue Reading") or Global Search in this change.
- **In-window Ebook Reader (`SlotScreen::Reader`) in `mbv-gui`**:
  - Default layout opens the reader in the Library panel slot beside the Queue panel (matching the Snapcast and Playlists screen slot), with a **Focus toggle** that collapses the Queue column so the reader fills the window and restores the two-column layout when toggled off or closed.
  - Serve book-internal resources (EPUB images, CBZ image pages, rasterized PDF page PNGs) through a new `mbv-book://localhost/...` route on `MbvNetProvider`, with PDF page rasterization running off the UI thread and adjacent-page prefetching.
  - EPUB renders chapter-by-chapter vertical scroll as native Dioxus elements with TOC drawer, internal link navigation, font-size controls, and reading themes (App/Dark, Sepia, Light).
  - PDF and CBZ render page-by-page with fit-width, fit-height, zoom controls, page jumping, and (for PDF) outline/TOC drawer.
  - Persist reading progress locally and sync two-way with `/kosync` (latest timestamp wins) when supported by the server.
- **Settings UI**: Add the OPDS Service page under Settings -> Services (URL, username, password, Test, Save, Remove, Enable toggle, and KOSync status indicator).

## Capabilities

### New Capabilities
- `opds-service`: Singleton OPDS Remote Service lifecycle, credential handling, OPDS 1.2 Atom XML catalog/search/download client, auto-detected KOSync reading-progress sync (HTTP Basic Auth + KOReader partial MD5), local book cache, and local reading-progress storage.
- `opds-book-browsing`: The OPDS `Books` Library destination — OPDS navigation feed modes, paginated book lists, inline OPDS search, cover art, Book Hero metadata/format selection (`EPUB > CBZ > PDF`), and Read launch.
- `gui-ebook-reader`: The GUI Client's `SlotScreen::Reader` surface — Library-slot default beside Queue with full-window Focus toggle, `mbv-book://` resource serving, EPUB chapter-scroll reader (sanitized XHTML AST, TOC, internal links, font size, themes), PDF page-by-page `hayro` reader (background rasterization, zoom/fit, TOC), CBZ page-by-page reader (zoom/fit), progress persistence/sync, and keyboard/pointer controls.

### Modified Capabilities
- `service-management`: Extend singleton Remote Service lifecycle, setup validation, replacement, and removal rules to cover the OPDS Service (stored in `0600` secret file, purging only OPDS Service-owned cache/progress on replacement or removal).
- `service-enablement`: Add the persisted `opds` flag under `[services]` (default `true`).
- `service-independent-startup`: Count an enabled, configured OPDS Service as a configured Remote Service for startup routing, and start it independently after the first frame without blocking other Services.
- `service-browse-dispatch`: Add the OPDS `Books` destination to exhaustive browse dispatch (positioned after Subsonic and before Feeds) with concrete OPDS browse state and no playback/queue submission or Emby context menu.
- `gui-settings-screen`: Add the OPDS Service page beneath the Services group heading in the Settings sidebar (between Subsonic and Feeds).
- `gui-library-icons`: Assign the books icon as the default icon for the OPDS Books destination.
- `gui-client`: Define `SlotScreen::Reader` in the Library panel slot and its Focus toggle that collapses the Queue column while reading and restores it when toggled off or closed.

## Impact

- **New workspace crates**: `crates/mbv-opds/` and `crates/mbv-ebook/` (added to workspace `members` and `default-members`).
- **Modified workspace crates**: `crates/mbv-config/`, `crates/mbv-images/`, `crates/mbv-client-core/`, `crates/mbv-ui-model/`, `crates/mbv-ui-msg/`, `crates/mbv-keybinds/`, and `crates/mbv-gui/` (plus `assets/app.css` and regenerated `assets/app.generated.css`).
- **Untouched crates**: `mbv-queue`, `mbv-ctrl`, `mbv-daemon`, `mbv-owner`, `mbvd`, `mbv-remote-player`, `mbv-player`, `mbv-cast`, `mbv-android`.
- **New dependencies** (pinned to exact latest stable versions in `design.md`): `quick-xml`, `zip`, `hayro` (+ `hayro-syntax`), `base64`; reuses existing workspace `md-5`, `ureq`, `image`, `serde`, `serde_json`, `time`, `tracing`.
- **Docs**: Update `CONTEXT.md` with OPDS Service and Ebook Reader vocabulary alongside implementation.
