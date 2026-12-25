//! The one required-field check the Settings forms share (change
//! `per-source-settings-pages`, design D11): each field's rule, the refusal a
//! submit answers with, and the check the Emby, Audiobookshelf, Snapcast, and
//! Feed forms all run before they act.
//!
//! A field is declared once, as a [`FormFieldRule`], and that one declaration
//! drives both the required mark a page paints and the check its submit runs.
//! Beside it sits [`normalize_setup_values`], the one normalization a Service's
//! Save and Test both run, so the two cannot send different values.
//! The module is public because the GUI's Feed form runs the same check: the
//! form's draft lives in the GUI, so the rule type and the check are all the
//! core hands it.

/// What a form field demands of its value before the form submits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Requirement {
    /// The field may be empty.
    Optional,
    /// The field must hold a value.
    Required,
    /// The field must hold a value unless the form submits a saved
    /// credential that covers it.
    RequiredUnlessSaved,
}

impl Requirement {
    /// Whether the field must hold a value, where `saved` says a saved
    /// credential covers it: the one answer the required mark and the check
    /// both read.
    #[must_use]
    pub fn demands(self, saved: bool) -> bool {
        match self {
            Self::Optional => false,
            Self::Required => true,
            Self::RequiredUnlessSaved => !saved,
        }
    }
}

/// One field of a submitted form: the name the field answers to, the label
/// its refusal reads, and what it demands.
///
/// The name is the field's `data-settings-field` name, so a refusal reaches
/// the field it names without an index the two sides must keep in step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormFieldRule {
    /// The field's name: the name the painted field answers to.
    pub name: &'static str,
    /// The field's label: its required refusal reads `<label> is required`.
    pub label: &'static str,
    /// What the field demands before the form submits.
    pub requirement: Requirement,
}

impl FormFieldRule {
    /// The rule of the field named `name`, labelled `label`, that
    /// `requirement` describes.
    #[must_use]
    pub const fn new(name: &'static str, label: &'static str, requirement: Requirement) -> Self {
        Self {
            name,
            label,
            requirement,
        }
    }
}

/// A submit the form refuses: the field that carries the refusal, and the
/// message it paints under its input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormRefusal {
    /// The refused field's name.
    pub field: &'static str,
    /// The message the refused field paints.
    pub message: String,
}

impl FormRefusal {
    /// The refusal of the field named `field`, showing `message`.
    #[must_use]
    pub fn at(field: &'static str, message: impl Into<String>) -> Self {
        Self {
            field,
            message: message.into(),
        }
    }

    /// Drop `refusal` when it names `field` (design D11 *Timing*).
    pub fn clear_in(refusal: &mut Option<Self>, field: &str) {
        if refusal
            .as_ref()
            .is_some_and(|refusal| refusal.field == field)
        {
            *refusal = None;
        }
    }
}

/// Refuse the first field that is empty when it demands a value, in `rules`
/// order — the fields' paint order. `values` holds each field's text in the
/// same order, and `saved` says whether the form submits a saved credential
/// that covers a [`Requirement::RequiredUnlessSaved`] field. A field that
/// holds only whitespace is empty, as [`value_is_empty`] answers (change
/// `unify-service-setup-lifecycle`, design D3).
///
/// # Errors
///
/// The [`FormRefusal`] that the first empty required field raises.
pub fn check_required<const N: usize>(
    rules: &[FormFieldRule; N],
    values: &[String; N],
    saved: bool,
) -> Result<(), FormRefusal> {
    rules
        .iter()
        .zip(values)
        .find_map(|(rule, value)| {
            (rule.requirement.demands(saved) && value_is_empty(value))
                .then(|| FormRefusal::at(rule.name, format!("{} is required", rule.label)))
        })
        .map_or(Ok(()), Err)
}

/// Whether a field's value counts as empty: text that holds only whitespace is
/// no text at all. The required check reads this answer, and so does a Submit
/// that decides a saved credential still covers a
/// [`Requirement::RequiredUnlessSaved`] field (change
/// `unify-service-setup-lifecycle`, design D3).
#[must_use]
pub(crate) fn value_is_empty(value: &str) -> bool {
    value.trim().is_empty()
}

/// Normalize a Service setup form's typed values for the action that sends
/// them: the server URL and the account name are trimmed, the URL loses its
/// trailing `/`, and the secret is kept exactly as typed (change
/// `unify-service-setup-lifecycle`, design D3).
///
/// Both Save and Test run this one function over the values they send, so a
/// password that ends in a space reaches the server with the space from either
/// action. An empty field stays empty, so the check that follows reads the
/// same values it refuses.
#[must_use]
pub(crate) fn normalize_setup_values<const N: usize>(
    rules: &[FormFieldRule; N],
    values: &[String; N],
) -> [String; N] {
    // A field's rule is its one declaration, and its name is what says which
    // value the field holds.
    std::array::from_fn(|index| match rules[index].name {
        SERVER_URL_FIELD => mbv_config::normalize_server_url(&values[index]),
        USERNAME_FIELD => values[index].trim().to_owned(),
        _ => values[index].clone(),
    })
}

/// Whether the committed setup still names the connection a form submits,
/// which is the only case a saved credential covers a
/// [`Requirement::RequiredUnlessSaved`] field (design D11): the mark a page
/// paints and the check its submit runs read this one answer.
///
/// The server URL matches the committed one after the trim a submit applies to
/// it. The account name matches too, exactly: an empty committed name covers an
/// empty typed name only — a legacy Emby record holds no name, and a typed name
/// beside it is a connection the saved credential cannot cover, so the form
/// demands the password. Audiobookshelf holds no name at all, so its caller
/// passes an empty name on both sides.
#[must_use]
pub fn identity_unchanged(
    committed_server_url: &str,
    committed_username: &str,
    server_url: &str,
    username: &str,
) -> bool {
    mbv_config::normalize_server_url(server_url) == committed_server_url
        && committed_username == username.trim()
}

/// The name of the server URL field a Service setup form paints, as the
/// normalization [`normalize_setup_values`] runs recognizes it.
const SERVER_URL_FIELD: &str = "serverUrl";

/// The name of the account name field Emby's and Subsonic's setup forms paint,
/// which is trimmed like the server URL and never like the secret.
const USERNAME_FIELD: &str = "username";

/// The Emby setup form's fields, in paint order: the server URL, the
/// username, and the password, which a saved credential covers while the
/// connection is unchanged, and the Library layout pick, whose value is the
/// layout it shows and which a Save writes to `[emby.music]` (change
/// `unify-service-setup-lifecycle`, design D2, D9).
pub const EMBY_SETUP_RULES: [FormFieldRule; 4] = [
    FormFieldRule::new(SERVER_URL_FIELD, "Server URL", Requirement::Required),
    FormFieldRule::new(USERNAME_FIELD, "Username", Requirement::Required),
    FormFieldRule::new("password", "Password", Requirement::RequiredUnlessSaved),
    FormFieldRule::new(EMBY_LAYOUT_FIELD, "Library layout", Requirement::Optional),
];

/// The name of the Emby form's Library layout pick (change
/// `unify-service-setup-lifecycle`, design D9): a pick is a field of the form,
/// so the layout travels to the Save the way every other value does (design
/// D2).
pub const EMBY_LAYOUT_FIELD: &str = "embyLayout";

/// The Audiobookshelf setup form's fields, in paint order: the server URL,
/// and the API key, which a saved key covers while the connection is
/// unchanged.
pub const AUDIOBOOKSHELF_SETUP_RULES: [FormFieldRule; 2] = [
    FormFieldRule::new(SERVER_URL_FIELD, "Server URL", Requirement::Required),
    FormFieldRule::new("apiKey", "API key", Requirement::RequiredUnlessSaved),
];

/// The Subsonic setup form's fields, in paint order: the server URL, the
/// username, the password, which a saved credential covers while the
/// connection is unchanged, and the Library layout pick, whose value is the
/// layout it shows (change `unify-service-setup-lifecycle`, design D2, D9).
pub const SUBSONIC_SETUP_RULES: [FormFieldRule; 4] = [
    FormFieldRule::new(SERVER_URL_FIELD, "Server URL", Requirement::Required),
    FormFieldRule::new(USERNAME_FIELD, "Username", Requirement::Required),
    FormFieldRule::new("password", "Password", Requirement::RequiredUnlessSaved),
    FormFieldRule::new(
        SUBSONIC_LAYOUT_FIELD,
        "Library layout",
        Requirement::Optional,
    ),
];

/// The name of the Subsonic form's Library layout pick (change
/// `unify-service-setup-lifecycle`, design D9): a pick is a field of the form,
/// so the layout travels to the Save the way every other value does (design
/// D2).
pub const SUBSONIC_LAYOUT_FIELD: &str = "subsonicLayout";

/// The OPDS setup form's fields, in paint order: the server URL, the
/// username, and the password, which a saved credential covers while the
/// connection is unchanged (change `add-opds-ebook-reader`, design D3). The
/// catalog has no Library layout, so the form holds the three Subsonic fields
/// minus its pick.
pub const OPDS_SETUP_RULES: [FormFieldRule; 3] = [
    FormFieldRule::new(SERVER_URL_FIELD, "Server URL", Requirement::Required),
    FormFieldRule::new(USERNAME_FIELD, "Username", Requirement::Required),
    FormFieldRule::new("password", "Password", Requirement::RequiredUnlessSaved),
];

/// The layout value that names the grouped shape, `levels`
/// `["group", "album"]`, which is the default: one group per top-level folder,
/// then its albums. The Emby and Subsonic forms' Library layout picks share the
/// value grammar, and each Save writes it to its own Service's
/// `[<service>.music]` levels (change `unify-service-setup-lifecycle`, design
/// D9).
pub const LAYOUT_GROUPED: &str = "group,album";

/// The layout value that names the album-only shape, `levels` `["album"]`.
pub const LAYOUT_ALBUM_ONLY: &str = "album";

/// The `[<service>.music]` levels a form's layout value names: the album-only
/// shape for [`LAYOUT_ALBUM_ONLY`], and the grouped default for every other
/// value — the shape a pick paints for a value that names neither, so a form
/// value the parse would refuse still writes a shape the Service browses.
#[must_use]
pub fn levels_for_layout(layout: &str) -> Vec<String> {
    match layout.trim() {
        LAYOUT_ALBUM_ONLY => vec!["album".to_owned()],
        _ => vec!["group".to_owned(), "album".to_owned()],
    }
}

/// The layout value that names `levels`, the inverse of [`levels_for_layout`]:
/// the value a form's pick seeds from the committed layout, so the pick shows
/// the layout in force. `["album"]` names the album-only shape and every other
/// list names the grouped shape.
#[must_use]
pub fn layout_for_levels(levels: &[String]) -> &'static str {
    if matches!(levels, [only] if only.as_str() == "album") {
        LAYOUT_ALBUM_ONLY
    } else {
        LAYOUT_GROUPED
    }
}

/// The Snapcast setup form's fields, in paint order: the host and the port
/// (indexes 0 and 1, as `snapcast_setup_input` names them), then the three
/// certificate paths, which only a TLS host uses, then the local Snapclient's
/// four values, which save with the connection in its one write (change
/// `unify-service-setup-lifecycle`, design D10) and whose empty field clears
/// that override, and finally its two picks, whose value is the picked choice
/// (design D2).
pub const SNAPCAST_SETUP_RULES: [FormFieldRule; 11] = [
    FormFieldRule::new("snapcastHost", "Host", Requirement::Required),
    FormFieldRule::new("snapcastPort", "Port", Requirement::Required),
    FormFieldRule::new("snapcastCaFile", "CA certificate", Requirement::Optional),
    FormFieldRule::new(
        "snapcastCertFile",
        "Client certificate",
        Requirement::Optional,
    ),
    FormFieldRule::new("snapcastKeyFile", "Client key", Requirement::Optional),
    FormFieldRule::new(
        SNAPCLIENT_HOST_FIELD,
        "Snapclient host",
        Requirement::Optional,
    ),
    FormFieldRule::new(
        SNAPCLIENT_PORT_FIELD,
        "Snapclient port",
        Requirement::Optional,
    ),
    FormFieldRule::new(
        SNAPCLIENT_SOUNDCARD_FIELD,
        "Snapclient soundcard",
        Requirement::Optional,
    ),
    FormFieldRule::new(
        SNAPCLIENT_LATENCY_FIELD,
        "Snapclient latency",
        Requirement::Optional,
    ),
    FormFieldRule::new(
        SNAPCLIENT_PLAYER_FIELD,
        "Snapclient player",
        Requirement::Optional,
    ),
    FormFieldRule::new(
        SNAPCLIENT_MIXER_FIELD,
        "Snapclient mixer",
        Requirement::Optional,
    ),
];

/// The name of the Snapcast form's Snapclient host field: the override of the
/// host the Snapclient streams from, empty while it follows the Snapserver's.
pub const SNAPCLIENT_HOST_FIELD: &str = "snapclientHost";

/// The name of the Snapcast form's Snapclient port field: the override of the
/// streaming port, empty while the default 1704 applies.
pub const SNAPCLIENT_PORT_FIELD: &str = "snapclientPort";

/// The name of the Snapcast form's soundcard field, which only the ALSA player
/// applies.
pub const SNAPCLIENT_SOUNDCARD_FIELD: &str = "snapclientSoundcard";

/// The name of the Snapcast form's latency field, in milliseconds, which only
/// the ALSA player applies.
pub const SNAPCLIENT_LATENCY_FIELD: &str = "snapclientLatency";

/// The name of the Snapcast form's player pick (change
/// `unify-service-setup-lifecycle`, design D2): a pick is a field of the form,
/// and its value is the player it shows.
pub const SNAPCLIENT_PLAYER_FIELD: &str = "snapclientPlayer";

/// The name of the Snapcast form's mixer pick: its value is the mixer it
/// shows, empty while the Snapclient uses its own default mixer.
pub const SNAPCLIENT_MIXER_FIELD: &str = "snapclientMixer";
