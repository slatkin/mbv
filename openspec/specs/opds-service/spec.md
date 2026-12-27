# opds-service Specification

## Purpose

Defines the singleton OPDS Remote Service: its configuration and credential isolation, OPDS 1.2 Atom XML catalog and book download protocol, automatic KOSync reading-progress discovery and two-way synchronization, local book cache, and independence from playback owners and queues.

## Related

- [ADR 0018: Service-Independent Interactive Architecture](../../../docs/adr/0018-service-independent-interactive-architecture.md)
- [ADR 0044: The Owner Runs From Its Own Program](../../../docs/adr/0044-the-owner-runs-from-its-own-program.md)
- [Service](../../../CONTEXT.md#service)
- [Remote Service](../../../CONTEXT.md#remote-service)
- [Subsonic Service](../../../CONTEXT.md#subsonic-service)
- [OPDS Service](../../../CONTEXT.md#opds-service)
- [KOSync](../../../CONTEXT.md#kosync)
- [Service setup](../../../CONTEXT.md#service-setup)
- [Service state](../../../CONTEXT.md#service-state)
- [Service replacement](../../../CONTEXT.md#service-replacement)
- [Service removal](../../../CONTEXT.md#service-removal)
- [Service credential](../../../CONTEXT.md#service-credential)
- [Service-owned state](../../../CONTEXT.md#service-owned-state)
- [Setup generation](../../../CONTEXT.md#setup-generation)
- [Owner admission / Service eligibility](../../../CONTEXT.md#owner-admission--service-eligibility)
- [Player owner](../../../CONTEXT.md#player-owner)
- [Playback output](../../../CONTEXT.md#playback-output)
- [Owner program](../../../CONTEXT.md#owner-program)
- [mbvd](../../../CONTEXT.md#mbvd)
- [Bound](../../../CONTEXT.md#bound)
- [Ebook Reader](../../../CONTEXT.md#ebook-reader)
- [service-management](../service-management/spec.md)
- [service-enablement](../service-enablement/spec.md)
- [service-independent-startup](../service-independent-startup/spec.md)
- [opds-book-browsing](../opds-book-browsing/spec.md)
- [gui-ebook-reader](../gui-ebook-reader/spec.md)
- [43 Every path to Ready runs the one post-Ready step](../../../docs/invariants/43-every-path-to-ready-runs-the-one-post-ready-step.md)
- [48 A settled position never moves a reading the reader left](../../../docs/invariants/48-a-settled-position-never-moves-a-reading.md)

## Requirements

### Requirement: OPDS is a singleton Remote Service
mbv SHALL model one singleton OPDS Remote Service beside Emby, Audiobookshelf, and Subsonic, with its own Service state, setup generation, and Service-owned state. Its state SHALL be one of Not configured, Disabled, Connecting, Ready, Needs authentication, or Unavailable. Its connection or failure SHALL NOT delay or alter any other Service.

#### Scenario: OPDS is unreachable at start
- **WHEN** OPDS is configured and enabled and its server does not answer at start
- **THEN** the window opens, every other Service initializes independently, and OPDS enters Unavailable while preserving its stored setup and credential

#### Scenario: OPDS is not configured
- **WHEN** no OPDS setup is stored
- **THEN** OPDS is Not configured and mbv sends no request to any OPDS server

### Requirement: OPDS setup validates against the OPDS root feed before commit
mbv SHALL accept a server URL, a username, and a password for OPDS setup. Before committing a setup or reporting a successful test, mbv SHALL authenticate via HTTP Basic authentication against the OPDS root feed (`/opds`, or the configured URL when it already ends with `/opds`) and verify that it parses as a valid Atom OPDS feed. A rejected credential, unreachable server, or non-OPDS response SHALL NOT overwrite a prior setup.

#### Scenario: Valid OPDS setup commits
- **WHEN** the user submits a server URL, username, and password whose `/opds` request returns a valid OPDS Atom feed
- **THEN** mbv persists the setup and credential and transitions OPDS to Ready with no restart required

#### Scenario: Server rejects credentials during validation
- **WHEN** the server answers the validation request with an authentication rejection
- **THEN** mbv reports the rejection without committing the candidate setup and leaves any prior setup unchanged

#### Scenario: Server returns non-OPDS content
- **WHEN** the server answers the validation request with a non-XML or non-Atom payload
- **THEN** mbv reports validation failure and does not commit the candidate setup

### Requirement: OPDS credentials are isolated local secrets
mbv SHALL store the OPDS password only in an isolated OPDS Service secret file restricted to the current user (mode `0600`). The password SHALL NOT be written to `config.toml`, logs, or window frames. Every authenticated OPDS and KOSync request SHALL carry the username and password via RFC 7617 HTTP Basic authentication.

#### Scenario: OPDS setup is saved
- **WHEN** OPDS setup commits
- **THEN** the server URL and username are persisted in `config.toml` and the password is written only to the `0600` OPDS secret file

#### Scenario: Runtime authentication rejection
- **WHEN** a previously Ready OPDS server rejects stored credentials with an authentication error
- **THEN** OPDS transitions to Needs authentication without deleting the saved setup

### Requirement: OPDS parses Atom catalog feeds, pagination, and acquisitions
The OPDS client SHALL parse OPDS 1.2 Atom XML feeds into navigation entries and acquisition entries (identity, title, authors, summary, published date, categories, covers, and supported acquisition download links). It SHALL resolve relative hrefs against the feed URL, resolve each feed's `rel="next"` link, decide whether a feed holds the whole catalog or names a child catalog to fetch, and fetch books and covers with HTTP Basic auth.

#### Scenario: A feed names the whole catalog
- **WHEN** the feed on display holds no book but names a whole-catalog entry (`All`, `Alphabetical Books`, or a complete-list href ending in `/00`) or a book index (`Books`, or a path ending in `/books`)
- **THEN** mbv reports that feed's resolved URL, which the catalog walk fetches next

#### Scenario: A feed names no book feed
- **WHEN** the feed on display holds no book and names no navigation entry the walk can follow
- **THEN** the walk ends without a guess and the Books destination reports the failure

#### Scenario: Acquisition feed is paginated
- **WHEN** an acquisition feed includes a `rel="next"` link
- **THEN** mbv exposes the next-page URL so additional books can be fetched in order without duplicating prior entries

#### Scenario: Book exposes multiple formats
- **WHEN** an acquisition entry lists multiple `http://opds-spec.org/acquisition` links
- **THEN** mbv retains every supported format link (EPUB, CBZ, PDF) with its MIME type and optional length and ignores unsupported formats for reading

### Requirement: KOSync reading-progress sync is auto-detected and optional
When OPDS connects or validates, mbv SHALL probe `/kosync/users/auth` on the server's origin using the same HTTP Basic authentication credentials to detect KOSync availability. A 2xx response SHALL enable two-way KOSync progress sync; a disabled response (HTTP 503), missing endpoint (HTTP 404), or other non-2xx response SHALL mark KOSync unavailable without failing OPDS or preventing local reading.

#### Scenario: Server has KOSync enabled
- **WHEN** OPDS connects to a server whose `/kosync/users/auth` accepts the Basic Auth credentials
- **THEN** OPDS reports KOSync as available and syncs reading progress for opened books

#### Scenario: Server has KOSync disabled or absent
- **WHEN** `/kosync/users/auth` responds with HTTP 503 or HTTP 404
- **THEN** OPDS stays Ready, reports KOSync as unavailable, and persists reading progress locally only

### Requirement: Reading progress uses KOReader partial MD5 and timestamp reconciliation
For each downloaded book file, mbv SHALL compute its 32-character lowercase hex KOReader partial-MD5 checksum (1024-byte samples at 12 offsets: `0` and `1 KiB` through `1 GiB` by powers of four). Local reading progress SHALL persist per book and format on disk. When KOSync is available, opening a book SHALL reconcile `GET /kosync/syncs/progress/<partial_md5>` with local progress by keeping the newer timestamp, and position updates SHALL push debounced `PUT /kosync/syncs/progress` requests.

#### Scenario: Remote progress is newer than local progress
- **WHEN** a book is opened and KOSync returns a progress record with a newer timestamp than local progress
- **THEN** the reader opens at the remote progress position and updates local progress to match

#### Scenario: Local progress is newer than remote progress
- **WHEN** a book is opened and local progress has a newer timestamp than the remote KOSync record
- **THEN** the reader opens at the local position and pushes the local progress to KOSync

#### Scenario: KOSync request fails transiently while reading
- **WHEN** a progress upload fails due to a network or server error
- **THEN** local reading progress is still saved and reading continues uninterrupted

### Requirement: Downloaded books are cached locally and purged on Service replacement or removal
mbv SHALL cache downloaded book files locally under the user cache directory, keyed by book identity and format, enforcing a bounded LRU byte budget so reopening a cached book avoids re-downloading it. Replacing or removing the OPDS Service SHALL purge all cached books, local reading progress, and loaded catalog state belonging to the previous OPDS setup.

#### Scenario: Reopening a previously downloaded book
- **WHEN** the user opens a book and format that already exists in the local cache
- **THEN** mbv loads the book from the cache without downloading the archive again

#### Scenario: OPDS Service is replaced or removed
- **WHEN** the user replaces the OPDS server URL or removes the OPDS Service
- **THEN** mbv deletes cached OPDS books, local OPDS reading progress, and catalog state while leaving every other Service untouched

### Requirement: OPDS has no playback owner or queue coupling
The OPDS Service SHALL NOT create queue items, SHALL NOT participate in Owner admission, and SHALL NOT send commands to or require state from `mbv-owner`, `mbvd`, or any playback output. Active audio or video playback SHALL continue unaffected while browsing OPDS or reading a book.

#### Scenario: Reading while audio plays
- **WHEN** the user browses the OPDS catalog or opens an ebook while music or a podcast is playing in the Player owner
- **THEN** playback continues uninterrupted and the Bound queue is unchanged
