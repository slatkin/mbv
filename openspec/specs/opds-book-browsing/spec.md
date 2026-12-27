# opds-book-browsing Specification

## Purpose

Defines the GUI Client's Books Library destination backed by the OPDS Service: the whole catalog painted as the app's standard library tree (one letter band per surname group, one author row per author, the author's books as leaves), a local `/` filter over the loaded rows, cover art, Book Hero details and format selection, and launching the in-window reader.

## Related

- [ADR 0018: Service-Independent Interactive Architecture](../../../docs/adr/0018-service-independent-interactive-architecture.md)
- [ADR 0036: The GUI Library Panel Owns Its Interaction State](../../../docs/adr/0036-gui-library-panel-owns-its-interaction-state.md)
- [ADR 0051: Wide Hero Pane Sits Right Of The List](../../../docs/adr/0051-wide-hero-pane-sits-right-of-the-list.md)
- [Service](../../../CONTEXT.md#service)
- [Subsonic Service](../../../CONTEXT.md#subsonic-service)
- [OPDS Service](../../../CONTEXT.md#opds-service)
- [Service state](../../../CONTEXT.md#service-state)
- [Bound](../../../CONTEXT.md#bound)
- [Home view](../../../CONTEXT.md#home-view)
- [Feeds Service / Feeds tab](../../../CONTEXT.md#feeds-service--feeds-tab)
- [Navigation rail](../../../CONTEXT.md#navigation-rail)
- [Library panel](../../../CONTEXT.md#library-panel)
- [Settings screen](../../../CONTEXT.md#settings-screen)
- [Ebook Reader](../../../CONTEXT.md#ebook-reader)
- [Tree list](../../../CONTEXT.md#tree-list)
- [opds-service](../opds-service/spec.md)
- [gui-ebook-reader](../gui-ebook-reader/spec.md)
- [service-browse-dispatch](../service-browse-dispatch/spec.md)
- [gui-client](../gui-client/spec.md)
- [gui-library-icons](../gui-library-icons/spec.md)
- [gui-toasts](../gui-toasts/spec.md)
- [gui-tree-navigation](../gui-tree-navigation/spec.md)
- [38 A repeated GUI shape has one mechanics owner](../../../docs/invariants/38-repeated-gui-shapes-have-one-mechanics-owner.md)
- [40 Every art surface names each Service's cover source](../../../docs/invariants/40-every-art-surface-names-each-services-cover-source.md)

## Requirements

### Requirement: OPDS exposes a Books destination in the Library panel
When the OPDS Service is enabled and Ready, the Library panel SHALL present one Books destination tab after Subsonic destinations and before Feeds. When OPDS is Not configured, Disabled, or has not become Ready, the Books destination SHALL NOT be presented as a browsable catalog.

#### Scenario: OPDS becomes Ready
- **WHEN** the OPDS Service completes startup or setup validation
- **THEN** the Books destination appears in the Library tab bar and navigation rail between Subsonic and Feeds

#### Scenario: OPDS is disabled
- **WHEN** the user disables the OPDS Service in Settings
- **THEN** the Books destination is no longer presented in the Library panel

### Requirement: The whole OPDS catalog loads page by page
The Books destination SHALL fetch the OPDS root feed, resolve the feed that holds the whole catalog from it, and land that feed's books page by page by following the feed's own `rel="next"` link. It SHALL NOT present browse-mode controls, a Back control, a breadcrumb, or next-page rows. A page link the walk already asked, or a book id it already landed, SHALL end the walk rather than repeat it.

#### Scenario: The root feed names a sub-catalog
- **WHEN** the root feed holds no book and names a child catalog the client can follow
- **THEN** the destination fetches that catalog and paints its books, with no mode selector and no navigation trail on the window

#### Scenario: A catalog spans several pages
- **WHEN** the feed holding the whole catalog reports a `rel="next"` link
- **THEN** the destination fetches every page in order as it paints the rows already landed, without the user reaching the end of the list

#### Scenario: The next link points back to a page already asked
- **WHEN** a page's `rel="next"` link names a URL the walk already fetched
- **THEN** the walk ends with the books already landed and asks nothing again

#### Scenario: The catalog cannot be loaded
- **WHEN** the root feed names no book feed within the walk's bound, or a request fails while the catalog holds no book
- **THEN** the list paints its failure notice, a toast reports the failure, and every row that landed stays

### Requirement: The Books catalog paints as the standard library tree
The Books destination SHALL paint the whole catalog as the app's standard library tree: one letter band for each three-letter group of author surnames that holds a book (`A-C` through `Y-Z`, with `#` last), one expandable author row for each author under it, and that author's books as leaves. Authors SHALL order by surname and books by title, a book that names no author SHALL sit under one `Unknown author` row in `#`, and every row SHALL come from the shared tree parts.

#### Scenario: The catalog arrives as bands, authors, and books
- **WHEN** the Books destination holds a catalog of books by several authors
- **THEN** it paints one band per surname group, that band's authors ordered by surname, and each author's books ordered by title as leaves under the author's row

#### Scenario: A book names no author
- **WHEN** a catalog book names no author
- **THEN** it appears as a leaf under one `Unknown author` row in the `#` band

#### Scenario: An author row opens under its band
- **WHEN** the user opens one author row
- **THEN** that author's books paint as leaves below it, and every other author row under the band stays closed

#### Scenario: The open rows survive a restart
- **WHEN** the user restarts mbv after leaving one band and one author row open in the Books destination
- **THEN** that band and that author row open again over the catalog's rows

### Requirement: The list filter narrows the loaded catalog locally
The list header's `/` filter in the Books destination SHALL narrow the painted rows to the books the loaded catalog holds, matching them on this side and asking the server nothing. Clearing the filter SHALL paint every loaded row again.

#### Scenario: Filtering by title or author
- **WHEN** the user types into the `/` filter over the loaded catalog
- **THEN** the tree narrows to the matching books and no request reaches the OPDS server

#### Scenario: Clearing the filter
- **WHEN** the user clears the `/` filter
- **THEN** every loaded row paints again

### Requirement: Book rows show covers
Each book leaf SHALL paint the book's title, its author credit, and its cover artwork loaded through the in-process artwork pipeline when the feed names a cover link, and the book placeholder when it names none. A book row SHALL carry no Play, Enqueue, or other playback verb.

#### Scenario: Book with a cover
- **WHEN** a book entry carries a cover link
- **THEN** the row paints the cover the image cache serves for it

#### Scenario: Book with no cover
- **WHEN** a book entry carries no cover link
- **THEN** the row paints the book placeholder rather than another medium's icon

### Requirement: Book Hero displays metadata, format selection, and the Read action
Selecting a book row SHALL show a Book Hero with its cover, title, authors, publication date, categories, summary, the reading progress this device recorded for the picked format, supported formats (EPUB, CBZ, PDF), and a Read action. When multiple supported formats exist, selection SHALL default to `EPUB > CBZ > PDF` and allow switching before reading; direct row activation SHALL open the format the selector marks. Books with no supported format SHALL disable Read.

#### Scenario: Book with both EPUB and PDF formats
- **WHEN** the user selects a book that offers both EPUB and PDF acquisitions
- **THEN** the Book Hero defaults to EPUB and lets the user switch to PDF before pressing Read

#### Scenario: Book with only an unsupported format
- **WHEN** the user selects a book whose acquisitions include only unsupported formats (such as MOBI)
- **THEN** the Read action is unavailable and the Hero indicates no supported format is present

#### Scenario: Launching Read downloads if uncached and opens the reader
- **WHEN** the user triggers Read on a supported book format
- **THEN** mbv downloads the book into the local cache if not already cached, paints the neutral opening toast until the book is ready, and opens it in the reader screen

#### Scenario: A book carries recorded reading progress
- **WHEN** the user selects a book whose picked format has recorded progress
- **THEN** the Hero shows that percentage beside the book's categories

### Requirement: Books is excluded from Home and from playback actions
OPDS books SHALL NOT appear in the Home destination. The Books destination SHALL NOT offer Play, Enqueue, Shuffle, or Emby context-menu actions, and pressing playback queue shortcuts on a book row SHALL NOT mutate the Bound queue.

#### Scenario: Home view with OPDS Ready
- **WHEN** the user opens the Home destination while OPDS is Ready and has recently read books
- **THEN** Home shows no OPDS section or OPDS book entries

### Requirement: Refresh reloads the whole OPDS catalog in place
Triggering Refresh in the Books destination SHALL walk the catalog again from the feed that holds it while the published list keeps serving the tree, and SHALL publish the reloaded catalog whole when the walk ends, so no band, author row, or pick moves while it reloads. The open rows and the picked book SHALL survive while the reloaded catalog still holds them, and the rows of books the server no longer holds SHALL go. A failed refresh SHALL retain the published list and report the failure.

#### Scenario: Refresh succeeds
- **WHEN** the user triggers Refresh in the Books destination
- **THEN** every page of the catalog reloads, the list paints the reloaded books, and the open band and author row stay open

#### Scenario: Refresh drops the picked book
- **WHEN** the reloaded catalog no longer holds the picked book
- **THEN** the list paints the reloaded rows and the Book Hero closes with no pick

#### Scenario: Refresh fails while server is unreachable
- **WHEN** the user triggers Refresh and the OPDS server cannot be reached
- **THEN** the previously loaded book list remains visible and an error toast reports the failure
