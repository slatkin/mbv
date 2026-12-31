# Design

## Context

See `proposal.md` for the motivation. This section gives only the facts that shape the approach.

**Who holds what today**

| Fact | Owner today | Why it exists |
| --- | --- | --- |
| Open book bytes and identity | `OpdsLibraryState::reader` | The Read action ends in the core |
| Settled opening position | `OpdsLibraryState::reader_position` | Carried to the mount |
| "The reading moved" | `OpdsLibraryState::reader_moved` | Refuses a late `KOSync` answer |
| "This is a new Read" | `OpdsLibraryState::reader_serial` | A settled position and a Read reach the window as the same section change |
| Pending settle request | `OpdsLibraryState::reconciling` | Refuses a stale answer |
| Reader shows, Focus mode | `ReaderSlot` signal in `app.rs` | Paint and the key gate |
| Focus mode, second copy | `ReaderKeys::focus` | The `f` key |
| Book's tab, resume on return | `ReaderTabState` signal | Park and resume |
| Mounted book, last Read shown | `mount`, `opened`, `shown` signals | Tell a new book from a repeated section |
| Previous screens, previous tab | two `screens_before` signals, `tab_before` | Edge detection inside effects |

**Facts about the platform**

- `Sections::apply_batch` writes every section of one batch in one call. `Drain::dispatch` (`window/app/drain.rs`) calls it, and already compares facts before and after the write for the pin state. The next render comes after that call.
- A `use_effect` runs after a render. The first render after a batch therefore paints the old reader state. `ReaderSlot::yielded` exists only to mask that one frame.
- `use_effect` in `dioxus-hooks` 0.8.0-alpha.4 (the locked version) runs again only when a signal that its body read changes. The reseed effect in `components/reader.rs` compares plain props with `seeded.peek()`, so a new `position` prop does not run it. This is why a settled position does not move a mounted reader. The conclusion comes from the source code; it was not reproduced in a live window.
- A one-element keyed list remounts its child when the key changes (`diff_keyed_children` in `dioxus-core`). `ToastStack` already uses keyed children.
- `GuiLibraryTabFrame` carries a stable `TabIdentity`. The tab `position` changes when a Service adds or removes a destination.
- `App::apply_opds_read` opens a book only while Books is the active destination, so the destination of a new reading is the one that the same batch shows.

## Goals / Non-Goals

**Goals:**

- One module answers "does the reader show, is it in Focus mode, is a book parked", and tests can run it without a window, a document, or a signal.
- One identity separates one reading from the next, on both threads.
- State that contradicts itself cannot be written, such as Focus mode on a parked book.

**Non-Goals:**

- To move the OPDS state to another module of the core (`colocate-service-runtimes`).
- To gate `Section::Reader` (`unify-tick-drains-gate-sections`).
- To delete `GuiReaderBook` or another bridge type (`remove-gui-bridge-mirrors`).
- To restore the exact scroll offset inside a chapter. The reader opens at the start of the recorded chapter today, and it still does.
- To change `ProgressDebounce` or the upload queue.

## Decisions

### D1: The lifecycle lives on the window side

`ReaderLifecycle` is a plain Rust type in `crates/mbv-gui/src/window/app/reader_lifecycle.rs`. It names no Dioxus type. The core keeps the open book, its bytes, and its recorded position.

- **[ADR 0036](../../../docs/adr/0036-gui-library-panel-owns-its-interaction-state.md)** gives the front end the interaction state of the Library panel, overlays included. It gives the core the data selection, the loads, and the actions. "Which book is open" is the data selection. "Does the reader cover the panel" is interaction state.
- **[ADR 0039](../../../docs/adr/0039-gui-client-renders-with-dioxus-native-on-blitz.md)** keeps that split for the in-process window.
- **[ADR 0038](../../../docs/adr/0038-gui-window-receives-change-driven-sections.md)** makes a batch atomic, so the window can step the machine once for each batch with facts that agree with each other.
- **Latency.** Park, resume, and Focus mode must act in the frame of the press. The key router also needs the answer synchronously on each keydown. A core-side machine adds a channel crossing, a tick, and a batch to each of these, and the window would need a predicted copy to hide that. The predicted copy is the split state that this change removes.
- **[ADR 0042](../../../docs/adr/0042-the-client-core-names-no-client.md) and [ADR 0043](../../../docs/adr/0043-clients-are-separate-crates-over-one-client-core.md)** keep window layout facts out of `mbv-client-core`.

Alternative rejected: a machine in `gui_core` on the core thread. It sees the active destination and the open screens without a race, but it has the latency above, and it cannot hold the parsed document.

No new ADR is necessary, because this decision applies ADR 0036.

### D2: States, events, and outputs

```rust
enum ReaderState {
    /// `dismissed` is a reading the user closed that the core can still send.
    Closed { dismissed: Option<OpdsReadingId> },
    Active { book: OpenBook, focus: bool },
    /// `returns`: a return to the book's destination resumes the reader.
    Parked { book: OpenBook, returns: bool },
}

struct OpenBook {
    reading: OpdsReadingId,
    document: ReaderDocument,          // book id + format
    position: OpdsReadingPosition,     // the last position the core settled
    home: Option<TabIdentity>,         // the destination the book opened from
    moved: bool,                       // the user moved this reading
}

pub(super) struct ReaderLifecycle {
    state: ReaderState,
    facts: ReaderFacts,                // the facts of the last batch
    heading: Option<TabIdentity>,      // the last destination pressed or reported
}

pub(super) enum ReaderEvent {
    Sections(ReaderFacts),
    DestinationPressed(Option<TabIdentity>),
    ShowLibrary,
    Resume,
    SetFocus(bool),
    Moved,
    Close,
}

pub(super) struct ReaderFacts {
    reading: Option<HeldReading>,      // id, document, position
    destination: Option<TabIdentity>,
    superseded: bool,
}

pub(super) enum MountStep { Keep, Open, Seek, Drop }
pub(super) enum ReaderView { Hidden, Parked, Showing { focus: bool } }

impl ReaderLifecycle {
    pub(super) fn step(&mut self, event: ReaderEvent) -> MountStep;
    pub(super) fn view(&self) -> ReaderView;
}
```

The interface is `step`, `view`, and `Default`. `ReaderView` has three variants that exclude each other. Focus mode exists only while the reader shows, and the parked controls exist only while it does not.

`view()` answers:

- `Showing { focus }` for Active while `facts.superseded` is false.
- `Parked` for Parked while `facts.superseded` is false, `home` is `Some`, and `home` equals `facts.destination`.
- `Hidden` in all other cases.

Alternative rejected: one struct with `open`, `focus`, and `parked` fields. It is what `ReaderSlot` and `ReaderTabState` are now, and it lets a stale focus stay on a closed reader.

### D3: Transitions

A `Sections` event runs these rules in this order, and then stores the new facts:

| # | Condition | Next state | Mount step |
| --- | --- | --- | --- |
| 1 | No reading in the facts | `Closed { dismissed: None }` | `Drop` if a book was open, else `Keep` |
| 2 | Closed, and the reading is `dismissed` | no change | `Keep` |
| 3 | A new reading of another document, or any new reading while Closed | `Active { focus: false }`, `home` = the facts' destination, `moved` = false | `Open` |
| 4 | A new reading of the open document | the same as 3 | `Seek` |
| 5 | The same reading, another position, `moved` false | position updated, place kept | `Seek` |
| 6 | The same reading, another position, `moved` true | position updated, place kept | `Keep` |
| 7 | `superseded` changed to true | Active or Parked becomes `Parked { returns: false }` | no effect |
| 8 | The destination changed, and it is not `home` | Active becomes `Parked { returns: true }` | no effect |
| 9 | The destination changed to `home`, and `superseded` is false | `Parked { returns: true }` becomes `Active { focus: false }` | no effect |

Rules 1 to 6 are exclusive. Rules 7 to 9 run after them in the same step. A change of destination also sets `heading`.

The other events:

| Event | From | To |
| --- | --- | --- |
| `DestinationPressed(home)`, `facts.superseded` is false | Active | `Parked { returns: false }` |
| `DestinationPressed(home)`, `facts.superseded` is true | Active | no change |
| `DestinationPressed(other)` | Active | `Parked { returns: true }` |
| `DestinationPressed(home)`, `heading` is not `home` | `Parked { returns: true }` | `Active { focus: false }` |
| `ShowLibrary` | Active | `Parked { returns: false }` |
| `Resume` | Parked | `Active { focus: false }` |
| `SetFocus(on)` | Active | `Active { focus: on }` |
| `Moved` | Active or Parked | `moved` = true |
| `Close` | Active or Parked | `Closed { dismissed: Some(reading) }`, mount step `Drop` |

Each `DestinationPressed` sets `heading` after its rule. An event with no row for the current state changes nothing. `DestinationPressed(None)` is Home or a tab that the section does not hold, and it counts as another destination.

Four points that are easy to get wrong:

- **`heading` and `facts.destination` are two facts.** `heading` moves on a press, before the core answers. A batch that is not related to the press can still name the old destination. Rules 8 and 9 compare facts with facts, so such a batch changes nothing. The press rule compares with `heading`, so a fast press away and back does not leave the book parked.
- **A Read that lands under a screen is Active and hidden.** Rule 7 acts only on the change to `superseded`. A screen that was already open does not park the new reading, and the reader shows when that screen closes. This is the behaviour today when the control of the screen closes it.
- **A press on `home` can close a screen.** A destination press also closes Playlists (`open_destination` in `components/library_section.rs`), and Snapcast and Settings (`open_gui_library_position` in the core thread). While a screen covers an Active reader, the user presses `home` to go back to the book and not to leave it. The press thus keeps the reader Active, and the reader shows when the batch closes the screen. Today this press parks the book, which is a defect.
- **A book that was parked with `returns: true` loses it when a screen opens** (rule 7). This is the behaviour today.

### D4: `OpdsReadingId` replaces the serial and the loose fields

In `mbv-client-core`:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OpdsReadingId(u64);

pub struct OpdsReading {
    pub id: OpdsReadingId,
    pub book: OpdsReaderBook,
    pub position: OpdsReadingPosition,
    pub(in crate::app) settling: Option<u64>,   // the pending KOSync request
}
```

`OpdsLibraryState` holds `reading: Option<OpdsReading>` in place of `reader`, `reader_position`, `reader_moved`, `reader_serial`, and `reconciling`.

- **The id is the serial of the Read request** (`next_read_request`). That counter never resets, so no two readings share an id, and no second counter is necessary. `apply_opds_completion` passes the request to `apply_opds_read`.
- **`reader_moved` goes.** Its one reader is `apply_opds_reconcile`. A reported position that differs from `reading.position` now sets `settling` to `None`. The late answer then fails `opds_request_is_current`, which is the check that already refuses every stale answer.
- **`reconciling` moves into the reading**, so it cannot outlive it. The request serial names one reading, so `OpdsReconciled` and the book check in `apply_opds_reconcile` go. `OpdsReply::Reconcile` carries only the server's answer, and `OpdsReconcileAsk` keeps only `document`.
- **`App::opds_reading()`** replaces `opds_reader_book`, `opds_reader_position`, and `opds_reader_serial`.
- **A test seam** `OpdsReadingId::for_test(u64)` is behind `cfg(any(test, feature = "test"))` and `#[doc(hidden)]`, because the window tests need two different ids.

Alternative rejected: compare the `Arc` of the book bytes. Each Read makes a new allocation, so it would work, but it hides the identity in a pointer, and a report cannot carry it.

Alternative rejected: keep `reader_serial` and add ids to the commands. That is two identities for one thing.

### D5: The bridge carries the identity in both directions

- `GuiReaderFrame::read: u64` becomes `reading: OpdsReadingId`.
- `GuiReaderCommand::ReportProgress` and `Close` each get `reading: OpdsReadingId`. `SavePreferences` does not, because preferences belong to no book.
- `App::record_opds_reader_position(reading, position, percentage)` and `App::close_opds_reader_book(reading)` do nothing when `reading` is not the open one. An ignored Close also flushes no upload.

### D6: The window has two "moved" facts for two different jobs

The core retires its pending settle when a different position arrives (D4). That protects the recorded position. `OpenBook::moved` protects the reader on screen: a settled position can already be on its way to the window when the user makes the first move. The window is the only side that knows about that move in time.

The adapter sends `Moved` for each report whose position is not the place where the reader opened. The event changes the state once for each reading.

Alternative rejected: only the core's rule. It leaves a short interval in which the reader jumps back, which invariant 48 forbids.

### D7: The adapter steps the machine where the batch lands

`reader_wiring.rs` keeps one handle, `ReaderWindow`, that holds three signals (`lifecycle`, `mount`, `keys`), the `BookResourceHost`, the section stores, and the `CoreLink`. `use_reader_window` makes it in the root before `use_window_drain`, and provides it as a context.

- `Drain` gets the handle. `WindowEvent::Batch` calls `reader.sections_changed()` directly after `apply_batch`. It reads the stores with `peek`, builds `ReaderFacts`, and steps the machine. Paint never sees sections and reader state that disagree, so `ReaderSlot::yielded` and `use_reader_reset` go.
- `on_destination_opened` calls `reader.press(press)`. It resolves the position to a `TabIdentity` through the Library section's tabs. It ignores a press that is not `HeaderPress::Destination`.
- `show_library`, `resume`, `set_focus`, and `close` each step one event. `close` also sends `GuiReaderCommand::Close` with the reading's id.
- The adapter writes the lifecycle signal only when the step changed the value, so a batch that changes nothing for the reader does not render the root again.
- One private function, `superseded(&Sections)`, names the screens that supersede the reader.

The adapter carries out the mount step:

| Step | Work |
| --- | --- |
| `Keep` | Nothing |
| `Open` | `host.open_book`, then a new mount and `ReaderKeys::for_book` |
| `Seek` | The mount takes the new reading id, the new position, and `seek + 1`. `keys.position` becomes the opened position, and the pending request is cleared. The text size, theme, fit, zoom, and contents drawer do not change |
| `Drop` | `host.close_book`, no mount, default keys |

A headless test tree has no core link and no book host in context. The handle holds both as `Option`, as it does today for the link.

### D8: `ReaderHost` remounts for each opening

`ReaderMount` gets `reading: OpdsReadingId` and `seek: u64`. `reader_pane` paints `ReaderHost` as a one-element keyed list with the key `"{reading}:{seek}"`.

A new opening then gets a new progress sink, a new "where the reader opened" cell, and a new scroll fraction. The reseed effect, the `seeded` signal, and `ReaderKeys::reseed` go. `ReaderHost` gives the sink the position that `keys` holds at mount. That is also correct for a resume.

A sink that goes hands over the position that waited. After a `Seek` that position is older than the settled one and must not be recorded. The sink therefore reports through `ReaderWindow::report(reading, seek, progress)`, which drops a report whose `reading` or `seek` is not the current mount's. When the reader is parked or superseded the mount stays, so its last report still goes out.

Alternative rejected: repair the reseed effect with a signal. It would still leave the sink, the scroll fraction, and the opened position of the old opening in place, and each needs its own reset.

### D9: Focus mode has one owner

`ReaderKeys::focus`, `ReaderKeys::toggle_focus`, and the `followed` effect in `Reader` go. The `f` key sets `ReaderRequest::ToggleFocus`. `Reader` answers it as the toolbar's toggle does, with `on_focus(!focus_mode)`. `ReaderHost` passes the `focus_mode` prop from `ReaderView`.

### D10: Paint and keys read `ReaderView`

`slot_screen`, `reader_columns`, and `ReaderColumn` take a `ReaderView` in place of `ReaderSlot` and `parked_bar`. The key router calls `route_reader_key` with `matches!(view, ReaderView::Showing { .. })`, and `reader_step` goes. A Read that lands under Playlists or Snapcast therefore takes no key from that screen.

### D11: Boundaries with the other open changes

| Change | Boundary |
| --- | --- |
| `colocate-service-runtimes` | It decides where `OpdsLibraryState` lives. This change decides which fields it has. It moves the file whole to `state/services/opds/library.rs`. The change that lands second rebases. |
| `unify-tick-drains-gate-sections` | It gates `Section::Reader`. After this change the section has two sources: `opds_library.reading` and `config.reader`. The first changes when a Read lands, when a settle is applied, on Close, and on `OpdsLibraryState::clear`. The machine steps on every batch and reads the held section, so a batch without the reader section is safe. A Sync that sends the same reading again gives `Keep`. |
| `remove-gui-bridge-mirrors` | It can remove `GuiReaderBook`. This change edits only `GuiReaderFrame::read` and the command ids. |
| `gui-settings-window` | Settings moves to its own window and then covers no panel. The implementation that lands second removes Settings from `superseded(&Sections)`, which is the only site. |
| `close-music-model-seam` | No shared code. |

### D12: Test ownership

Each contract has one owner ([invariant 14](../../../docs/invariants/14-test-ownership.md)):

| Contract | Owner |
| --- | --- |
| Every transition in D3 and every `view()` answer | `reader_lifecycle/tests.rs`, pure |
| A report or a Close for another reading changes nothing | `mbv-client-core` `app/tests/opds_reading/progress.rs` |
| A settle that lands after a move settles nothing in the document | the existing test there |
| A batch reaches the mount and the keys, and a report carries its reading | `reader_wiring/tests.rs`, headless document |
| The `f` key and the toolbar both ask for the Focus toggle | the existing key and page tests, changed |
| The layout for each `ReaderView` | `app/tests/reader.rs`, the existing case table, changed |

The tests of the removed effects go with them. A replaced regression test keeps its PR #1166 citation in the test that takes over its contract.

## Risks / Trade-offs

- [Rule order in one `Sections` step is easy to break] → D3 fixes the order, and the case table has a case where a new reading and a superseding screen arrive in one batch.
- [A reader that is replaced by another book loses up to three seconds of scroll progress] → The core has already replaced the book, so it cannot record the position. Today that position is written under the wrong book. This needs a second book to land while the user has gone back to the first one.
- [`open_book` parses the book in the drain task] → It parses on the same thread today, inside an effect. The work does not change.
- [A settled position now moves a reader on screen, which did not happen before] → It is what the specs require. `moved` and the core's rule stop it after the user's first move.
- [A book with no recorded position opens at `Start`. If the pane reports its own opening place after the idle time, the core sees a different position and retires a settle that is still pending] → This is the behaviour today, and it needs an answer slower than three seconds. This change does not alter the debounce.
- [Each step clones and compares the lifecycle value] → The value holds a few short strings and no book bytes, and a batch arrives only when a section changed.

## Migration Plan

One pull request. There is no stored data, no configuration, and no protocol to migrate. To roll back, revert the change.
