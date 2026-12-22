# Performance baselines

Issue #896: the allocation and hasher fixes in this change are structural,
not measured. These benchmarks are the baseline each fix is judged against:
a fix with no gain beyond noise is reverted.

## Hot paths

- GUI core step (`mbv-gui`, bench `benches/sections.rs`): one `CoreInput`, one
  `CoreThread::step`, one emitted batch, over seven fixtures built from the
  `mbv` `test`-feature stubs and the in-memory `MockHttp` — an idle 50-slot
  queue, a playing 50-slot queue, a Grouped Music library with 2,000 artists
  and 6,000 albums (one picked), a Shows tree with 300 series, Home with
  50 Continue rows and 100 recent rows, Search with 200 results, and Settings
  on its F2 section. The batch crosses the window channel as a Rust value, so
  the bench reports no payload size.
- GUI list window (`mbv-gui`, bench `benches/list_window.rs`): the per-key cost
  over one open Music tree of ~10,000 painted rows (200 artists x 5 albums x 10
  tracks, every node open). One fixture times the Library list key route with a
  bare Down key; the other times a viewport measurement with a selection near
  the list's end, its height alternating by one pixel so the reveal path runs.
  The key step measures the layout the view publishes once per revision, so no
  key press walks the frame.

## The Podcasts tree frame

The Podcasts tree frame carries every episode row of every band, open or closed
(`crates/mbv-gui/src/gui_core/gui_library/podcasts_projection/neutral.rs`): the
window's `/` filter and its open nodes run over the frame's rows, and the window
owns the filter text, so a filter that matches an episode title under a closed
band needs that band's children in the frame — the core cannot build the open
band's children alone.

`RowsInView` reports only the row ids the window painted, so it never asks for a
closed band's rows; a saved pick that names a row under a closed band resolves
against the frame's rows. What the frame trims instead: one thumbnail per show,
cloned to that show's rows and the panel's `Recent` card; a row key minted from
borrowed ids into one buffer; and each row's progress read from a map nested by
show then episode, so a per-row lookup allocates no key
(`crates/mbv-ui-model/src/audiobookshelf_browse/podcast.rs`).

## Running the benches

```sh
cargo bench -p mbv-gui --bench sections
cargo bench -p mbv-gui --bench list_window
```

Benches are manual runs, never part of `cargo nextest`. Baseline medians
live in the PR description, not here: the numbers depend on the machine.
`[profile.bench] debug = 1` keeps readable criterion profiles without
paying for full debug builds.
