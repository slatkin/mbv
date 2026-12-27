# gui-ebook-reader Specification

## Purpose

Defines the GUI Client's in-window ebook reader screen (`SlotScreen::Reader`): its default Library-slot placement beside the Queue with a full-window Focus toggle, EPUB chapter-scroll rendering, PDF and CBZ page-by-page rendering, table-of-contents navigation, typography and zoom controls, reading progress persistence and sync, and keyboard/pointer parity.

## Related

- [ADR 0023: One Central Keyboard Router](../../../docs/adr/0023-one-central-keyboard-router.md)
- [ADR 0038: The GUI Window Receives Change-Driven Sections](../../../docs/adr/0038-gui-window-receives-change-driven-sections.md)
- [ADR 0039: The GUI Client Renders With Dioxus Native on Blitz](../../../docs/adr/0039-gui-client-renders-with-dioxus-native-on-blitz.md)
- [KOSync](../../../CONTEXT.md#kosync)
- [Snapcast screen](../../../CONTEXT.md#snapcast-screen)
- [GUI Client](../../../CONTEXT.md#gui-client)
- [Library panel](../../../CONTEXT.md#library-panel)
- [Settings screen](../../../CONTEXT.md#settings-screen)
- [Ebook Reader](../../../CONTEXT.md#ebook-reader)
- [opds-service](../opds-service/spec.md)
- [opds-book-browsing](../opds-book-browsing/spec.md)
- [gui-client](../gui-client/spec.md)
- [gui-toasts](../gui-toasts/spec.md)
- [48 A settled position never moves a reading the reader left](../../../docs/invariants/48-a-settled-position-never-moves-a-reading.md)

## Requirements

### Requirement: Reader opens in the Library panel slot by default with a Focus toggle
Opening an ebook SHALL mount the reader in the Library panel slot with the Queue panel visible beside it by default. A Focus toggle (by pointer or keyboard) SHALL hide the Queue column so the reader fills the window; turning Focus off or closing the reader SHALL restore the Queue column and Books destination. Opening Settings, Playlists, or Snapcast SHALL supersede the reader cleanly without losing saved progress.

#### Scenario: Default open keeps Queue visible
- **GIVEN** the window shows both the Queue column and the Library panel
- **WHEN** the user opens a book from the Books destination
- **THEN** the reader takes the Library panel slot and the Queue column stays visible beside it

#### Scenario: Toggling Focus mode expands the reader across the window
- **GIVEN** the reader is open beside the Queue column
- **WHEN** the user activates the Focus toggle (by pointer or keyboard)
- **THEN** the Queue column hides and the reader fills the full window width

#### Scenario: Closing the reader from Focus mode restores the two columns
- **GIVEN** the reader is open in Focus mode
- **WHEN** the user closes the reader
- **THEN** the Queue column returns and the Books destination is shown again

#### Scenario: A Read that lands after the user left Books opens nothing
- **GIVEN** the user pressed Read on a book in the Books destination
- **WHEN** the book finishes downloading after the user switched to another destination
- **THEN** no reader opens over that destination, and the cached book opens at once on the next Read from Books

### Requirement: Book-internal resources load in process through the book URL scheme
Embedded EPUB images, CBZ image pages, and rasterized PDF page bitmaps SHALL load in process through a dedicated `mbv-book://` route in the window's net provider. No reader resource SHALL trigger an external network request from the document engine. Missing or unreadable book resources SHALL settle cleanly without leaving the document engine stuck waiting on pending image loads.

#### Scenario: EPUB chapter contains embedded illustrations
- **WHEN** an EPUB chapter references an image bundled inside the archive
- **THEN** the image loads via `mbv-book://` from the opened book without touching the network

#### Scenario: Missing image reference inside an EPUB
- **WHEN** an EPUB chapter references an image path absent from the archive
- **THEN** the net provider settles the request cleanly and the rest of the chapter renders normally

### Requirement: EPUB renders chapter-by-chapter vertical scroll with sanitized native elements
An opened EPUB SHALL parse its OPF manifest, spine, and NCX/EPUB 3 navigation TOC, rendering one spine chapter at a time as vertically scrollable sanitized native document elements. Scripts, forms, frames, and arbitrary publisher stylesheets SHALL NOT execute or alter application chrome. Internal chapter and fragment links SHALL navigate within the book when activated.

#### Scenario: Navigating between EPUB chapters
- **WHEN** the user advances to the next chapter or returns to the previous chapter
- **THEN** the reader loads that spine document and scrolls to its start

#### Scenario: Activating an internal cross-reference link
- **WHEN** the user clicks an internal footnote or cross-chapter link inside an EPUB
- **THEN** the reader navigates to the target chapter and fragment without leaving the reader

### Requirement: EPUB offers font size, reading width, and theme controls
While reading an EPUB, the reader toolbar SHALL provide controls to adjust text size within a bounded range and to switch among reading themes (application default dark theme, sepia theme, and light theme). Changes SHALL apply immediately to the open chapter and persist as reader preferences across launches.

#### Scenario: Changing EPUB font size and theme
- **WHEN** the user increases font size or switches the EPUB reading theme to sepia
- **THEN** the chapter re-renders immediately with the new setting and preserves that preference on the next book open and app restart

### Requirement: PDF renders page-by-page using pure-Rust rasterization off the UI thread
An opened PDF SHALL render one page at a time as a rasterized image served via `mbv-book://`. Page rasterization SHALL run on a background worker thread so the window event loop stays responsive, and the reader SHALL pre-render adjacent pages (previous and next) in the background so sequential page turns settle promptly. A password-protected or corrupt PDF SHALL report a clear error state without crashing or closing the application.

#### Scenario: Turning pages in a multi-page PDF
- **WHEN** the user navigates to the next or previous PDF page
- **THEN** the target page displays, page indicators update, and adjacent pages are queued for background pre-rendering

#### Scenario: Opening an encrypted PDF
- **WHEN** the user opens a password-protected PDF
- **THEN** the reader displays an unsupported/encrypted PDF error notice and allows returning to the Books destination cleanly

### Requirement: CBZ renders naturally sorted archive pages page-by-page
An opened CBZ archive SHALL extract the ordered list of supported image entries (JPEG, PNG, WebP, GIF) sorted in natural numeric order (so `page2.jpg` precedes `page10.jpg`) and render one page at a time via `mbv-book://`. Nested directory entries inside the archive SHALL preserve natural path order and ignore non-image metadata files.

#### Scenario: CBZ with unpadded numeric page names
- **WHEN** a CBZ contains `page1.jpg`, `page2.jpg`, and `page10.jpg`
- **THEN** the reader orders them `page1.jpg`, `page2.jpg`, `page10.jpg`

### Requirement: PDF and CBZ offer fit-width, fit-height, zoom, and direct page navigation
While reading a PDF or CBZ, the reader SHALL provide Fit Width, Fit Height, Zoom In, Zoom Out, and direct page navigation (next page, previous page, and jump to page number). Zoom and fit mode changes SHALL apply immediately to the displayed page (re-rasterizing PDF pages at matching resolution when zoomed) and persist as reader preferences.

#### Scenario: Switching fit mode and zooming a PDF or CBZ page
- **WHEN** the user toggles between Fit Width and Fit Height or adjusts zoom
- **THEN** the displayed page updates its scale immediately and remains scrollable when larger than the viewport

### Requirement: Reader provides a Table of Contents drawer
When an EPUB provides a navigation/NCX table of contents or a PDF provides an outline, the reader toolbar and keyboard shortcut SHALL toggle a Table of Contents drawer listing the hierarchy of entries. Selecting an entry SHALL jump directly to its target chapter/fragment (EPUB) or page (PDF) and close the drawer on narrow layouts or keep navigation unobstructed.

#### Scenario: Jumping to a chapter from the TOC drawer
- **WHEN** the user opens the TOC drawer and selects a chapter entry
- **THEN** the reader navigates to that chapter or page immediately

### Requirement: Reader tracks, restores, and syncs reading progress
The reader SHALL track both a format-specific position (EPUB spine index and scroll fraction; PDF/CBZ page index) and an overall completion percentage (`0.0` to `1.0`). Position changes SHALL persist locally (debounced while scrolling and flushed on chapter/page change or close) and push debounced updates to `/kosync/syncs/progress` when KOSync is available. Reopening a book SHALL restore the reconciled latest position; a record naming no chapter or page SHALL open where its percentage falls.

#### Scenario: Closing and reopening an EPUB mid-chapter
- **WHEN** the user reads partway through chapter 4, closes the reader, and reopens the same book
- **THEN** the reader opens directly at chapter 4

#### Scenario: A newer record another reader wrote opens where it says
- **WHEN** KOSync holds a newer record than this device's, whose `progress` token another app wrote
- **THEN** the reader opens at the place that token names — the EPUB chapter its `DocFragment[n]` step names, or the page number a PDF or CBZ writes — and, when the token names no place, at the chapter and scroll fraction or the page its percentage falls in, never at the book's start

#### Scenario: Closing and reopening a PDF or CBZ on a specific page
- **WHEN** the user navigates to page 42 of a PDF or CBZ, closes the reader, and reopens it
- **THEN** the reader opens directly on page 42

### Requirement: Every reader control has keyboard and pointer access
Every reader action reachable by pointer SHALL also have a keyboard path while the reader is active: scrolling or stepping pages, moving between chapters/pages, opening/closing the TOC drawer, toggling Focus mode, adjusting font size or zoom, and closing the reader back to the Books destination.

#### Scenario: Navigating a book solely by keyboard
- **WHEN** the reader is open and the user uses keyboard shortcuts to turn pages/chapters, toggle TOC, toggle Focus mode, and close the reader
- **THEN** every action executes identically to its toolbar pointer control without triggering underlying Library or Queue shortcuts
