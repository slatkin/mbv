//! The window's chrome rows: the fixed heights a bar and the row beside it
//! share, and the `:root` rule that writes them for the stylesheet.
//!
//! A bar's height is a stylesheet token (`--bar-height`), and a row that sits
//! beside a bar takes its height from the same row. One value decides both only
//! while it is written once: each height lives here, [`chrome_rule`] writes it
//! as a custom property, and `assets/app.css` reads that property instead of
//! naming a pixel value. A second copy in the stylesheet could drift from the
//! arithmetic Rust counts with, and the drift would show as a row that no
//! longer lines up with its neighbour.

/// The Queue header bar's height, in CSS pixels (`gui-queue-panel-redesign`
/// design D7): 44 px, the Library top bar's height, so the two bars line up
/// side by side while no player panel shows above the Queue. The navigation rail's
/// slot takes this height too, so a rail button and the bar it leads share one
/// size (`gui-navigation-rail`, *Overflow stays inside the rail*).
pub const QUEUE_HEADER_HEIGHT_PX: f32 = 44.0;

/// The CSS custom property the Queue header bar's height writes to: the bar's
/// `--bar-height` and the rail's slot both read it, and `queue_panel.rs`'s
/// chooser offset does too.
pub const QUEUE_HEADER_HEIGHT_PROPERTY: &str = "--canvas-queue-header-height";

/// The `:root` rule that writes the chrome heights. The root renders it in the
/// same `style` element as the cell-unit rule, before the stylesheet, so the
/// first paint resolves every bar and row that reads one.
#[must_use]
pub fn chrome_rule() -> String {
    format!(":root {{ {QUEUE_HEADER_HEIGHT_PROPERTY}: {QUEUE_HEADER_HEIGHT_PX}px; }}")
}
