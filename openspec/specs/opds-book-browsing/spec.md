# OPDS Book Browsing Specification

## Purpose

Defines the GUI Client's Books Library destination backed by the OPDS Service: catalog navigation modes derived from the OPDS root feed, paginated book browsing, inline search, cover art, Book Hero details and format selection, and launching the in-window reader.

## Related

- [OPDS Service](../../../CONTEXT.md#opds-service)
- [Library panel](../../../CONTEXT.md#library-panel)
- [Ebook Reader](../../../CONTEXT.md#ebook-reader)
- [Service browse dispatch / Browse target](../../../CONTEXT.md#service-browse-dispatch--browse-target)
- [Home view](../../../CONTEXT.md#home-view)
- [opds-service](../opds-service/spec.md)
- [gui-ebook-reader](../gui-ebook-reader/spec.md)
- [service-browse-dispatch](../service-browse-dispatch/spec.md)
- [gui-client](../gui-client/spec.md)

## Requirements

### Requirement: OPDS exposes a Books destination in the Library panel

When the OPDS Service is enabled and Ready, the Library panel SHALL present one Books destination tab after Subsonic destinations and before Feeds. When OPDS is Not configured, Disabled, or has not become Ready, the Books destination SHALL NOT be presented as a browsable catalog.

#### Scenario: OPDS becomes Ready

- **WHEN** the OPDS Service completes startup or setup validation
- **THEN** the Books destination appears in the Library tab bar and navigation rail between Subsonic and Feeds

#### Scenario: OPDS is disabled

- **WHEN** the user disables the OPDS Service in Settings
- **THEN** the Books destination is no longer presented in the Library panel

### Requirement: Browse modes follow the OPDS root feed and support nested navigation

The Books destination SHALL derive its top-level browse modes from the OPDS root navigation feed. Selecting a mode that returns a navigation feed SHALL display its child entries and support drilling down with a back control along the breadcrumb trail. Selecting an acquisition feed SHALL display its books as selectable rows and load subsequent pages on viewport reach when `rel="next"` is present.

#### Scenario: Drilling into an Author or Series feed

- **WHEN** the user selects an Authors or Series navigation mode and activates an entry
- **THEN** the Books destination fetches that entry's child feed and displays its books with a back navigation control to the parent feed

#### Scenario: Reaching the bottom of a paginated book feed

- **WHEN** the user scrolls near the end of a book list whose feed reported a `rel="next"` link
- **THEN** mbv fetches the next page and appends its entries in order without losing scroll position

### Requirement: Books supports inline OPDS search

When the OPDS server advertises a search link, activating inline search within the Books destination SHALL query the OPDS search endpoint and display matching book acquisition entries. Clearing inline search SHALL restore the prior browse mode and list without losing its navigation context.

#### Scenario: Searching for a book title or author

- **WHEN** the user opens inline search in the Books destination and submits a query
- **THEN** mbv queries the server's OPDS search endpoint and displays the returned matching books

#### Scenario: Clearing inline search

- **WHEN** the user clears or dismisses inline search in the Books destination
- **THEN** the destination returns to the previously active OPDS feed

### Requirement: Book rows show covers and reading progress

Each book row in the Books destination SHALL display the book's title, author summary, available supported formats, and cover artwork loaded through the in-process artwork pipeline when the feed provides a cover link. When local or synced reading progress exists for the book, the row SHALL indicate its reading progress state.

#### Scenario: Book with cached progress and cover

- **WHEN** a book entry has a cover link and recorded reading progress
- **THEN** the row paints the loaded cover image and reflects the book's reading progress

### Requirement: Book Hero displays metadata, format selection, and the Read action

Selecting a book row SHALL show a Book Hero with its cover, title, authors, publication metadata, tags, summary, reading progress, supported formats (EPUB, CBZ, PDF), and a Read action. When multiple supported formats exist, selection SHALL default to `EPUB > CBZ > PDF` and allow switching before reading; direct row activation SHALL open the default preferred format. Books with no supported format SHALL disable Read.

#### Scenario: Book with both EPUB and PDF formats

- **WHEN** the user selects a book that offers both EPUB and PDF acquisitions
- **THEN** the Book Hero defaults to EPUB and lets the user switch to PDF before pressing Read

#### Scenario: Book with only an unsupported format

- **WHEN** the user selects a book whose acquisitions include only unsupported formats (such as MOBI)
- **THEN** the Read action is unavailable and the Hero indicates no supported format is present

#### Scenario: Launching Read downloads if uncached and opens the reader

- **WHEN** the user triggers Read on a supported book format
- **THEN** mbv downloads the book into the local cache if not already cached, opens it in the reader screen, and shows download progress feedback until the book is ready

### Requirement: Books is excluded from Home and from playback actions

OPDS books SHALL NOT appear in the Home destination. The Books destination SHALL NOT offer Play, Enqueue, Shuffle, or Emby context-menu actions, and pressing playback queue shortcuts on a book row SHALL NOT mutate the Bound queue.

#### Scenario: Home view with OPDS Ready

- **WHEN** the user opens the Home destination while OPDS is Ready and has recently read books
- **THEN** Home shows no OPDS section or OPDS book entries

### Requirement: Refresh reloads the active OPDS feed in place

Triggering Refresh while in the Books destination SHALL re-fetch the currently active OPDS feed (and root navigation feed if at top level) while preserving the active mode, breadcrumb path, and inline search context where still valid. A failed refresh SHALL retain the previously loaded list and report the failure.

#### Scenario: Refresh succeeds

- **WHEN** the user triggers Refresh in the Books destination
- **THEN** the active OPDS feed reloads and updates the list in place

#### Scenario: Refresh fails while server is unreachable

- **WHEN** the user triggers Refresh and the OPDS server cannot be reached
- **THEN** the previously loaded book list remains visible and an error toast reports the failure
