use super::{
    CTRL_CAP_ABS_BOOK_PROGRESS, CTRL_CAP_ABS_BOOK_QUEUE, CTRL_CAP_ABS_PROGRESS, CTRL_CAP_ABS_QUEUE,
    CTRL_CAP_ANSWERED_QUEUE_OPS, CTRL_CAP_AUDIO_ONLY, CTRL_CAP_CONTROL_AUTH,
    CTRL_CAP_EMBY_PERSON_IMAGES, CTRL_CAP_EMBY_SESSION_OUTPUT, CTRL_CAP_LIFECYCLE_SHUTDOWN,
    CTRL_CAP_NAMED_QUEUES, CTRL_CAP_OUTPUT_SWITCH, CTRL_CAP_OWNER_ACTION,
    CTRL_CAP_OWNER_QUEUE_SOURCE_UPDATE, CTRL_CAP_PINNED_WINDOW, CTRL_CAP_PLAYBACK_OUTPUT,
    CTRL_CAP_QUEUE_CREDENTIALS, CTRL_CAP_QUEUE_MOVE_SLOTS, CTRL_CAP_QUEUE_REPLACE_START_POSITION,
    CTRL_CAP_QUEUE_SHUFFLE,
    CTRL_CAP_QUEUE_STATE, CTRL_CAP_SERVICE_SETUP_ADMIN, CTRL_CAP_SNAPCLIENT_HOST,
    CTRL_CAP_START_INDEX, CTRL_CAP_STATUS_ONLY, CTRL_CAP_SUBSONIC_QUEUE, CTRL_CAP_TWITCH_QUEUE,
    CTRL_PROTOCOL_VERSION,
};
use serde::{Deserialize, Serialize};

use crate::{BUILD_ID, BuildInfo, wire_id};

use super::CtrlError;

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
                CTRL_CAP_EMBY_PERSON_IMAGES.to_string(),
            ],
            control_token: None,
            swap_token: None,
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

    /// Hello for an Owner-action connection: never a Client, restricted to
    /// `CtrlCmd::RunOwnerAction`.
    #[must_use]
    pub fn current_owner_action(control_token: String) -> Self {
        let mut hello = Self::current_control_client(control_token);
        hello.capabilities.push(CTRL_CAP_OWNER_ACTION.to_string());
        hello
    }

    pub fn validate_peer(&self) -> Result<(), CtrlError> {
        self.compatibility()?;
        self.validate_required_capabilities()
    }

    pub fn compatibility(&self) -> Result<CtrlCompatibility, CtrlError> {
        CtrlCompatibility::for_peer(self.protocol_version)
    }

    fn validate_required_capabilities(&self) -> Result<(), CtrlError> {
        for required in [
            CTRL_CAP_QUEUE_STATE,
            CTRL_CAP_START_INDEX,
            CTRL_CAP_STATUS_ONLY,
        ] {
            if !self.capabilities.iter().any(|cap| cap == required) {
                return Err(CtrlError::missing_capability(required));
            }
        }
        Ok(())
    }

    #[must_use]
    pub fn supports_lifecycle_shutdown(&self) -> bool {
        self.capabilities
            .iter()
            .any(|cap| cap == CTRL_CAP_LIFECYCLE_SHUTDOWN)
    }

    #[must_use]
    pub fn supports_audio_only(&self) -> bool {
        self.capabilities
            .iter()
            .any(|cap| cap == CTRL_CAP_AUDIO_ONLY)
    }

    #[must_use]
    pub fn supports_control_auth(&self) -> bool {
        self.capabilities
            .iter()
            .any(|cap| cap == CTRL_CAP_CONTROL_AUTH)
    }

    #[must_use]
    pub fn supports_abs_queue(&self) -> bool {
        self.capabilities
            .iter()
            .any(|cap| cap == CTRL_CAP_ABS_QUEUE)
    }

    #[must_use]
    pub fn supports_abs_progress(&self) -> bool {
        self.capabilities
            .iter()
            .any(|cap| cap == CTRL_CAP_ABS_PROGRESS)
    }

    #[must_use]
    pub fn supports_abs_book_queue(&self) -> bool {
        self.capabilities
            .iter()
            .any(|cap| cap == CTRL_CAP_ABS_BOOK_QUEUE)
    }

    #[must_use]
    pub fn supports_abs_book_progress(&self) -> bool {
        self.capabilities
            .iter()
            .any(|cap| cap == CTRL_CAP_ABS_BOOK_PROGRESS)
    }

    #[must_use]
    pub fn supports_owner_queue_source_update(&self) -> bool {
        self.capabilities
            .iter()
            .any(|cap| cap == CTRL_CAP_OWNER_QUEUE_SOURCE_UPDATE)
    }

    #[must_use]
    pub fn supports_answered_queue_ops(&self) -> bool {
        self.capabilities
            .iter()
            .any(|cap| cap == CTRL_CAP_ANSWERED_QUEUE_OPS)
    }

    /// The peer can decode `QueueItem::Twitch` in unified queue commands,
    /// snapshots, and broadcasts (twitch-url-playback design D6).
    #[must_use]
    pub fn supports_twitch_queue(&self) -> bool {
        self.capabilities
            .iter()
            .any(|cap| cap == CTRL_CAP_TWITCH_QUEUE)
    }

    /// The peer can decode `QueueItem::Subsonic` in unified queue commands,
    /// snapshots, and broadcasts. A static transport capability: it says the
    /// peer decodes the wire shape, never that a Subsonic setup is stored
    /// (add-subsonic-service design D10).
    #[must_use]
    pub fn supports_subsonic_queue(&self) -> bool {
        self.capabilities
            .iter()
            .any(|cap| cap == CTRL_CAP_SUBSONIC_QUEUE)
    }

    /// The peer holds several Named queues and serves the `NamedQueue*`
    /// commands and events (gui-named-queues design D3).
    #[must_use]
    pub fn supports_named_queues(&self) -> bool {
        self.capabilities
            .iter()
            .any(|cap| cap == CTRL_CAP_NAMED_QUEUES)
    }

    #[must_use]
    pub fn supports_service_setup_admin(&self) -> bool {
        self.capabilities
            .iter()
            .any(|cap| cap == CTRL_CAP_SERVICE_SETUP_ADMIN)
    }

    #[must_use]
    pub fn supports_owner_action(&self) -> bool {
        self.capabilities
            .iter()
            .any(|cap| cap == CTRL_CAP_OWNER_ACTION)
    }

    /// The peer accepts `CtrlCmd::UnifiedQueueShuffle`, the one-time reorder
    /// of the queue contents (queue-content-shuffle design D4).
    #[must_use]
    pub fn supports_queue_shuffle(&self) -> bool {
        self.capabilities
            .iter()
            .any(|cap| cap == CTRL_CAP_QUEUE_SHUFFLE)
    }

    /// The peer accepts `CtrlCmd::UnifiedQueueMoveSlots`, which moves one or
    /// more slot runs as one queue edit (gui-native-drag-and-drop design D15).
    #[must_use]
    pub fn supports_queue_move_slots(&self) -> bool {
        self.capabilities
            .iter()
            .any(|cap| cap == CTRL_CAP_QUEUE_MOVE_SLOTS)
    }

    /// Add the `snapclient-host` capability to the Hello of a peer that hosts
    /// a Snapclient output. `current()` never advertises it; the Stay-alive
    /// owner adds it when it can host one.
    #[must_use]
    pub fn with_snapclient_host(mut self) -> Self {
        self.capabilities.push(CTRL_CAP_SNAPCLIENT_HOST.to_string());
        self
    }

    /// The peer honors the optional `start_position_secs` field on
    /// `CtrlCmd::UnifiedQueueReplace` (queue-handoff-and-take design D4).
    #[must_use]
    pub fn supports_queue_replace_start_position(&self) -> bool {
        self.capabilities
            .iter()
            .any(|cap| cap == CTRL_CAP_QUEUE_REPLACE_START_POSITION)
    }

    /// The peer can decode the optional Emby person `id` and
    /// `primary_image_tag` in unified queue item payloads (gui-hero-design-polish D3).
    #[must_use]
    pub fn supports_emby_person_images(&self) -> bool {
        self.capabilities
            .iter()
            .any(|cap| cap == CTRL_CAP_EMBY_PERSON_IMAGES)
    }

    #[must_use]
    pub fn supports_playback_output(&self) -> bool {
        self.capabilities
            .iter()
            .any(|cap| cap == CTRL_CAP_PLAYBACK_OUTPUT)
    }

    /// The peer accepts an Emby Session output selection and receives the
    /// Emby Session output state (emby-session-owner-output design D3).
    #[must_use]
    pub fn supports_emby_session_output(&self) -> bool {
        self.capabilities
            .iter()
            .any(|cap| cap == CTRL_CAP_EMBY_SESSION_OUTPUT)
    }

    /// The peer accepts `CtrlCmd::SwitchPlaybackOutput`, which changes the
    /// playback output without handing playback off to it (design D4 of
    /// `switch-output-without-hand-off`).
    #[must_use]
    pub fn supports_output_switch(&self) -> bool {
        self.capabilities
            .iter()
            .any(|cap| cap == CTRL_CAP_OUTPUT_SWITCH)
    }

    #[must_use]
    pub fn supports_pinned_window(&self) -> bool {
        self.capabilities
            .iter()
            .any(|cap| cap == CTRL_CAP_PINNED_WINDOW)
    }

    /// The peer hosts a Snapclient output and serves
    /// `CtrlCmd::ApplySnapclientSetup`.
    #[must_use]
    pub fn supports_snapclient_host(&self) -> bool {
        self.capabilities
            .iter()
            .any(|cap| cap == CTRL_CAP_SNAPCLIENT_HOST)
    }

    /// The peer takes Queue credentials on `CtrlCmd::UnifiedQueueReplace` and
    /// `CtrlCmd::UnifiedQueueAppend` (design D1 of `mbvd-queue-credentials`).
    /// Only packaged `mbvd` advertises it.
    #[must_use]
    pub fn supports_queue_credentials(&self) -> bool {
        self.capabilities
            .iter()
            .any(|cap| cap == CTRL_CAP_QUEUE_CREDENTIALS)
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "queue/progress/book_queue/book_progress are four independently negotiated peer capabilities, not one state (design analysis, issue #804)"
)]
pub struct CtrlAudiobookshelfCapabilities {
    pub queue: bool,
    pub progress: bool,
    pub book_queue: bool,
    pub book_progress: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each supports_* bit is an independently negotiated optional protocol feature; no honest enum or bundle exists across queue/lifecycle/audio/auth/owner-source-update (design analysis, issue #804)"
)]
pub struct CtrlCompatibility {
    pub peer_protocol_version: u32,
    pub client_protocol_version: u32,
    pub supports_queue_append: bool,
    pub supports_lifecycle_shutdown: bool,
    pub supports_audio_only: bool,
    pub supports_control_auth: bool,
    pub audiobookshelf: CtrlAudiobookshelfCapabilities,
    pub supports_owner_queue_source_update: bool,
    pub supports_answered_queue_ops: bool,
    /// The peer runs Owner actions (`CtrlCmd::RunOwnerAction`); set from the
    /// peer Hello's `owner-action` capability by the Client's handshake.
    pub supports_owner_action: bool,
    /// The peer accepts `CtrlCmd::UnifiedQueueShuffle`; set from the peer
    /// Hello's `queue-shuffle` capability by the Client's handshake.
    pub supports_queue_shuffle: bool,
    /// The peer accepts `CtrlCmd::UnifiedQueueMoveSlots`, the one-command
    /// move of several slot runs (gui-native-drag-and-drop design D15); set
    /// from the peer Hello's `queue-move-slots` capability by the Client's
    /// handshake.
    pub supports_queue_move_slots: bool,
    /// The peer honors the optional `start_position_secs` field on
    /// `CtrlCmd::UnifiedQueueReplace`; set from the peer Hello's
    /// `queue-replace-start-position` capability by the Client's handshake.
    pub supports_queue_replace_start_position: bool,
    /// The peer accepts `CtrlCmd::SelectPlaybackOutput` and reports
    /// `CtrlEvent::PlaybackOutput` (cast-owner-output design D3); set from
    /// the peer Hello's `playback-output` capability by the Client's
    /// handshake.
    pub supports_playback_output: bool,
    /// The peer hosts and accepts an Emby Session output
    /// (emby-session-owner-output design D3); set from the peer Hello's
    /// `emby-session-output` capability by the Client's handshake.
    pub supports_emby_session_output: bool,
    /// The peer accepts `CtrlCmd::SwitchPlaybackOutput`, which changes the
    /// playback output without handing playback off to it
    /// (switch-output-without-hand-off design D6); set from the peer Hello's
    /// `output-switch` capability by the Client's handshake.
    pub supports_output_switch: bool,
    /// The peer can decode `QueueItem::Twitch` in unified queue commands,
    /// snapshots, and broadcasts (twitch-url-playback design D6); set from
    /// the peer Hello's `twitch-queue` capability by the Client's handshake.
    pub supports_twitch_queue: bool,
    /// The peer takes Queue credentials on a whole-queue replacement or an
    /// append (design D1 of `mbvd-queue-credentials`); set from the peer
    /// Hello's `queue-credentials` capability by the Client's handshake. Only
    /// packaged `mbvd` advertises it.
    pub supports_queue_credentials: bool,
    /// The peer hosts a Snapclient output and serves
    /// `CtrlCmd::ApplySnapclientSetup` (add-snapcast-service design D12);
    /// set from the peer Hello's `snapclient-host` capability by the
    /// Client's handshake.
    pub supports_snapclient_host: bool,
    /// The peer decodes `QueueItem::Subsonic` in unified queue commands,
    /// snapshots, and broadcasts, and serves `CtrlCmd::ApplyServiceSetup` for
    /// the kind (add-subsonic-service design D10); set from the peer Hello's
    /// `subsonic-queue` capability by the Client's handshake. A static
    /// transport capability: it never says a Subsonic setup is stored.
    pub supports_subsonic_queue: bool,
}

impl CtrlCompatibility {
    pub fn for_peer(peer_protocol_version: u32) -> Result<Self, CtrlError> {
        match peer_protocol_version {
            CTRL_PROTOCOL_VERSION => Ok(Self {
                peer_protocol_version,
                client_protocol_version: CTRL_PROTOCOL_VERSION,
                supports_queue_append: true,
                supports_lifecycle_shutdown: false,
                supports_audio_only: false,
                supports_control_auth: true,
                audiobookshelf: CtrlAudiobookshelfCapabilities {
                    queue: true,
                    progress: true,
                    book_queue: true,
                    book_progress: true,
                },
                supports_owner_queue_source_update: false,
                supports_answered_queue_ops: false,
                supports_owner_action: false,
                supports_queue_shuffle: false,
                supports_queue_move_slots: false,
                supports_queue_replace_start_position: false,
                supports_playback_output: false,
                supports_emby_session_output: false,
                supports_output_switch: false,
                supports_twitch_queue: false,
                supports_queue_credentials: false,
                supports_snapclient_host: false,
                supports_subsonic_queue: false,
            }),
            _ => Err(CtrlError::incompatible_protocol(peer_protocol_version)),
        }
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
}
