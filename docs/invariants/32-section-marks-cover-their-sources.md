# Invariant 32 — A section mark covers every source that can change the section

**Scope:** the GUI Client's section ledger (`crates/mbv-gui/src/sections.rs`,
`SectionLedger::collect`), the origin mark table (`crates/mbv-gui/src/sections/marks.rs`,
`marks_for_origin`), the playhead sample (`crates/mbv-gui/src/sections/playhead_compare.rs`,
`PlayheadCompare`), the step that records each landed event's origin and marks from it
(`crates/mbv-gui/src/core_thread/step.rs`), and the test-only audit
(`CoreThread::set_section_audit_for_test`). Landed by the `gui-change-driven-sections` change and
reworked onto the one mailbox by `event-driven-core-mailbox`.

## The invariant

A gated section builds only while a mark names it. A source that can change a gated section's built
value SHALL set that mark on the path that ran the change — the origin row of the event that landed,
the input that ran, the deadline that fired, or the playhead sample that moved. A gated section whose
source changed with no mark stays stale in the window until the next input, with no error anywhere.

## Why it matters

The mark is the only signal a gated section build gets. There is no revision inside `App` and no
compare that runs without a mark. A missed mark is silent: the core builds nothing, sends nothing,
logs nothing, and the window keeps painting the old value for as long as no input arrives.

The mark also decides whether the step pays for a collect at all. `collect` runs only when an origin
landed, a non-`Art` and non-`Layout` input ran, a due deadline fired, or a restart or a `sync` asked
for it, so a source the step changes with no mark and no change beside it stays stale *and* sends
nothing. An input arrives only when the user acts, so a missed mark can hide for a whole session.

## How the code upholds it today

- The one mailbox names its source. Every background event an `App` worker reports is an `AppEvent`
  variant of `AppInbox`, and the phase that reads it records an `EventOrigin` in the step's
  `EventReport`. A step never reads a receiver to find out what changed: the origins are the record.
- The table is one function, `marks_for_origin(EventOrigin) -> &'static [Section]`, over an
  exhaustive `match` with no wildcard arm, so a new `EventOrigin` variant fails the build until it has
  a row. An empty slice is a documented no-op: the origin changes no gated source.

  | Origin | Marks |
  | --- | --- |
  | `StartupWorkers`, `HomeLink` | every gated section |
  | `Library` | `Library`, `Settings`, `Playlists`, `Snapcast`, `Reader` |
  | `ClientLibraryFetch`, `AudiobookshelfSetup`, `OwnerEvent`, `FeedTab`, `FeedAdd`, `EmbySocket`, `AudiobookshelfSocket` | `Library`, `Settings`, `Playlists` |
  | `Search` | `Search` |
  | `CardImages` | `Library` |
  | `Snapcast` | `Snapcast`, `Settings` |
  | `OwnerStatus`, `QueueTransfer`, `NotifActions`, `Sessions`, `Cast` | none |

  `Library` marks `Reader` for an OPDS library event and `Snapcast` because the Library build can
  close the Snapcast screen.
- The step marks from the report. `step` applies `marks_for_origin` to every origin in
  `report.origins()` after the worker phase, and on a restart it applies the origins read so far and
  collects on the next step.
- The input phase marks what it runs. A key, a Library, Settings, Playlists, Snapcast, or pin
  command, a list, Hero, or summary act, a press or right press pointer act, and an outside press
  mark every gated section. A reader command marks `Reader` and `Library`, because the Books Hero
  paints the same progress. A pointer activity, a layout report, an art request, and the window's
  video-route facts mark nothing: they change only compared sections. A `sync` marks nothing and
  releases what the window holds, so the batch carries every present section again.
- The deadline pass marks its two Library sources. A navigation-idle gate that opened and an art
  retry that came due both mark `Library` through the same in-view row fetch. A toast expiry runs
  the collect and marks nothing, because the toasts section is compared.
- The playhead sample marks the lists that paint it. `PlayheadCompare` samples the playing track and
  the open book once per collect and marks `Library`, `Search`, and `Playlists` when either moved.
  It is the only sampled fact left: the deadline samples moved to the step's due-deadline pass.
- The gated list is `GATED_SECTIONS`: `Theme`, `Library`, `Search`, `Settings`, `Playlists`,
  `Snapcast`, and `Reader`. `adopt_marked_gated` builds them in one order, and it adopts `Snapcast`
  after `Library` because `library::build` can close the Snapcast screen; `audit_clean_gated` keeps
  the same order, so the audit cannot compare a Snapcast frame the Library build has just closed.
- The Snapcast stream art is a request, not a build. After the gated adopts, `collect` calls
  `gui_snapcast_request_stream_art` on the value the `Snapcast` slot holds, on every collect, so an
  evicted or interrupted stream image gets its retry with no frame built for it.
- The ledger marks every gated section once at construction, so a new window gets every gated
  section's first build without any input.
- The audit is the guard the compiler cannot give. `test_core_with` calls
  `CoreThread::set_section_audit_for_test(true)`, so every core-thread test builds each clean gated
  section on each collect and panics when the build differs from the last built value. Production
  never turns it on.

## Where it still fails

- The compiler forces a row for a new origin, not a correct one: an empty slice compiles. The
  origins that mark nothing today (`OwnerStatus`, `QueueTransfer`, `NotifActions`, `Sessions`,
  `Cast`) change no gated source, and a later change that adds gated work to one of them must add
  its row on the same change.
- A drain the step runs outside a phase records its origin by hand: `drain_client_event` records
  `ClientLibraryFetch` and `drain_gui_search_results` records `Search`, both inside the step's own
  drain after the worker phase. A drain added there that records nothing has no mark site, and
  `App::drain_image_fetches` records nothing today because the work it starts reaches no gated
  source.
- An `App` path that changes a gated source with no event, no input, and no due deadline gives the
  step neither a mark nor a collect: state a step mutates directly, outside the phases, is
  invisible.
- `collect` runs conditionally, so a step that changes a gated source, records no origin, and moves
  nothing else is neither built nor audited. The audit covers the collects that run, not every step.
- A test that changes `App` state between steps with no event and no input reports as an audit
  failure, because the next clean build differs from the last built value. Such a seed goes through a
  real event seam or a test-only mark seam (`mark_startup_landing_for_test`,
  `mark_library_landing_for_test`), never through bare `App` mutation.
