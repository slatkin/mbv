# Tasks

Paths are under `crates/mbv-gui/src/` unless they start with `crates/`. Run `make format` for each Rust change. A new class needs `make gui-css`. Each new test names the contract it owns; no test asserts a colour, a size, or a font.

## 1. Icons

- [x] 1.1 Add the Lucide 1.70.0 icons of design D1 that the app lacks, and their `Debug` props through `lucide_icons!`, in a new `window/icons/library.rs`. Update the count in the `window/icons.rs` header. Verify: `make checks PKG=mbv-gui`.
- [x] 1.2 Add the 24 new service-mark paths from Simple Icons 16.41.0 in a new `window/service_mark/library_marks.rs`, and share the 6 present paths from `window/service_mark.rs`. Verify: `make checks PKG=mbv-gui`.
- [x] 1.3 Add `GuiLibraryIcon` in `gui_core/gui_library/library_icon.rs`: the three groups, the collection-type map, the destination map, and the text keys (design D1). Tests: a `#[case]` table of each collection type, a missing one, and an unknown one; one test that every icon's key reads back to the same icon.
- [x] 1.4 Add `ControlGlyph::Library` in `window/components/control/glyph.rs`, and give the top bar's Playlists control the Playlists icon. Verify: a headless paint of each icon yields one `svg` with content.

## 2. Full tab bar

- [x] 2.1 Carry the icon on `GuiLibraryTab` and `GuiLibraryTabFrame` (`gui_core/gui_library/tabs.rs`, `bridge/frame/library.rs`). Test: Emby, Audiobookshelf book and podcast, Subsonic, Feeds, and an aggregate each give the expected icon.
- [x] 2.2 Add the lead glyph to `Tab` and `BarTab`, count it in `tab_width`, and set it in the top bar (`window/components/control/tab.rs`, `bar/tabs.rs`, `library_top_bar.rs`, `assets/app.css`). Tests: a painted tab holds an icon and its name; the tab window counts the icon's width.

## 3. Pins

- [x] 3.1 Add `rail_pins` to `GuiLaunchState` (`crates/mbv-config/src/gui_launch_state.rs`, `lib.rs`). Test in the crate's public-API tests: order survives a round trip, and a file without the field loads.
- [x] 3.2 Add the pin store and `GuiLibraryCommand::ToggleRailPin` (`gui_core/gui_client_state/rail_pins.rs`, `gui_core/gui_library/command.rs`, `dispatch.rs`, `bridge/library.rs`), and clear it in `gui_core/gui_settings/reset.rs`. Tests: pin appends and unpin removes; reset empties.
- [x] 3.3 Save and restore the pins in a new `gui_core/gui_library/launch/rail.rs`. Tests: a pin of an absent library stays saved and gives no frame entry; a second restore does not undo an unpin.
- [x] 3.4 Carry the resolved pins on `GuiLibrarySection` (`bridge/frame/library.rs`, `gui_core/gui_library/section.rs`). Test: the frame holds the pins in pin order.

## 4. The rail

- [x] 4.1 Add the two pure functions of design D4 in `window/components/navigation_rail/overflow.rs`. Tests: a `#[case]` table with the five rows of the source's table (T, N, K to pinned, per set, sets: 9,9,3 all; 9,7,3 to 3,3,2; 9,7,6 to 5,1,4; 9,5,3 to 3,1,6; 20,7,3 to 3,3,6), a two-slot case, and slot counts for a tall, a short, and a zero height.
- [x] 4.2 Add the function that orders the sections, picks the shown set, holds the index in range, and places the current mark, in the same module. Tests: pins that do not fit lead the rotating group; the mark moves to the overflow button; an index past the last set shows the last set.
- [x] 4.3 Add the `NavigationRail` component and its icon-button look (`window/components/navigation_rail.rs`, `control/icon_button.rs`, `assets/app.css`), with the set index in `LibraryUiState` (`window/library/state.rs`, `window/library/reset.rs`). Tests: a press sends the section's command, a right-click sends only the pin command, and each button carries the full name as `aria-label` and `data-tooltip`.
- [x] 4.4 Mount the rail in the three places of design D3 (`window/components/panel.rs`, `window/app/render.rs`, `window/app.rs`). Tests: the rail paints beside the queue box, the strip, and the Mini browse; none paints in the Full view, on Settings, or on the collapsed rail.
- [x] 4.5 Replace the dropdown with the title and delete its code (`library_top_bar.rs` and its tests, `BarMenuKind::Tabs` in `bar/popup.rs`, `window/library/state.rs`, `window/library/keys.rs`, `assets/app.css`). Move the title and "every section is listed" assertions of the dropdown tests to the title and the rail. Verify: `rg library-destinations crates` finds nothing outside generated CSS, then `make gui-css` clears that too.
- [x] 4.6 Update `CONTEXT.md` (new term *Navigation rail*; the *Mini browse* term names the rail) and `docs/architecture/gui-client.md` (the Mini header, the rail, the icon owner). Verify: `make docs-links`.

## 5. Icon override

- [x] 5.1 Add `[library_icons]` to `Config` (`crates/mbv-config/src/types_paths.rs`, `parse/library.rs`, a new `save/library_icons.rs`). Tests: a round trip, and an unknown icon key stays after a save.
- [x] 5.2 Add one intent method on `App` that sets or clears an override and saves it, beside `assign_library_route` in `crates/mbv-client-core/src/app/dispatch/`. Test: a clear removes the entry.
- [x] 5.3 Read the override in the tab projection (`gui_core/gui_library/library_icon.rs`, `tabs.rs`). Tests: an override wins; an unknown key gives the type's icon.
- [ ] 5.4 Add the libraries with their icons to the Library settings content, and a `SetLibraryIcon` command (`gui_core/gui_settings/command.rs`, a new `gui_core/gui_settings/library_icons.rs`, `bridge/settings.rs`, `bridge/frame/settings/library.rs`). Test: an aggregate is one entry, and Queue, Playlists, and Feeds are none.
- [ ] 5.5 Paint the card with a leading glyph per row, its choices in place, and its keyboard entries (`window/components/settings_library.rs`, `settings_row/entry.rs`, `window/settings/entries.rs`, `state.rs`, `state/ui.rs`). Tests: Enter on a library opens its choices; a choice sends its command; Automatic sends a clear.

## 6. Integration

- [ ] 6.1 Run `make checks`, `make test`, `make test PKG=mbv-gui`, `make docs-links`, and `make check-code-file-lines`, and fix each failure.
