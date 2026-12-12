# Design

## Context

See proposal.md for motivation. The current state, from a code scout of the
three GitHub issues (1130, 1131, 1132):

- **Marks.** `ListMarks` (`mbv-gui` `gui_core/gui_client_state/marks.rs`) holds a
  `MarkSet { marks, frozen, anchor }` for each `GuiListId`. `MediaList`
  (`mbv-surfaces` `media_list/selection.rs`, `media_list.rs`) holds
  `multi_selection: MarkSelectionState`, `selection_anchor`, `frozen_selection`,
  and `live_range`. Both implement toggle, extend, box-set, and retain. The Queue
  is the only GUI user of `MediaList`; every other GUI list uses `ListMarks`.
  `MarkSelectionState` (`list/marks.rs`) is a plain ordered `Vec` carrier with no
  anchor or range rule. Both copies use `Vec::contains` inside loops over the row
  order.
- **Mute.** `App::reconcile_owner_mute` (`playback_target/local.rs`) runs at each
  status adoption of the shown owner and pushes `SetMute(mute_on)` once per run
  generation when the owner reports a different mute. Invariant 42 explains why:
  a cold start drops the post-play `SetMute`. Six post-play sites also send it.
  The ctrl `UnifiedQueueReplace` command carries no volume or mute. `RemotePlayer`
  drops `_initial_volume`, and the daemon hard-codes volume 100.
- **Picks.** Nine stored picks each filter on read against their own list. The
  stored pick is never cleared, so a pick hidden by a filter comes back when its
  row is listed again. `SectionLedger::collect` (`sections.rs:497-503`) builds the
  projection, which reads picks, before it builds the painted frames and runs
  `retain_painted`.

Constraints: `mbv-surfaces` has no GUI toolkit. `docs/invariants/38` forbids a
second copy of a shape's mechanics. `docs/invariants/14` says one test owns each
contract. No file may pass 800 lines at push; `app_struct.rs` is at 790 and
`emby_projection.rs` at 715.

## Goals / Non-Goals

**Goals:**
- One implementation of each mark rule, shared by `MediaList` and `ListMarks`.
- One code path that sends the owner's mute from `mute_on`.
- One place that owns "a pick counts only while its list shows it", and no way
  for a destination to read a raw pick.

**Non-Goals:**
- No change to the ctrl protocol, the daemon, or `mbv-player` (see D4).
- No change to what a gesture does on any list the user can see.
- `music_track_picks` (`state.rs:134`) applies no listed rule today (it clears
  only on a destination change) and the restore filter at `launch.rs:515-520` is
  a different rule (it filters against the catalog at launch). Neither moves.
- `MediaList`'s cursor, `live_range`, visual mode, and `select_all` stay in
  `MediaList`.

## Decisions

### D1. One `MarkRange<T>` in `mbv-surfaces`, order passed per call

Add `crates/mbv-surfaces/src/list/mark_range.rs`, exported from `list` beside
`MarkSelectionState`. `MarkRange<T: Clone + Eq + Hash>` owns a
`MarkSelectionState<T>` (the marks), `frozen: Vec<T>`, and `anchor: Option<T>`.
It holds no rows. Each rule takes the display order as `&[T]`:

- `select(key)`: a plain press. Clears marks and frozen; the anchor is `key`.
- `toggle(key, order)`: no-op when `key` is not in `order`. Otherwise flip the
  mark, set the anchor to `key`, and freeze the marks. An empty result clears
  the anchor too.
- `extend_to(key, order, fallback)`: no-op when `key` is not in `order`. The
  start is the anchor, else `fallback` (the cursor row when the list has one),
  else `key`. When the start is not in `order`, the marks and frozen set become
  `[key]` and `key` is the anchor. Otherwise the marks are the rows of `order` in
  the `lo..=hi` span or in the frozen set, in display order; the anchor stays.
- `set(keys, order)`: the marks are the rows of `order` that `keys` names; they
  are also the frozen set; the first is the anchor.
- `retain(order, reanchor)`: drop marks and frozen rows not in `order`. An anchor
  not in `order` becomes `reanchor` (the cursor row for `MediaList`, `None` for
  the GUI).

Each call builds a `HashSet` of the frozen set or the keys once, so each rule is
O(rows + marks). `Hash` is the only new bound. `GuiRowKey`, `QueueSlotId`, and
`u8` (the test list) already derive it.

The two copies differed in four places. The shared rule picks one, and neither
changes a gesture a user can see on a list:

| Edge | `MediaList` did | `ListMarks` did | Shared rule |
|---|---|---|---|
| Shift with a vanished anchor | reset marks, left `frozen` stale | reset marks, frozen, anchor | the `ListMarks` rule (a stale frozen set is a bug) |
| Ctrl on a row not in the list | set the anchor | no-op | no-op |
| Anchor vanishes on refresh | re-anchor to the cursor | drop the anchor | `reanchor` argument: cursor for `MediaList`, `None` for the GUI |
| First Shift with no anchor | start at the cursor | start at the pressed row | `fallback` argument: cursor for `MediaList`, `None` for the GUI |

A plain press in `MediaList` clears the anchor and moves the cursor, and the
next Shift press starts at the cursor. In `ListMarks` it sets the anchor to the
pressed row. After the change both set the anchor to the pressed row; the cursor
fallback then matters only before any press.

**Alternatives.**
- `MarkSelectionState<GuiRowKey>` alone as the issue suggests: it holds neither
  the frozen set nor the anchor, so the range rule would stay copied.
- One `MediaList<GuiRowKey>` per GUI list: `MediaList` owns rows, cursor, and
  scroll. The window owns scroll and the core has no cursor
  (`crates/mbv-gui/AGENTS.md`, "List interaction state"), so the GUI would copy
  painted rows into a second owner.

### D2. `MediaList` and `ListMarks` hold `MarkRange`; each keeps what is its own

`MediaList` replaces `multi_selection`, `selection_anchor`, and
`frozen_selection` with one `MarkRange<Target>`. It keeps `live_range`, the
cursor, visual mode, and `select_all`. Its methods in `selection.rs` become thin
callers: they build the order from the selectable rows and pass the cursor row
as `fallback` and `reanchor`. Its `MarkSelection` trait impl delegates to the
inner carrier and keeps `after_mark_mutation` behavior.

`ListMarks` becomes `HashMap<GuiListId, MarkRange<GuiRowKey>>`. It keeps its
public methods, `lists()`, and `retain_painted`. It drops an entry that holds no
mark and no anchor, and a list the window no longer paints, as today. The
rules move out; the per-list keying and the painted-list prune stay, because
they are the GUI's own facts.

### D3. Tests: one test per rule at `mbv-surfaces`, the GUI keeps its own contracts

The rule tests live in `crates/mbv-surfaces/tests/list/mark_range.rs`: plain
press, toggle, extend with the frozen set, extend with a vanished anchor, box
set, retain with and without `reanchor`, and one case for the `fallback`
argument. The duplicate rule tests in `mbv-gui` `marks.rs` and in
`mbv-surfaces/tests/media_list/tests.rs` are removed where this file now owns
the claim. `MediaList` keeps the tests for its cursor, visual mode, and
`select_all`. `ListMarks` keeps the tests for per-list keying, `lists()`, and
`retain_painted`. The `intents/tests.rs` test of the press modes stays: it owns
the press-mode to rule mapping.

### D4. Mute: one sender, post-play pushes stay (user decision)

The user chose this over deleting the pushes. The scout found:

- Sites 1-4 and 6 (`actions.rs:199, 281, 301, 433`; `music/intents.rs:279`) are
  covered by `reconcile_owner_mute` only after the owner's first active status.
  Deleting them leaves the fresh mpv unmuted until then, and invariant 42 says
  an owner that reports no status gets nothing else.
- Site 5 (`pending_playback.rs:45`) sends to the playing queue's owner.
  `reconcile_owner_mute` returns early for any link but the active one, so it
  never covers it. `peer_link.rs:333` asserts the push.
- The Client sends no `initial_volume` on the ctrl path, so mute cannot follow
  volume "the same way" without a new field on `UnifiedQueueReplace`.

The change adds one `App` method in `playback_target/local.rs`, next to
`reconcile_owner_mute`. It sends `PlayerCommand::SetMute(self.mute_on)` to the
owner `Player` the caller passes. `reconcile_owner_mute` and the six post-play
sites call it. `toggle_command_mute` (the `m` key) calls it too after it
flips `mute_on`. Every Client send of `SetMute` whose value is `mute_on` goes
through the method. `reconcile_owner_mute` keeps the memo and the generation
rule; only its send moves. A remote-sent `SetMute` (`ws_event.rs`) carries a
value that is not `mute_on` and stays as it is.

`mute_on` is the one fact; the helper is the one sender; the reconcile is the
one repair. The invariant "the owner's mute equals `mute_on`" then has one
send path and one repair rule.

**Alternatives.**
- Delete the pushes and rely on the reconcile (the issue text): brings back the
  silent-or-audible gap and breaks `peer_link.rs:333`.
- Add a `mute` field and a capability to `UnifiedQueueReplace`: about eight
  sites across `mbv-ctrl`, `mbv-remote-player`, `mbv-daemon`, and `mbv-player`,
  plus a new capability. Older owners still need the push, so two mechanisms
  would remain.

### D5. `Pick<K>`: one rule type, encapsulated, read-time

Add `crates/mbv-gui/src/gui_core/gui_library/pick.rs` and declare it from
`gui_library.rs`. `Pick<K>` wraps `Option<K>` in a private field. Its API:

- `set(K)` and `clear()`;
- `resolve(&self, listed: impl Fn(&K) -> bool) -> Option<&K>`: the stored pick
  when `listed` accepts it, else `None`. This is the only rule;
- `saved(&self) -> Option<&K>`: the stored value for persistence only (the
  launch-state save at `ensure.rs` and `launch.rs`).

Each destination changes its field from `Option<K>` to `Pick<K>`. The map-valued
picks (`favourites_picks`, `music_kept_albums`, `music_artist_pages`) hold
`Pick<String>` values. `picked_if_listed` and the inline `.filter` calls in
`emby_projection.rs`, `favourites.rs`, `home.rs`, `shows_projection/items.rs`,
`music_hero.rs`, `feeds_projection.rs`, `podcasts_projection.rs`, and
`audiobooks.rs` become `resolve` calls. The shows destination keeps its three
`listed` predicates; the second prune in `audiobooks_projection.rs:226-227`
becomes the same `resolve` call. A destination can no longer read a raw pick, so
a new destination cannot skip the rule.

**Why not prune in `GuiClientState` against the painted rows, as the issue
proposes.**
- `SectionLedger::collect` builds the projection (which reads picks) before it
  records painted frames and runs `retain_painted`. A prune after paint leaves
  one frame in which a stale pick still shows a Hero. `a_stale_selection_leaves_no_hero`
  (home and shows) guards that.
- A prune that clears the stored value changes behavior. Today a pick survives
  while a filter hides its row and comes back when the row is listed again.
  The issue's wording ("a stored pick counts only while the list still shows
  it") describes read-time counting, which `resolve` keeps.

The issue's done-when is met: one place owns the rule, and each destination reads
the resolved pick.

### D6. Order: marks, then picks, then mute

Marks (D1-D3) and picks (D5) both touch `gui_client_state/state.rs`, so they run
in one order. Mute (D4) touches only `mbv-client-core` and is independent. The
task groups run marks first, then picks, then mute.

## Risks / Trade-offs

- [The Queue's two edge cases change (D1 table)] → Both follow the rule the GUI
  lists already use. The shared test file asserts each, and the Queue's
  gesture tests in `mbv-surfaces/tests/media_list/` still pass.
- [`MediaList` builds a `Vec` of the selectable targets on each gesture] → One
  allocation per click or drag-box release, not per frame. The prior code did a
  per-gesture pass as well.
- [`Pick<K>` touches about nine destinations in one pass] → Each is a field type
  and a call-site swap that the compiler checks; the existing per-destination
  stale-pick tests stay and prove each destination.
- [`app_struct.rs` is at 790 lines] → The mute change adds no field there. If a
  task adds lines, it moves them out in the same task.
- [`emby_projection.rs` is at 715 lines] → The change removes lines there.
- [The post-play pushes stay, so two senders of `mute_on` still exist
  (post-play and reconcile)] → Both call one method; invariant 42 is updated to
  say so.

## Migration Plan

No data or config migration. The change lands as one PR. Rollback is a revert.
No stored state changes shape: `Pick<K>` is in-memory, and `saved()` returns the
same value the field held.
