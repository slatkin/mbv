use super::{
    CTRL_CAP_ABS_BOOK_PROGRESS, CTRL_CAP_ABS_BOOK_QUEUE, CTRL_CAP_ABS_PROGRESS, CTRL_CAP_ABS_QUEUE,
    CTRL_CAP_ANSWERED_QUEUE_OPS, CTRL_CAP_CONTROL_AUTH, CTRL_CAP_EMBY_PERSON_IMAGES,
    CTRL_CAP_FILESYSTEM_QUEUE, CTRL_CAP_FILESYSTEM_SHARE, CTRL_CAP_LIFECYCLE_SHUTDOWN,
    CTRL_CAP_OUTPUT_DEVICES, CTRL_CAP_OWNER_ACTION, CTRL_CAP_OWNER_QUEUE_SOURCE_UPDATE,
    CTRL_CAP_PINNED_WINDOW, CTRL_CAP_PLAYBACK_FOLLOWER, CTRL_CAP_QUEUE_MOVE_SLOTS,
    CTRL_CAP_QUEUE_REPLACE_START_POSITION, CTRL_CAP_QUEUE_SHUFFLE, CTRL_CAP_QUEUE_STATE,
    CTRL_CAP_REMOTE_FOLLOW, CTRL_CAP_SERVICE_SETUP_ADMIN, CTRL_CAP_SINGLE_GUI_WINDOW,
    CTRL_CAP_SNAPCLIENT_HOST, CTRL_CAP_START_INDEX, CTRL_CAP_STATUS_ONLY, CTRL_CAP_SUBSONIC_QUEUE,
    CTRL_CAP_TWITCH_QUEUE, CTRL_CAP_WINDOW_VIDEO_ROUTE, CTRL_PROTOCOL_VERSION,
};
use serde::{Deserialize, Serialize};

use crate::{BUILD_ID, BuildInfo, wire_id};

use super::CtrlError;

/// The ctrl capabilities a Service kind's queue items require before a peer may
/// receive one. Emby items need none: every protocol version a peer can
/// negotiate decodes them. Audiobookshelf needs both of its transport
/// capabilities — episodes and books are separate capabilities, and a peer
/// holding one and not the other cannot carry a whole Audiobookshelf queue.
/// Subsonic and Filesystem items need their one additive transport capability
/// each (add-subsonic-service design D10, add-filesystem-service design D8).
///
/// The match is exhaustive over `ServiceKind`, so a new kind fails to compile
/// until it names its capabilities.
#[must_use]
pub fn service_queue_capabilities(kind: mbv_queue::ServiceKind) -> &'static [&'static str] {
    match kind {
        mbv_queue::ServiceKind::Emby => &[],
        mbv_queue::ServiceKind::Audiobookshelf => &[CTRL_CAP_ABS_QUEUE, CTRL_CAP_ABS_BOOK_QUEUE],
        mbv_queue::ServiceKind::Subsonic => &[CTRL_CAP_SUBSONIC_QUEUE],
        mbv_queue::ServiceKind::Filesystem => &[CTRL_CAP_FILESYSTEM_QUEUE],
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct CtrlHello {
    pub protocol_version: u32,
    pub app_version: String,
    /// Build identity of the sending binary (design D3): the git short SHA
    /// plus `-dirty` when the tree was dirty at build time. `#[serde(default)]`
    /// keeps the field additive: a peer that predates it decodes an empty
    /// value, which no handshake refuses.
    #[serde(default)]
    pub build_id: String,
    /// Wire identity of the sending binary (`ctrl-protocol` delta, design D1):
    /// a digest of the command, event, and hello wire shapes. `#[serde(default)]`
    /// keeps the field additive: a peer that predates it decodes an empty value.
    #[serde(default)]
    pub wire_id: String,
    pub capabilities: Vec<String>,
    /// Control credential used only when the peer advertises `control-auth`.
    #[serde(default)]
    pub control_token: Option<String>,
    /// One-shot swap token that admits a Client the Owner itself started for a
    /// window launch (Open, or the Tray's Pin with no GUI window) as an
    /// Open-launched Client. `None` for every Client the user started.
    #[serde(default)]
    pub swap_token: Option<String>,
    /// The launch's `XDG_ACTIVATION_TOKEN`, so the Owner can bring the window
    /// this Client greets with forward as the launch asked (design D19). Only
    /// a GUI Client sends it, and `None` is any launch with no token.
    /// `#[serde(default)]` keeps the field additive: a peer that predates it
    /// decodes `None`, which no handshake refuses.
    #[serde(default)]
    pub activation_token: Option<String>,
}

impl CtrlHello {
    #[must_use]
    pub fn current() -> Self {
        Self {
            protocol_version: CTRL_PROTOCOL_VERSION,
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            build_id: BUILD_ID.to_string(),
            wire_id: wire_id().to_string(),
            capabilities: vec![
                CTRL_CAP_QUEUE_STATE.to_string(),
                CTRL_CAP_START_INDEX.to_string(),
                CTRL_CAP_STATUS_ONLY.to_string(),
                CTRL_CAP_LIFECYCLE_SHUTDOWN.to_string(),
                super::CTRL_CAP_UNIFIED_QUEUE.to_string(),
                CTRL_CAP_CONTROL_AUTH.to_string(),
                CTRL_CAP_ABS_QUEUE.to_string(),
                CTRL_CAP_ABS_PROGRESS.to_string(),
                CTRL_CAP_ABS_BOOK_QUEUE.to_string(),
                CTRL_CAP_ABS_BOOK_PROGRESS.to_string(),
                CTRL_CAP_OWNER_QUEUE_SOURCE_UPDATE.to_string(),
                CTRL_CAP_ANSWERED_QUEUE_OPS.to_string(),
                CTRL_CAP_QUEUE_SHUFFLE.to_string(),
                CTRL_CAP_QUEUE_MOVE_SLOTS.to_string(),
                CTRL_CAP_QUEUE_REPLACE_START_POSITION.to_string(),
                CTRL_CAP_TWITCH_QUEUE.to_string(),
                CTRL_CAP_SUBSONIC_QUEUE.to_string(),
                CTRL_CAP_FILESYSTEM_QUEUE.to_string(),
                CTRL_CAP_EMBY_PERSON_IMAGES.to_string(),
            ],
            control_token: None,
            swap_token: None,
            activation_token: None,
        }
    }

    /// The application version, build identity, and wire identity this hello reports.
    #[must_use]
    pub fn build_info(&self) -> BuildInfo {
        BuildInfo {
            app_version: self.app_version.clone(),
            build_id: self.build_id.clone(),
            wire_id: self.wire_id.clone(),
        }
    }

    #[must_use]
    pub fn current_control_client(control_token: String) -> Self {
        let mut hello = Self::current();
        hello.control_token = Some(control_token);
        hello
    }

    #[must_use]
    pub fn current_service_setup_admin(control_token: Option<String>) -> Self {
        let mut hello = Self::current();
        hello.control_token = control_token;
        hello
            .capabilities
            .push(CTRL_CAP_SERVICE_SETUP_ADMIN.to_string());
        hello
    }

    /// Add the one-shot swap token to a control Client Hello: it marks the
    /// Hello as one of a Client the Owner itself started (an Open or Pin window
    /// launch) and admits it as an Open-launched Client.
    #[must_use]
    pub fn with_swap_token(mut self, swap_token: Option<String>) -> Self {
        self.swap_token = swap_token;
        self
    }

    /// Add the `pinned-window` capability to a GUI Client Hello. The TUI never
    /// calls this, so `current()` does not advertise it.
    #[must_use]
    pub fn with_pinned_window(mut self) -> Self {
        self.capabilities.push(CTRL_CAP_PINNED_WINDOW.to_string());
        self
    }

    /// Add the `window-video-route` capability to the Hello of a Client whose
    /// window can host the mpv core of a video run.
    #[must_use]
    pub fn with_window_video_route(mut self) -> Self {
        self.capabilities
            .push(CTRL_CAP_WINDOW_VIDEO_ROUTE.to_string());
        self
    }

    /// Add the `single-gui-window` capability to the Hello of the one GUI window
    /// the Owner keeps.
    #[must_use]
    pub fn with_single_gui_window(mut self) -> Self {
        self.capabilities
            .push(CTRL_CAP_SINGLE_GUI_WINDOW.to_string());
        self
    }

    /// Add the `output-devices` capability to the Hello of the local Owner and
    /// of the GUI Client on its link to that Owner. Every other Hello omits it,
    /// so no Client shows another machine's sinks as this machine's.
    #[must_use]
    pub fn with_output_devices(mut self) -> Self {
        self.capabilities.push(CTRL_CAP_OUTPUT_DEVICES.to_string());
        self
    }

    /// Add the `remote-follow` capability to the Hello of an Owner that follows
    /// the Player owner a Client reports to it (design D5).
    #[must_use]
    pub fn with_remote_follow(mut self) -> Self {
        self.capabilities.push(CTRL_CAP_REMOTE_FOLLOW.to_string());
        self
    }

    /// Add the `playback-follower` capability to the Hello of a connection that
    /// follows this Owner's playback: it receives status and sends transport
    /// commands, and holds no Client place (design D9).
    #[must_use]
    pub fn with_playback_follower(mut self) -> Self {
        self.capabilities
            .push(CTRL_CAP_PLAYBACK_FOLLOWER.to_string());
        self
    }

    /// Hello for an Owner-action connection: never a Client, restricted to
    /// `CtrlCmd::RunOwnerAction`.
    #[must_use]
    pub fn current_owner_action(control_token: String) -> Self {
        let mut hello = Self::current_control_client(control_token);
        hello.capabilities.push(CTRL_CAP_OWNER_ACTION.to_string());
        hello
    }

    /// Whether this Hello advertises `capability`. A Hello carries the
    /// capabilities the sending binary decodes (spec `ctrl-protocol`
    /// *Capability is the primary routing signal, rejection the backstop*), so
    /// an absent name means the peer does not know it.
    #[must_use]
    pub fn supports(&self, capability: &str) -> bool {
        self.capabilities.iter().any(|held| held == capability)
    }

    pub fn validate_peer(&self) -> Result<(), CtrlError> {
        self.compatibility()?;
        self.validate_required_capabilities()
    }

    /// What this Hello negotiates: the protocol version both sides speak and
    /// the capabilities the peer advertised.
    pub fn compatibility(&self) -> Result<CtrlCompatibility, CtrlError> {
        CtrlCompatibility::negotiated(self)
    }

    fn validate_required_capabilities(&self) -> Result<(), CtrlError> {
        for required in [
            CTRL_CAP_QUEUE_STATE,
            CTRL_CAP_START_INDEX,
            CTRL_CAP_STATUS_ONLY,
        ] {
            if !self.supports(required) {
                return Err(CtrlError::missing_capability(required));
            }
        }
        Ok(())
    }

    /// Add the `snapclient-host` capability to the Hello of a peer that hosts
    /// a Snapclient output. `current()` never advertises it; the Stay-alive
    /// owner adds it when it can host one.
    #[must_use]
    pub fn with_snapclient_host(mut self) -> Self {
        self.capabilities.push(CTRL_CAP_SNAPCLIENT_HOST.to_string());
        self
    }

    /// Add the `filesystem-share` capability to the Hello of the one Owner that
    /// can serve a Filesystem track of this machine: the per-user Owner, on its
    /// Unix socket (design D8 of `add-filesystem-service`). `current()` never
    /// advertises it, so a Client never asks a packaged `mbvd` or another
    /// machine's Owner to share a file it does not hold.
    #[must_use]
    pub fn with_filesystem_share(mut self) -> Self {
        self.capabilities
            .push(CTRL_CAP_FILESYSTEM_SHARE.to_string());
        self
    }

    pub fn validate_control_credential(&self, expected: &str) -> Result<(), CtrlError> {
        let Some(presented) = self.control_token.as_deref() else {
            return Err(CtrlError::invalid_credential());
        };
        if presented.len() == expected.len()
            && presented
                .as_bytes()
                .iter()
                .zip(expected.as_bytes())
                .fold(0u8, |difference, (&presented, &expected)| {
                    difference | (presented ^ expected)
                })
                == 0
        {
            Ok(())
        } else {
            Err(CtrlError::invalid_credential())
        }
    }
}

/// What one ctrl peer negotiated at Hello: the protocol version both sides
/// speak, and the capabilities the peer advertised.
///
/// The advertised list is the whole answer. Every per-feature and per-Service
/// question is a lookup in it ([`Self::supports`], [`Self::admits_service`]), so
/// no capability is a field of its own and no per-Service shape can drift from
/// another (#1114).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CtrlCompatibility {
    pub peer_protocol_version: u32,
    pub client_protocol_version: u32,
    /// The capabilities the peer's Hello carried, verbatim. A capability this
    /// client does not know stays in the list and is simply never asked for.
    capabilities: Vec<String>,
}

impl CtrlCompatibility {
    /// The compatibility a peer of `peer_protocol_version` guarantees before it
    /// sends a Hello: the capabilities every binary of that version decodes.
    pub fn for_peer(peer_protocol_version: u32) -> Result<Self, CtrlError> {
        match peer_protocol_version {
            CTRL_PROTOCOL_VERSION => Ok(Self {
                peer_protocol_version,
                client_protocol_version: CTRL_PROTOCOL_VERSION,
                capabilities: [
                    CTRL_CAP_CONTROL_AUTH,
                    CTRL_CAP_ABS_QUEUE,
                    CTRL_CAP_ABS_PROGRESS,
                    CTRL_CAP_ABS_BOOK_QUEUE,
                    CTRL_CAP_ABS_BOOK_PROGRESS,
                ]
                .map(str::to_string)
                .to_vec(),
            }),
            _ => Err(CtrlError::incompatible_protocol(peer_protocol_version)),
        }
    }

    /// The negotiation a peer's Hello settles: its protocol version must be
    /// supported, and the capabilities it advertised become the whole answer.
    pub fn negotiated(hello: &CtrlHello) -> Result<Self, CtrlError> {
        Self::for_peer(hello.protocol_version).map(|mut compatibility| {
            compatibility.capabilities.clone_from(&hello.capabilities);
            compatibility
        })
    }

    /// # Panics
    ///
    /// Panics if `for_peer` rejects `CTRL_PROTOCOL_VERSION`, i.e. if the
    /// "local ctrl protocol version is compatible" invariant is violated.
    /// `for_peer` accepts exactly that version, so the compatible local
    /// protocol version always resolves.
    #[must_use]
    pub fn current() -> Self {
        Self::for_peer(CTRL_PROTOCOL_VERSION).expect("local ctrl protocol version is compatible")
    }

    /// Whether the peer advertised `capability`.
    #[must_use]
    pub fn supports(&self, capability: &str) -> bool {
        self.capabilities.iter().any(|held| held == capability)
    }

    /// Record whether the peer advertised `capability`. A test states the peer
    /// it needs through this, instead of assembling a struct field by field.
    pub fn set(&mut self, capability: &str, supported: bool) {
        self.capabilities.retain(|held| held != capability);
        if supported {
            self.capabilities.push(capability.to_string());
        }
    }

    /// Whether the peer accepts an item of `kind` into its queue. `CONTEXT.md`
    /// (*Owner admission / Service eligibility*) makes the negotiated transport
    /// for that item kind part of admission; the per-kind table is
    /// [`service_queue_capabilities`].
    #[must_use]
    pub fn admits_service(&self, kind: mbv_queue::ServiceKind) -> bool {
        service_queue_capabilities(kind)
            .iter()
            .all(|capability| self.supports(capability))
    }

    /// The peer appends to a whole queue. Appending arrived with the protocol
    /// version itself, so every version this crate negotiates has it and no
    /// capability names it.
    #[must_use]
    pub fn supports_queue_append(&self) -> bool {
        self.peer_protocol_version == CTRL_PROTOCOL_VERSION
    }
}
