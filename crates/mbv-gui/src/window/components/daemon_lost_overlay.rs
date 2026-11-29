//! The daemon-lost recovery dialog the Client core raised
//! (`replace-tauri-with-blitz` task 4.2, the port of
//! `DaemonLostOverlay`; `App::raise_daemon_lost_modal`,
//! `daemon-disconnect-handling`): the diagnostics and the recovery choices
//! the frame's `daemonLost` overlay carries, painted window-modal over every
//! panel in DIALOG's daemon look.
//!
//! The dialog blocks every other input until one of its choices runs: the
//! core's overlay key rules bind its three chords (and nothing else, Esc
//! included), and a press on a button forwards as that button's pointer act —
//! the core answers with the choice the index names.
//!
//! The buttons report their `daemonLost` targets while the dialog paints, and
//! a press outside them reaches the window root as its outside press, which
//! the core does not answer with a dismissal: the recovery choice is the only
//! way out.

use dioxus_native::prelude::*;

use crate::bridge::frame::overlay::{GuiConfirmButton, GuiConfirmButtonTone};
use crate::bridge::layout::{DaemonLostTargetId, RegionTarget};
use crate::window::components::popup::dialog::body::{DialogBody, DialogLine, DialogLineTone};
use crate::window::components::popup::dialog::button::{DialogButton, DialogButtonTone};
use crate::window::components::popup::dialog::{Dialog, DialogLook};

/// The dialog's props: the diagnostics and the recovery choices the
/// `daemonLost` overlay carries.
#[derive(Props, Clone, PartialEq)]
pub struct DaemonLostOverlayProps {
    /// The title of whatever was playing right before the Owner vanished;
    /// `None` when nothing was.
    #[props(default)]
    pub last_playing_title: Option<String>,
    /// The local daemon's log path, painted as the dialog's log line.
    pub daemon_log_path: String,
    /// The last restart attempt's failure, painted as the dialog's
    /// `Restart failed:` line.
    #[props(default)]
    pub restart_error: Option<String>,
    /// The recovery choices, in the core's order.
    pub buttons: Vec<GuiConfirmButton>,
}

impl std::fmt::Debug for DaemonLostOverlayProps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DaemonLostOverlayProps")
            .field("last_playing_title", &self.last_playing_title)
            .field("daemon_log_path", &self.daemon_log_path)
            .field("restart_error", &self.restart_error)
            .field("buttons", &self.buttons)
            .finish()
    }
}

/// The dialog's body lines, in paint order: the heading, the was-playing line,
/// the log path, and the last failure.
fn lines(props: &DaemonLostOverlayProps) -> DialogBody {
    let mut lines = vec![DialogLine {
        text: "The local daemon connection was lost unexpectedly.".to_owned(),
        tone: DialogLineTone::Heading,
    }];
    if let Some(title) = props.last_playing_title.as_ref() {
        lines.push(DialogLine {
            text: format!("Was playing: {title}"),
            tone: DialogLineTone::Secondary,
        });
    }
    lines.push(DialogLine {
        text: format!("Daemon log: {}", props.daemon_log_path),
        tone: DialogLineTone::Secondary,
    });
    if let Some(error) = props.restart_error.as_ref() {
        lines.push(DialogLine {
            text: format!("Restart failed: {error}"),
            tone: DialogLineTone::Destructive,
        });
    }
    DialogBody::Lines(lines)
}

/// The choices the dialog paints: the core's label, key hint, and tone, with the
/// dialog's own button marker.
fn choices(buttons: &[GuiConfirmButton]) -> Vec<DialogButton> {
    buttons
        .iter()
        .enumerate()
        .map(|(index, button)| DialogButton {
            label: button.label.clone(),
            keys: Some(button.keys.clone()),
            tone: match button.tone {
                GuiConfirmButtonTone::Affirmative => DialogButtonTone::Affirmative,
                GuiConfirmButtonTone::Cancel => DialogButtonTone::Cancel,
            },
            icon: None,
            attrs: vec![Attribute::new(
                "data-daemon-lost-button",
                index.to_string(),
                None,
                false,
            )],
        })
        .collect()
}

/// The dialog (task 4.2): its diagnostics and its choices in DIALOG's daemon
/// look. The core raised it; the dialog paints and reports, and the core
/// resolves a press or chord.
#[component]
pub fn DaemonLostOverlay(props: DaemonLostOverlayProps) -> Element {
    let targets: Vec<RegionTarget> = (0..props.buttons.len())
        .map(|index| RegionTarget::DaemonLost(DaemonLostTargetId::Button(index)))
        .collect();

    rsx! {
        Dialog {
            look: DialogLook::Daemon,
            label: "The local daemon connection was lost",
            body: lines(&props),
            buttons: choices(&props.buttons),
            targets,
            attrs: vec![Attribute::new("data-daemon-lost-overlay", "true", None, false)],
        }
    }
}
