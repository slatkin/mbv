//! The Snapcast form's Snapclient contracts (change
//! `unify-service-setup-lifecycle`, row 7.2, design D10, spec
//! `snapcast-snapclient`): the Snapclient fields are the form's own, so a Save
//! submits what they hold and refuses a port or latency that is not a valid
//! number under its field.

use super::*;

/// The same fields with the local Snapclient's six set from `snapclient`: its
/// host, port, soundcard, latency, player, and mixer, as the form holds them.
fn with_snapclient(mut form: [String; 11], snapclient: [&str; 6]) -> [String; 11] {
    for (index, value) in snapclient.into_iter().enumerate() {
        form[crate::app::dispatch::session::snapcast_setup_input::SNAPCLIENT_HOST_FIELD + index] =
            value.to_owned();
    }
    form
}

/// Owns the submitted-values contract of change `unify-service-setup-lifecycle`
/// row 7.2 (design D10): the Snapclient fields are the form's own, so a Save
/// hands the validation what the fields hold — an empty field clears the
/// override the record carries, and each pick names the choice it shows.
#[test]
fn a_save_submits_the_forms_snapclient_fields() {
    let _guard = TestStateDirGuard::new();
    let mut app = app_with_saved_setup();
    {
        let mut config = app.config.lock().unwrap();
        let setup = config.snapcast_setup.as_mut().expect("a saved setup");
        setup.snapclient_host = Some("hall.local".into());
        setup.snapclient_mixer = Some(mbv_config::Mixer::Software);
    };
    let (submitted_tx, submitted_rx) = std::sync::mpsc::channel();
    app.snapcast_setup_validation = Box::new(move |request| {
        submitted_tx
            .send(request.snapclient)
            .expect("the test holds the submitted-values receiver");
        let (tx, rx) = std::sync::mpsc::channel();
        drop(tx);
        rx
    });
    app.fill_snapcast_setup_form(with_snapclient(
        fields(
            "music.local",
            &mbv_config::DEFAULT_SNAPCAST_PORT.to_string(),
            "",
            "",
            "",
        ),
        ["", "", "", "", "alsa", "hardware"],
    ));

    app.submit_snapcast_setup();

    let submitted = submitted_rx
        .try_recv()
        .expect("the submit handed the values to the validation");
    assert_eq!(
        submitted.host, None,
        "an empty field clears the override the record holds"
    );
    assert_eq!(submitted.player, mbv_config::Player::Alsa);
    assert_eq!(submitted.mixer, Some(mbv_config::Mixer::Hardware));
}

/// Owns design D10's refusal half: a Snapclient port or latency that is not a
/// valid number refuses the Save under its own field, so the page paints the
/// message there and no attempt arms.
#[rstest::rstest]
#[case::port(
    ["", "seventy", "", "", "pulse", ""],
    "snapclientPort",
    "Snapclient port must be a number between 1 and 65535"
)]
#[case::latency(
    ["", "", "", "1.5", "pulse", ""],
    "snapclientLatency",
    "Latency must be a number of milliseconds, at most 2000"
)]
fn an_invalid_snapclient_number_is_refused_under_its_field(
    #[case] snapclient: [&str; 6],
    #[case] field: &'static str,
    #[case] message: &'static str,
) {
    let _guard = TestStateDirGuard::new();
    let mut app = tests::make_app_stub();
    app.fill_snapcast_setup_form(with_snapclient(
        fields(
            "music.local",
            &mbv_config::DEFAULT_SNAPCAST_PORT.to_string(),
            "",
            "",
            "",
        ),
        snapclient,
    ));

    app.submit_snapcast_setup();

    let draft = app.snapcast_setup_draft().expect("the form stays open");
    assert_eq!(draft.refusal, Some(FormRefusal::at(field, message)));
    assert!(!draft.busy, "the refusal arms no attempt");
}
