# Proposal

## Why

The GUI Client shows all its screens in one window, as a single-page web app or a TUI does. The Settings screen replaces the panels of the main window. A desktop app shows Settings as a dialog in its own window. This change starts that move with the Settings screen. Other screens can follow in later changes.

## What Changes

- The Settings screen opens in its own top-level window. This is always the case: in a normal window and in a pinned window (the Queue view and the Full view).
- The Settings window is modal. While it is open, the main window takes no pointer or key input. A press on the main window brings the Settings window to the front. The main window looks the same as before. It does not dim, and its panels stay as they were.
- Input from outside the windows keeps working: MPRIS, the Tray menu, and the Owner. One exception: while Settings is open, `mbv --toggle` and a Tray left click change nothing. `--toggle` exits with status 0.
- The Settings window has a fixed size: 760 x 560 logical pixels, and the user cannot resize it. When the output is smaller, the window opens at a size that fits the output.
- The Settings window has its own Wayland app id, `io.github.slatkin.mbv-gui.settings`, and the title `mbv — Settings`. A compositor rule can match it alone.
- The compositor's close of the Settings window closes Settings, as Back does. When the main window closes, the Settings window closes with it.
- While Settings is open, toasts and confirm dialogs show only in the Settings window. The main window shows none until Settings closes.
- In the pinned Full view, the Settings window takes the keyboard focus. This is a normal focus loss, so the pinned window goes back to the Queue view.
- The Settings content does not change. It keeps its sections, its controls, its key paths, and its layout rules. The layout rules now measure the Settings window, not the main window. A redesign of the Settings layout is a separate, later change.
- **Accepted limit:** winit-wayland sends no `xdg_toplevel` parent. Thus mbv cannot tell the compositor that the window is a dialog. A tiling compositor can tile it. The fixed size and the separate app id give the compositor a way to float it, but mbv cannot make it float.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `gui-settings-screen`: the screen opens in its own modal window and does not replace the main window's panels. Pointer, key, Back, and close behaviour now apply to that window.
- `gui-toasts`: while the Settings window is open, toasts show only in it.
- `gui-pin-window`: `--toggle` and a Tray left click change nothing while Settings is open. When the Settings window opens, the Full view goes back to the Queue view.

## Impact

- `crates/mbv-gui`: the launch copy of the app handler (`window/launch.rs`) opens and closes a second `View` with its own Dioxus document. The window channel and its drain forward the Settings section, the toasts, and the theme to that document. The main window's event path drops pointer and key input while Settings is open. The Settings root component, the window attributes, and the close path change. The Settings content components move under a new root, but their code does not change.
- `mbv-client-core`: no change. The Settings open state, sections, and commands stay as they are. All keys go to the one Keyboard Router.
- No new dependency.
- Docs: a new ADR for GUI screens in their own windows. The CONTEXT.md *Settings screen* term gets a new definition.
