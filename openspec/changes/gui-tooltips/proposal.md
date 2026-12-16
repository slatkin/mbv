# Proposal

## Why

The GUI Client renders over Blitz, which does not paint HTML `title` tooltips, leaving almost every icon-only button in the window without any on-hover explanation. The one tooltip that does render — a bespoke CSS rule on the top bar's Snapcast icon — uses a verbose sentence, clips inside overflow containers and at window edges, and does not generalize to the rest of the app. We need one app-wide, OS-style tooltip framework that any element can opt into with a single attribute, and concise one-to-two-word tooltips on every clickable icon without keybind hints.

## What Changes

- Introduce an app-wide hover tooltip framework in `crates/mbv-gui` that any DOM element can attach to through a single data attribute, backed by Blitz's live hover resolution, the window `Clock`, and one root-level floating layer above all panels, scroll containers, popups, and toasts.
- Implement OS-style tooltip timing and lifecycle: a 500 ms hover delay before showing, immediate sibling switching while warm (within a 300 ms grace window after leaving a visible tooltip), automatic viewport clamping and above/below flipping (including inside the 72 px pinned collapsed rail), and the dismissal rule the live window asked for — a visible tooltip stays while the pointer rests on its item, through a click, a key press, a wheel scroll, and a focus loss, updating its words in place when a press changes the label, and hides only when the pointer moves off the item, leaves the window, or the item scrolls away or unmounts (with a button held included). A tooltip that has not appeared yet is still cancelled by those events, and a held button arms nothing.
- Apply short one-to-two-word action tooltips (with no keybind hints) to every clickable icon in the GUI Client — across the top bar, Queue header, player transport, Queue and Hero footers, folded queue strip, collapsed rail, Library list header (including the layout switcher icons), row hover actions, Hero favourite heart and More actions button, text field clear/reveal buttons, and Snapcast controls.
- Remove the legacy dead HTML `title` attributes (including stale keybind hints) from GUI controls and retire the bespoke `[data-tip-host]` / `[data-tip]` CSS tooltip on the Snapcast top-bar icon (while preserving its right-click action).
- Reconcile existing spec requirements that specified verbose or unrendered tooltips (`local-audio-output` Speaker tooltip and `gui-settings-screen` Snapcast icon tooltip) with the unified short-tooltip contract.

## Capabilities

### New Capabilities

- `gui-tooltips`: App-wide OS-style hover tooltip framework in the GUI Client and the short one-to-two-word tooltip coverage across every clickable icon.

### Modified Capabilities

- `local-audio-output`: Replace the unrendered device-name tooltip requirement on the Speaker control with the shared short icon tooltip (`gui-tooltips`).
- `gui-settings-screen`: Remove the bespoke 300 ms two-function tooltip requirement on the Snapcast top-bar icon, superseded by `gui-tooltips`.

## Impact

- **Crate:** `crates/mbv-gui` only (no changes to `mbv-client-core`, `mbv-owner`, `mbvd`, `mbv-ctrl`, or dependencies).
- **Window shell & root:** `src/window/launch.rs`, `src/window/launch/shell_events.rs`, `src/window/app.rs`, `src/window/app/drain.rs`, `src/window/app/pointer.rs`, and a new `src/window/tooltip/` module + root `TooltipLayer` component.
- **Controls & icons:** `CONTROL BASE` (`IconButton`, `HoverAction`, `Tab`, `TextButton`), `BAR BASE` (`BarIcon`, `BarField`, retiring `BarTipped`'s tooltip bubble), `FIELD BASE` (`clear`, `reveal`), `HeroHeart`, Hero `more_actions`, `RowHoverActions`, `QueueHeader`, `QueueFooter`, `FoldedQueue`, `HeroFooter`, `LibraryTopBar`, `LibrarySearchControl`, `SpeakerControl`, `PanelRail`, `PanelStrip`, `ArtStage` transport row, `LibraryHeader`, and `Snapcast` list controls.
- **Stylesheet:** `crates/mbv-gui/assets/app.css` and regenerated `assets/app.generated.css` (`make gui-css`).
- **Tests:** Hermetic unit tests for the tooltip state machine (with `RecordingClock`), placement/clamping geometry, Blitz hover-chain extraction, and painted-structure tests verifying icon tooltip attributes and removal of legacy `title` / keybind hints.
