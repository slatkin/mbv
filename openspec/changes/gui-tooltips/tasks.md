# Tasks

## 1. Tooltip Framework Core

- [x] 1.1 Create `crates/mbv-gui/src/window/tooltip.rs` and `crates/mbv-gui/src/window/tooltip/machine.rs` implementing `TOOLTIP_ATTRIBUTE` (`"data-tooltip"`), `tooltip_attr`, `SHOW_DELAY` (500 ms), `WARM_GRACE` (300 ms), `TooltipMachine`, `TooltipStore`, and `VisibleTooltip`; add unit tests with `RecordingClock` in `tooltip/tests.rs` verifying the cold 500 ms delay, cancel-before-delay, instant sibling switch while visible, 300 ms warm grace window and cool-down reset, and post-interaction `suppressed_node` suppression until hover changes node. Verify with `make test PKG=mbv-gui`.
- [x] 1.2 Create `crates/mbv-gui/src/window/tooltip/hover.rs` implementing `hovered_tooltip(&BaseDocument) -> Option<TooltipTarget>` (nearest ancestor `data-tooltip`, empty-attribute opt-out, `get_client_bounding_rect`, Blitz `NodeId` identity); add unit tests over `DioxusDocument` verifying nested-element resolution, empty opt-out, disabled-button hover resolution, and distinct `node_id` across sibling buttons with identical text. Verify with `make test PKG=mbv-gui`.
- [x] 1.3 Expose `pub(crate) fn measure_text_box(text: &str, style: TextStyle, max_width: Option<f32>) -> (f32, f32)` in `crates/mbv-gui/src/window/truncate.rs` and create `crates/mbv-gui/src/window/tooltip/place.rs` implementing `place_tooltip(anchor, text, viewport)` (preferred below, auto-flip above near bottom edge, horizontal viewport clamping, narrow `<= 80px` rail wrapping); add unit tests verifying each placement contract. Verify with `make test PKG=mbv-gui`.
- [x] 1.4 Create `crates/mbv-gui/src/window/tooltip/layer.rs` implementing `TooltipLayer`, replace `[data-tip-host]` / `[data-tip]` with `[data-tooltip-bubble]` in `crates/mbv-gui/assets/app.css`, regenerate `assets/app.generated.css` with `make gui-css`, and add a headless painted-structure test verifying `TooltipLayer` paints nothing while `None` and paints `role="tooltip"` / `data-tooltip-bubble` with `pointer-events: none` coordinates when `Some`. Verify with `make test PKG=mbv-gui`.

## 2. Window Shell and Event Wiring

- [x] 2.1 Wire `TooltipStore` across `crates/mbv-gui/src/window/launch.rs`, `src/window/launch/shell_events.rs`, `src/window/app.rs`, and `src/window/app/drain.rs`: construct `TooltipStore` in `launch`, provide its signal and `Clock` in `App`, mount `TooltipLayer` as the last child of `main`, consume tooltip timer ids in `Drain::dispatch` before `FiredTimers`, call `apply_tooltip_hover` on non-dismissing window events, dismiss with `DismissKind::Interaction` on `MouseInput::Pressed`, `KeyboardInput::Pressed`, and `Focused(false)`, dismiss with `DismissKind::Clear` on `MouseWheel` and `CursorLeft`, and on `redock` call `doc.inner_mut().clear_hover()` alongside `DismissKind::Clear`. Verify with `make checks PKG=mbv-gui` and `make test PKG=mbv-gui`.

## 3. Control and Bar Primitives Migration

- [x] 3.1 Update `CONTROL BASE` (`control/icon_button.rs`, `control/hover_action.rs`, `control/tab.rs`, `control/text_button.rs`) and `BAR BASE` (`bar.rs`, `bar/paint.rs`, `bar/field.rs`) per design D1: replace `IconButtonProps::title` and `BarIcon::title` with required `tooltip: String`, move `onsecondary` onto `IconButton` and `BarIcon`, remove `BarTipped`, add required `tooltip: String` to `HoverActionProps` decoupled from `aria-label`, emit `data-tooltip` on icon-only `Tab`s, remove `TextButtonProps::title` and legacy `title` on `BarFilter`, and update `bar/tests.rs` for the new `data-tooltip` and `onsecondary` contracts. *(Call sites in section 4 are updated next before full build passes.)*

## 4. Apply Short Icon Tooltips and Remove Legacy Title Attributes

- [x] 4.1 Update top bar and search icon call sites (`library_top_bar.rs`, `library_search_control.rs`, `bar/tabs.rs`) with design D5 tooltips (`Home`, `Playlists`, `Previous tabs`, `Next tabs`, `Search`, `Snapcast` preserving `onsecondary`, `Settings`, `Pin` / `Unpin`, `Close`) and update their painted-structure tests to assert `data-tooltip` and absence of `[data-tip]` / `title`.
- [x] 4.2 Update Queue header, Speaker, and Playback target call sites (`queue_header.rs`, `speaker_control.rs`, `queue_target_control.rs`) with design D5 tooltips (`New queue`, `Close queue`, `Rename queue`, `Filter queue`, `Inline video`, `Audio output`), strip all legacy `title` attributes and keybind hints, and update `queue_header` and `speaker_control` tests to assert `data-tooltip` contracts.
- [x] 4.3 Update player transport, footers, folded queue, collapsed rail, and compact strip call sites (`queue_playback_panel/art_stage.rs`, `queue_footer.rs`, `folded_queue.rs`, `hero_footer.rs`, `panel/rail.rs`, `panel/strip.rs`) with design D5 tooltips (`Stop`, `Play` / `Pause`, `Previous`, `Next`, `Collapse panel`, `Expand queue`, `Collapse hero` / `Expand hero`, `Mute`, `Snapcast`, `Unpin`, `Close`, `Expand panel`), strip all legacy `title` attributes and `(z)` / `(q)` hints, and update affected tests.
- [x] 4.4 Update Library header, row hover actions, Hero heart and More actions button, text fields, Snapcast screen, and Settings cleanup (`list/library/header.rs`, `bar/field.rs`, `row_hover_actions.rs`, `hero/heart.rs`, `hero/actions.rs`, `field/clear.rs`, `field/reveal.rs`, `list/snapcast/paint.rs`, `settings_row/grid.rs`) with design D5 tooltips (`Refresh`, `Filter`, `Compact list`, `Large list`, `Thumbnails`, `Play`, `Enqueue`, `Shuffle`, `Expand`, `Collapse`, `Favourite` / `Unfavourite`, `More actions`, `Clear`, `Show` / `Hide`, Snapcast `Mute` / `Unmute` and `Play` / `Pause` / `Previous` / `Next`), remove all remaining dead `title` attributes, and update affected painted-structure tests. Verify `make checks PKG=mbv-gui` and `make test PKG=mbv-gui` pass.

## 5. Documentation and Final Verification

- [x] 5.1 Document the GUI tooltip framework (`data-tooltip`, `TooltipStore`, `TooltipMachine`, `TooltipLayer`, and the compile-time icon contract) in `docs/architecture/gui-client.md` and verify `make docs-links` passes.
- [x] 5.2 Run `make gui-css`, `make format`, `make checks PKG=mbv-gui`, `make test PKG=mbv-gui`, and `make check-code-file-lines`, and confirm with `rg` that no dead `title:` attributes on GUI controls or `[data-tip-host]` rules remain in `crates/mbv-gui`.

## Workflow follow-up

- Live-test the tooltips in the GUI window (`make run`) after implementation, including scrolling lists, footer flip, edge clamping, and the 72 px pinned collapsed rail.
- Archive the `gui-tooltips` change (`openspec archive`) once review and live testing are approved for merge.
