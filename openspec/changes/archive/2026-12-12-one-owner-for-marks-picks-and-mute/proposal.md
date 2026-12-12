# Proposal

## Why

A review of the direct commits to main (2026-12-10 to 2026-12-11) found three
rules that have more than one owner: the mark rules (GitHub issue 1130), the
owner's mute (issue 1131), and the rule that a stored pick counts only while the
list shows it (issue 1132). Each copy can drift from the others. The mark rules
already differ at the edges between the Queue and every other list, and the
`m` key, a play, and a status report each set the owner's mute their own way.
One owner for each rule makes one gesture do one action on every screen.

## What Changes

- **Marks (1130).** One range-state type in `mbv-surfaces` owns the mark rules:
  plain press, toggle, extend to the anchor with a frozen set, set from a box,
  and retain against an order. `MediaList` and the GUI's `ListMarks` both hold
  it and keep no copy of the rules. The type uses hashed lookups, so the
  O(rows x marks) loops in `extend_to`, `set`, and `retain_painted` go away.
  The four edge differences between the two copies resolve to one rule
  (see design.md, D1).
- **Mute (1131).** `reconcile_owner_mute` stays the reconcile rule. One `App`
  method becomes the only code that sends `SetMute(mute_on)` to an owner.
  `reconcile_owner_mute` and the six post-play sites call it. The post-play
  pushes stay: the scout found that none is safe to delete (see design.md, D4).
  A new test covers a cold-start play with mute on.
- **Picks (1132).** One `Pick<K>` type in the GUI library owns the rule. Each
  destination stores its pick in a `Pick<K>` and reads it only through
  `Pick::resolve`, which returns the stored pick only while the list still
  lists it. The nine destination copies, and `picked_if_listed`, are removed.
- Two stale doc comments in `emby.rs` and `shows_projection.rs` that describe a
  fallback to the first row (removed in `312061c37`) are corrected.

No user-visible behavior changes, except two edge cases on the Queue (the
vanished-anchor Shift press and a Ctrl press on a row not in the list). Both
follow the GUI list rule after this change.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

None. This is a refactor. `media-list-multi-select` already requires uniform
multi-selection across canonical lists; the change makes the code match it, and
no requirement changes. The change sets `skip_specs: true`.

## Impact

- `crates/mbv-surfaces`: a new `list/mark_range.rs`; `media_list.rs` and
  `media_list/selection.rs` hold the new type; `MarkSelectionState` stays the
  carrier inside it.
- `crates/mbv-gui`: `gui_core/gui_client_state/marks.rs` (`ListMarks`), the pick
  fields and readers in `gui_core/gui_library/` (feeds, podcasts, audiobooks,
  Emby, favourites, home, shows, music), `gui_client_state/state.rs`.
- `crates/mbv-client-core`: `app/state/playback_target/local.rs`,
  `app/dispatch/actions.rs`, `app/dispatch/queue/pending_playback.rs`,
  `app/music/intents.rs`.
- Docs: invariant 42, `docs/architecture/gui-client.md`, `CONTEXT.md` (*Mark*).
- No protocol change, no new dependency, no config change.
