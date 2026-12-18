//! The Snapcast screen's non-Ready panels and its this-machine notice
//! (`add-snapcast-service` task 7.6): the screen's stand-ins for the rows while
//! the Service cannot show them, and the banner the screen paints while
//! play-here is on but this machine's Snapclient is not connected.
//!
//! Every panel reads the frame's own state and host. The Not-configured panel
//! offers the one action that opens the Settings screen at the Snapcast page;
//! the Connecting and Unavailable panel names the host the screen tries; the
//! Disabled panel names no host and offers no action, because a disabled
//! Service tries no connection to explain or retry (design D8).

use dioxus_native::prelude::*;

use mbv_core::service_runtime::ServiceState;

use crate::gui_core::GuiSnapcastCommand;
use crate::window::components::control::glyph::{ControlGlyph, GlyphPaint};
use crate::window::tokens::TypeRole;

/// The state panel's card: centred in the screen's body, as the mockup's state
/// sections read.
const PANEL: &str =
    "flex h-full min-h-0 flex-col items-center justify-center gap-3 px-8 text-center";

/// The state's kind, as the panel's own hook spells it.
fn state_marker(state: ServiceState) -> &'static str {
    match state {
        ServiceState::NotConfigured => "not-configured",
        ServiceState::Connecting => "connecting",
        ServiceState::Ready => "ready",
        ServiceState::NeedsAuthentication => "needs-authentication",
        ServiceState::Unavailable => "unavailable",
        // A disabled Service has no connection to explain, so it paints the
        // stand-in with a marker of its own (change
        // `per-source-settings-pages`).
        ServiceState::Disabled => "disabled",
    }
}

/// The screen's stand-in while the Service is not Ready: the state's word, the
/// state's own explanation, the host it tries, and, while Snapcast is Not
/// configured, the action that opens Settings at the Snapcast page. A disabled
/// Service paints its word and one plain statement: no host, no retry line, and
/// no action (design D8).
#[component]
pub(crate) fn SnapcastStatePanel(
    /// The Service state the panel names.
    state: ServiceState,
    /// The state's label, as the Settings screen paints it.
    label: &'static str,
    /// The Snapserver host the panel shows, `None` while Snapcast is Not
    /// configured.
    host: Option<String>,
    command: Callback<GuiSnapcastCommand>,
) -> Element {
    let marker = state_marker(state);
    let setup = state == ServiceState::NotConfigured;
    let (heading, explain) = match state {
        ServiceState::NotConfigured => (
            "SNAPCAST IS NOT SET UP",
            "Connect mbv to your Snapserver to manage speakers and streams.",
        ),
        ServiceState::Disabled => (
            "SNAPCAST IS DISABLED",
            "Turn Snapcast on from its Settings page to manage speakers and streams.",
        ),
        ServiceState::Connecting
        | ServiceState::NeedsAuthentication
        | ServiceState::Ready
        | ServiceState::Unavailable => (
            "CANNOT REACH THE SNAPSERVER",
            "mbv tries again on its own. While it connects, this shows Connecting with the same host.",
        ),
    };
    // A disabled Service reaches no host, so the panel names none.
    let host = (state != ServiceState::Disabled).then_some(host).flatten();
    // Each line paints a role of the scale (D1 of `gui-ui-refresh`): the
    // state's word is a label, its heading a heading, its explanation a
    // paragraph, and its action a strong body line. The host is a name, so it
    // leaves the mono face for the sans one, and the label takes the scale's
    // own caps and tracking.
    let label_role = TypeRole::Label.css();
    let heading_role = TypeRole::Heading.css();
    let host_role = TypeRole::Body.css();
    let explain_role = TypeRole::Paragraph.css();
    let action_role = TypeRole::BodyStrong.css();
    rsx! {
        div {
            class: "{PANEL}",
            style: "background: var(--canvas-library-column);",
            "data-snapcast-state": "{marker}",
            span {
                style: "{label_role} color: var(--canvas-muted);",
                "data-snapcast-state-label": "{label}",
                "{label}"
            }
            span {
                style: "{heading_role} color: var(--canvas-heading);",
                "{heading}"
            }
            if let Some(host) = host {
                span {
                    style: "{host_role} color: var(--canvas-source);",
                    "data-snapcast-host": "{host}",
                    "{host}"
                }
            }
            p {
                style: "max-width: 340px; margin: 0; {explain_role} color: var(--canvas-muted);",
                "{explain}"
            }
            if setup {
                button {
                    "type": "button",
                    style: "height: 40px; padding: 0 18px; border: 0; border-radius: 20px; background: var(--canvas-accent); color: var(--canvas-ink); {action_role} cursor: pointer;",
                    "data-snapcast-open-setup": "",
                    onclick: move |_| command.call(GuiSnapcastCommand::OpenSetup),
                    "Set up Snapcast"
                }
            }
        }
    }
}

/// The banner the screen paints while play-here is on and this machine's
/// Snapclient is not connected: the fact and the identity the server holds
/// mbv under.
#[component]
pub(crate) fn ThisMachineNotice(id: String) -> Element {
    // The notice is body prose and the identity beside it is a number, so each
    // paints a role of the scale (D1 of `gui-ui-refresh`): the identity keeps
    // the mono face at the scale's small-number size.
    let notice_role = TypeRole::Body.css();
    let id_role = TypeRole::SmallNumber.css();
    rsx! {
        div {
            role: "status",
            class: "flex flex-none items-center",
            style: "gap: 12px; margin: 8px; padding: 12px 14px; border-radius: 8px; background: var(--canvas-library-raise); border: 1px solid var(--canvas-library-control);",
            "data-snapcast-this-machine-not-connected": "",
            span {
                class: "flex-none",
                style: "color: var(--canvas-partial);",
                {ControlGlyph::Monitor.paint(GlyphPaint { size: 18, stroke: 2.0 }, "")}
            }
            span {
                class: "flex-1",
                style: "{notice_role} color: var(--canvas-text);",
                "This machine's speaker is not connected to the Snapserver."
            }
            span {
                style: "{id_role} color: var(--canvas-source);",
                "data-snapcast-this-machine-id": "{id}",
                "{id}"
            }
        }
    }
}
