//! The core thread's pointer routing (design D8): the component names the
//! semantic target it painted and the gesture that landed on it, so the core
//! resolves no point and keeps no hit map. The overlay's outside press runs
//! here too, on the target the act names.

use crate::bridge::intent::{GuiPointerAct, GuiPointerGesture};
use crate::bridge::layout::{ConfirmTargetId, DaemonLostTargetId, RegionTarget};
use crate::leaves::{PlaybackLeaf, QueueLeaf, TransportAvailability, status_bar_act};

use super::CoreThread;

impl CoreThread {
    /// Route one pointer act (design D8, row 10.4): the component named the
    /// semantic target it painted and the gesture that landed on it. The
    /// target's own surface leaf runs the per-target handling, and a confirm
    /// or daemon-lost button answers through its own execution. Any pointer
    /// act disarms prefix mode first, exactly as every pointer event does.
    /// Returns whether the Client's run should end, which only the daemon-lost
    /// dialog's quit choice asks for.
    pub(super) fn route_pointer_act(&mut self, act: GuiPointerAct) -> bool {
        self.core.app_mut().disarm_prefix_mode();
        // An open overlay owns the window's presses: a press or right press on
        // a target the overlay does not own dismisses it and does not reach
        // what is painted beneath. The overlay's own controls stop the press
        // before the window root sees it, so a press inside never arrives
        // here as an outside one.
        let pressing = matches!(
            act.gesture,
            GuiPointerGesture::Press | GuiPointerGesture::Context
        );
        if pressing && self.target_outside_open_overlay(act.target) {
            self.core.dismiss_open_gui_overlay();
            return false;
        }
        let target = act.target;
        match target {
            RegionTarget::Queue(_) => {
                let Self { core, queue, .. } = self;
                let mut leaf = QueueLeaf::new(queue);
                if let Some(msg) = leaf.act(target, act.gesture) {
                    core.handle_gui_surface_msg(msg);
                }
            }
            RegionTarget::QueuePlayback(_) => {
                // The projection's availability gates the transport: the
                // window paints an unavailable control dimmed and still
                // reports its target.
                let projection = self.core.app_mut().queue_playback_projection();
                let availability = projection.availability;
                let Self { core, painted, .. } = self;
                let mut leaf = PlaybackLeaf::new(
                    TransportAvailability {
                        stop: availability.stop,
                        previous: availability.previous,
                        next: availability.next,
                    },
                    painted,
                );
                if let Some(msg) = leaf.act(target, act.gesture) {
                    core.handle_gui_surface_msg(msg);
                }
            }
            RegionTarget::StatusBar(_) => {
                if let Some(msg) = status_bar_act(target, act.gesture) {
                    self.core.handle_gui_surface_msg(msg);
                }
            }
            // The overlay buttons are the core's own targets: a press answers
            // the modal through the same execution the button's key hint
            // applies.
            RegionTarget::Confirm(ConfirmTargetId::Button(index)) => {
                self.confirm_button_press(pressing, index);
            }
            RegionTarget::DaemonLost(DaemonLostTargetId::Button(index)) => {
                return self.daemon_lost_button_press(pressing, index);
            }
            // The pre-attach buttons belong to the attach campaign, which
            // resolves them itself (design D9); an attached slice answers
            // nothing for them.
            RegionTarget::Attach(_) => {}
        }
        false
    }
}
