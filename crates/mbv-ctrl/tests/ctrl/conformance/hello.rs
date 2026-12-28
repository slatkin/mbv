//! Handshake (`hello/`) corpus: one fixture per negotiated `CtrlHello`
//! shape — the Local control-credential hello, the credential-free packaged
//! daemon reply, service-setup administration, owner actions, and
//! the audio-only daemon (design D4).

use strum::IntoEnumIterator;

use super::builders::ACTIVATION_TOKEN;

use super::*;

/// Fixed identity literals for every fixture (design note N2): the corpus
/// pins wire shapes, not this binary's build identity, so the builders never
/// call `CtrlHello::current()`.
const APP_VERSION: &str = "1.2.3";
const BUILD_ID: &str = "4f2a1c9";
const WIRE_ID: &str = "5a3c9e1f0b7d2468";
const CONTROL_TOKEN: &str = "conformance-control-token";

/// One negotiated `CtrlHello` shape in the corpus. `EnumIter` makes the
/// coverage list compile-forced: a new shape fails this build until its
/// `name` arm, builder, fixture row, and fixture exist.
#[derive(Clone, Copy, Debug, PartialEq, Eq, strum::EnumIter)]
enum HelloShape {
    /// The minimal client hello: only the capabilities every peer must
    /// advertise.
    Base,
    /// A Local client hello carrying the mbv Control credential.
    ControlCredential,
    /// The packaged daemon's reply hello: no Control credential is
    /// configured, so `control-auth` is absent (issue #523's boundary).
    CredentialFreePackaged,
    /// A client hello restricted to Service-setup administration.
    ServiceSetupAdmin,
    /// A connection restricted to one Owner action.
    OwnerAction,
    /// A daemon reply hello for an Owner configured audio-only.
    AudioOnlyDaemon,
    /// A GUI Client hello: the single-window claim and the launch's
    /// activation token (design D16, D17).
    SingleGuiWindow,
    /// A playback follower hello: the queue-transport capabilities and the
    /// follower role, with no window claim (design D9).
    PlaybackFollower,
}

impl HelloShape {
    /// Exhaustive shape-name match: a new hello shape fails this build until
    /// its arm, builder, and fixture row exist.
    fn name(self) -> &'static str {
        match self {
            HelloShape::Base => "base",
            HelloShape::ControlCredential => "control-credential",
            HelloShape::CredentialFreePackaged => "credential-free-packaged",
            HelloShape::ServiceSetupAdmin => "service-setup-admin",
            HelloShape::OwnerAction => "owner-action",
            HelloShape::AudioOnlyDaemon => "audio-only-daemon",
            HelloShape::SingleGuiWindow => "single-gui-window",
            HelloShape::PlaybackFollower => "playback-follower",
        }
    }
}

fn hello(capabilities: Vec<String>) -> CtrlHello {
    CtrlHello {
        protocol_version: CTRL_PROTOCOL_VERSION,
        app_version: APP_VERSION.to_owned(),
        build_id: BUILD_ID.to_owned(),
        wire_id: WIRE_ID.to_owned(),
        capabilities,
        control_token: None,
        swap_token: None,
        activation_token: None,
    }
}

/// The three capabilities every peer must advertise.
fn required_capabilities() -> Vec<String> {
    vec![
        CTRL_CAP_QUEUE_STATE.to_owned(),
        CTRL_CAP_START_INDEX.to_owned(),
        CTRL_CAP_STATUS_ONLY.to_owned(),
    ]
}

/// The daemon reply hello: every capability `CtrlHello::current()` builds
/// for an owner plus `owner-action`, in the order the daemon assembles them.
/// `control_auth` decides whether `control-auth` stays in the list.
fn daemon_capabilities(control_auth: bool) -> Vec<String> {
    let mut capabilities = required_capabilities();
    capabilities.push(CTRL_CAP_LIFECYCLE_SHUTDOWN.to_owned());
    capabilities.push(CTRL_CAP_UNIFIED_QUEUE.to_owned());
    if control_auth {
        capabilities.push(CTRL_CAP_CONTROL_AUTH.to_owned());
    }
    capabilities.push(CTRL_CAP_ABS_QUEUE.to_owned());
    capabilities.push(CTRL_CAP_ABS_PROGRESS.to_owned());
    capabilities.push(CTRL_CAP_ABS_BOOK_QUEUE.to_owned());
    capabilities.push(CTRL_CAP_ABS_BOOK_PROGRESS.to_owned());
    capabilities.push(CTRL_CAP_OWNER_QUEUE_SOURCE_UPDATE.to_owned());
    capabilities.push(CTRL_CAP_ANSWERED_QUEUE_OPS.to_owned());
    capabilities.push(CTRL_CAP_QUEUE_SHUFFLE.to_owned());
    capabilities.push(CTRL_CAP_QUEUE_MOVE_SLOTS.to_owned());
    capabilities.push(CTRL_CAP_QUEUE_REPLACE_START_POSITION.to_owned());
    capabilities.push(CTRL_CAP_OWNER_ACTION.to_owned());
    capabilities
}

/// The canonical `CtrlHello` for one shape.
fn build(shape: HelloShape) -> CtrlHello {
    match shape {
        HelloShape::Base => hello(required_capabilities()),
        HelloShape::ControlCredential => {
            let mut value = hello(required_capabilities());
            value.capabilities.push(CTRL_CAP_CONTROL_AUTH.to_owned());
            value.control_token = Some(CONTROL_TOKEN.to_owned());
            value
        }
        HelloShape::CredentialFreePackaged => hello(daemon_capabilities(false)),
        HelloShape::ServiceSetupAdmin => {
            let mut value = hello(required_capabilities());
            value
                .capabilities
                .push(CTRL_CAP_SERVICE_SETUP_ADMIN.to_owned());
            value.control_token = Some(CONTROL_TOKEN.to_owned());
            value
        }
        HelloShape::OwnerAction => {
            let mut value = hello(required_capabilities());
            value.capabilities.push(CTRL_CAP_CONTROL_AUTH.to_owned());
            value.capabilities.push(CTRL_CAP_OWNER_ACTION.to_owned());
            value.control_token = Some(CONTROL_TOKEN.to_owned());
            value
        }
        HelloShape::AudioOnlyDaemon => {
            let mut value = hello(daemon_capabilities(false));
            value.capabilities.push(CTRL_CAP_AUDIO_ONLY.to_owned());
            value
        }
        HelloShape::SingleGuiWindow => {
            let mut value = hello(required_capabilities());
            value.capabilities.push(CTRL_CAP_CONTROL_AUTH.to_owned());
            value
                .capabilities
                .push(CTRL_CAP_SINGLE_GUI_WINDOW.to_owned());
            value.control_token = Some(CONTROL_TOKEN.to_owned());
            value.activation_token = Some(ACTIVATION_TOKEN.to_owned());
            value
        }
        HelloShape::PlaybackFollower => {
            let mut value = hello(required_capabilities());
            value
                .capabilities
                .push(CTRL_CAP_PLAYBACK_FOLLOWER.to_owned());
            value
        }
    }
}

/// The base negotiated hello, for corpora whose command wraps a `CtrlHello`
/// payload (`CtrlCmd::Hello`).
pub(crate) fn base() -> CtrlHello {
    build(HelloShape::Base)
}

/// The `hello/` rows of the fixture table.
pub(crate) fn rows(rows: &mut Vec<FixtureRow>) {
    for shape in HelloShape::iter() {
        let value = build(shape);
        let name = shape.name();
        rows.push(FixtureRow {
            path: format!("hello/{name}.json"),
            direction: Direction::RoundTrip,
            schema: Some(SchemaAnchor::Root(schema::Root::Hello)),
            value: fixture_value(value),
        });
    }
}
