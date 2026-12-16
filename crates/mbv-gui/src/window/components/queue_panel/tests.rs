//! Headless tests of the Queue panel (D16): the contracts of
//! `QueuePanel.test.ts` the window's port keeps — the open row menu's chrome
//! and hints, the drag's ghost and insertion line, and the expanded artboard's
//! stage attributes. The header's own contracts (the header tests of
//! `QueuePanel.test.ts`) arrived with the header's port (task 5.6); the header's
//! painter is BAR BASE's now (`gui-component-architecture` task 4.12), so its
//! slot-data contract is section 13's row 13.22 and the painted-shape file is
//! gone. The presses are not ported: they are the root input layer's contract
//! (`window/input.rs`), which the panel forwards to untouched. The core
//! channel is a mock pair; the clocks are the injected recorders (D10); no
//! test opens a window, sleeps, or reaches the core.

mod chooser;
mod cross_panel;
mod harness;
mod menu_drag;
mod video_toggle;
