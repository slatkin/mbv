//! The startup pin facts and decisions (`gui-pin-window` design D10). A pinned
//! start opens the panel in `can_create_surfaces`, before `View::init`. The
//! root's first build runs after that decision, so the root reads the accepted
//! flag directly, with no reactive event. The helpers here are pure except for
//! the one `open_panel` call a requested start makes.

use std::cell::Cell;
use std::rc::Rc;

use mbv_config::{GuiPanelWidths, PanelConfig};

use super::host::{PanelHost, PanelOptions};
use super::request::redock_options;
use super::state::{PinState, PinnedView};
use crate::bridge::frame::GuiPanelToggles;
use crate::window::app::views::MiniView;
use crate::window::resize::{DraggedWidths, saved_width_px};

/// The startup pin context. It is cloneable so the launch and the root can hold
/// it. The accepted flag is shared between clones: `Rc<Cell<bool>>` is enough
/// because the window and its root run on one thread.
#[derive(Debug, Clone)]
pub struct PinStart {
    panel: PanelConfig,
    widths: GuiPanelWidths,
    saved_pinned: bool,
    /// Set when the startup panel host accepts the pin. Shared so the root reads
    /// it on its first build, after `can_create_surfaces` has decided.
    accepted: Rc<Cell<bool>>,
}

impl PinStart {
    /// The startup context from the loaded `[panel]` section, the saved widths,
    /// and the saved launch state's pinned bit. The accepted flag starts false.
    #[must_use]
    pub fn new(panel: PanelConfig, widths: GuiPanelWidths, saved_pinned: bool) -> Self {
        Self {
            panel,
            widths,
            saved_pinned,
            accepted: Rc::new(Cell::new(false)),
        }
    }

    /// The startup `[panel]` configuration.
    #[must_use]
    pub fn panel(&self) -> &PanelConfig {
        &self.panel
    }

    /// The saved widths the launch loaded.
    #[must_use]
    pub fn widths(&self) -> GuiPanelWidths {
        self.widths
    }

    /// Whether the saved launch state asked for a pinned start.
    #[must_use]
    pub fn saved_pinned(&self) -> bool {
        self.saved_pinned
    }

    /// Whether the startup panel host accepted the pin.
    #[must_use]
    pub fn accepted(&self) -> bool {
        self.accepted.get()
    }

    /// Records that the startup panel host accepted the pin.
    pub(crate) fn mark_accepted(&self) {
        self.accepted.set(true);
    }
}

/// The stored widths as the dragged widths a startup width computation reads.
/// They widen through `saved_width_px`, as `PanelWidthsStore::new` does, so a
/// startup width and a live width agree.
#[must_use]
pub fn dragged_from_widths(widths: GuiPanelWidths) -> DraggedWidths {
    DraggedWidths {
        queue: widths.queue.map(saved_width_px),
        hero: widths.hero.map(saved_width_px),
    }
}

/// The options a pinned start opens the panel with, or `None` when the saved
/// launch state is not pinned. The toggles are the defaults at launch: expanded,
/// queue unfolded, epochs zero. The start always takes the Queue view (D10).
#[must_use]
pub fn startup_options(start: &PinStart) -> Option<PanelOptions> {
    let toggles = GuiPanelToggles {
        collapsed: false,
        queue_folded: false,
        ui_reset_epoch: 0,
        user_play_epoch: 0,
        config: start.panel().clone(),
    };
    redock_options(
        start.saved_pinned(),
        &toggles,
        &dragged_from_widths(start.widths()),
        start.panel(),
    )
}

/// Opens the panel for a requested startup pin. An accepted call marks `start`
/// accepted and returns true. A refusal logs a warning and returns false, and
/// the window opens unpinned. A start that is not pinned makes no host call and
/// returns false. The helper sends no core command and does not retry.
pub fn open_startup_pin(start: &PinStart, host: &dyn PanelHost) -> bool {
    let Some(options) = startup_options(start) else {
        return false;
    };
    match host.open_panel(&options) {
        Ok(()) => {
            start.mark_accepted();
            true
        }
        Err(error) => {
            tracing::warn!(
                target: "gui_pin",
                reason = error.reason(),
                "the panel host refused the startup pin; the window opens unpinned"
            );
            false
        }
    }
}

/// The root's initial pin state (D10): the Queue view with the Queue pick when
/// the startup pin was accepted, otherwise unpinned.
#[must_use]
pub fn initial_pin_state(start: &PinStart) -> PinState {
    if start.accepted() {
        PinState::Pinned {
            view: PinnedView::Queue,
            pick: MiniView::Queue,
        }
    } else {
        PinState::Unpinned
    }
}
