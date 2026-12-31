# Proposal

## Why

No single module knows whether the ebook reader shows. The Client core holds four loose facts (`reader`, `reader_position`, `reader_moved`, `reader_serial`). The window holds more state in Dioxus signals, moved by three `use_effect` reconcilers and one press function. The two sides agree only through race patches from PR #1166, and the code still has defects that those patches do not cover.

Defects found when the code was read for this proposal (none was reproduced in a live window):

- A settled `KOSync` position does not move a reader that shows. `use_reader_mount` writes the position into the mount, but the effect in `components/reader.rs` that applies it reads no signal, so it does not run again. The next scroll then writes the old place over the newer record.
- A settled position that lands while the book is parked is also lost, because the reader keeps its own older position when it mounts again.
- A Read of the second format of the open book keeps the first format on screen, because the window compares the book id only. The reader then records positions of one format under the other.
- A reader that left Focus mode through a tab switch comes back in Focus mode, because `ReaderKeys` keeps a second copy of the focus.
- A progress report or a Close names no reading. When a second Read lands at the same time, the core applies the report or the Close to the wrong book.
- A book that the user closed can show again when a late position lands before the core drops the book.

## What Changes

- Add one pure state machine, `ReaderLifecycle`, on the window side. Its states are Closed, Active, and Parked. It owns the destination that the book belongs to, the rule for a screen that supersedes the reader, the Focus mode, and the decision to open, move, or drop the mounted book.
- Step the machine where the window applies a section batch, and on each reader press. Remove the reader's three reconciling effects, `ReaderSlot`, `ReaderTabState`, and `destination_pressed_for_reader`. The reader's window state goes from nine signals to three: the lifecycle, the mount, and the reader's keys.
- In the Client core, replace `reader`, `reader_position`, `reader_moved`, `reader_serial`, and `reconciling` with one value for the open reading. It has an identity, `OpdsReadingId`, that each Read makes new.
- Put that identity on the reader section, on each progress report, and on Close. The core ignores a report or a Close for a reading that is not the open one.
- Make the lifecycle the only owner of Focus mode. Remove the copy in `ReaderKeys`.
- Fix the six defects above.
- Specify park and resume. The window has this behaviour today, but no spec describes it.

The layout, the reader controls, the key map, the progress debounce, and the `KOSync` upload rules do not change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `gui-ebook-reader`: adds requirements for the parked book, for Focus mode on return, for what can show the reader, for a settled position, for a Read of another book or format, and for a position that belongs to its own reading.

## Impact

- `crates/mbv-client-core`: `app/state/opds_library.rs`, `app/dispatch/opds/{reader,progress,catalog,worker}.rs`, the exports in `app.rs` and `lib.rs`, and `app/tests/opds_reading*`.
- `crates/mbv-gui`: a new `window/app/reader_lifecycle.rs`; `window/app/{reader_wiring,render,key_router,drain}.rs` and `window/app.rs`; `window/components/reader.rs` and its `keys.rs`; `bridge/frame/reader.rs`; `gui_core/gui_reader.rs`; and their tests.
- Docs: invariant 48 (*A settled position never moves a reading the reader left*), `CONTEXT.md` (new term *Parked book*), and `docs/architecture/gui-client.md`.
- No dependency change, no configuration change, and no ctrl protocol change.
- Other open changes that touch the same area: `colocate-service-runtimes`, `unify-tick-drains-gate-sections`, `remove-gui-bridge-mirrors`, and `gui-settings-window`. `design.md` states the boundary with each one. This change does not depend on any of them.
