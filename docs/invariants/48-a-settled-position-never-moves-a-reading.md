# Invariant 48 — A settled position never moves a reading the reader left

**Scope:** the OPDS reading position and the reader's slot
(`crates/mbv-client-core/src/app/dispatch/opds/progress.rs`,
`crates/mbv-client-core/src/app/dispatch/opds/reader.rs`,
`crates/mbv-client-core/src/app/state/opds_library.rs`,
`crates/mbv-gui/src/window/components/reader/progress.rs`,
`crates/mbv-gui/src/window/app/reader_wiring.rs`).

## The invariant

The `KOSync` record a book opens at is read on a worker, so its answer lands
whenever the server answers. Two rules keep that answer from fighting the
reader that is already reading:

1. The reader's first movement after a book opens reaches the core at once. A
   position that names another place than the one the book opened at marks the
   open reading as moved (`OpdsLibraryState::reader_moved`), and an answer that
   lands after it moves neither the reader nor the local document. The place
   the reader reported is the one the document and its own upload carry.
2. The window shows the reader's slot again only for a Read it has not shown
   yet: the reader frame carries the serial of the Read that opened the book
   (`App::opds_reader_serial`), and a section the core sends again for a
   settled position alone keeps the serial the window already showed.

## Why it matters

A scroll is parked in a three-second idle window before the core hears it, so
the stored record and the core's own state can lag the reader by seconds. A
server whose clock runs ahead — or simply one that answered faster than the
reader's first scroll — then wins the timestamp comparison and yanks the
reading back to a place the user already left, overwriting the local document
with it. The reader looks like it jumped on its own, and the position the user
reached is lost.

The slot has the same shape: every reader section change re-runs the mount
effect, so an answer that only carried a position was enough to lift the reader
over Settings, Playlists, or Snapcast — a screen that had just taken the slot.
Showing it again for that answer is wrong by the same measure as moving the
reading is, because neither is the user asking for the reader.

## How the code upholds it today

- `ProgressDebounce::record` answers a scroll at once while the reading has not
  reported a place other than the one it opened at, and parks every scroll
  after it. A report of the opened place itself is the pane painting where it
  already was, so it neither reports early nor marks the reading moved.
- `App::record_opds_reader_position` marks the open reading moved only when the
  reported place differs from `OpdsLibraryState::reader_position`, and
  `App::apply_opds_reconcile` returns before comparing or saving anything while
  it is set. A new Read clears it with the position it opens at.
- `App::apply_opds_read` takes the next read serial, and `use_reader_mount`
  remembers the serial whose slot it showed: a frame's position change moves
  the mount it kept and leaves the slot to the screen that took it, while a
  frame's new serial shows the reader again where the core settled it.
- The tests that pin the rules are
  `a_record_that_answers_after_the_reading_moved_settles_nothing`
  (`crates/mbv-client-core/src/app/tests/opds_reading/progress.rs`),
  `a_settled_position_never_lifts_the_reader_over_a_screen`,
  `a_readers_first_movement_reaches_the_core_at_once`, and
  `a_read_of_the_held_book_shows_the_reader_again`
  (`crates/mbv-gui/src/window/app/reader_wiring/tests.rs`).
