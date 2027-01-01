//! The pinned-window fact (`add-gui-pin-window` row 12.4): the Hello claim is
//! endpoint-scoped, the report travels on the local Owner link, and the Owner's
//! toggle drains as the neutral Client fact the Client acts on.

use mbv_ctrl::player::PlayerEvent;
use mbv_remote_player::DaemonEndpoint;
use rstest::rstest;

use crate::app::client_drains::{ClientLifecycle, PlayerEventDrain};
use crate::app::owner_link::hello_claims;
use crate::app::tests::make_app_stub;
use crate::{ClientCapabilities, ClientCapability};

#[rstest]
#[case::local_endpoint(DaemonEndpoint::Local, true)]
#[case::peer_endpoint(DaemonEndpoint::Tcp("127.0.0.1:9".parse().unwrap()), false)]
fn the_pinned_window_claim_is_made_on_the_local_endpoint_only(
    #[case] endpoint: DaemonEndpoint,
    #[case] expected: bool,
) {
    let capabilities = ClientCapabilities::empty().with(ClientCapability::PinnedWindow);

    assert_eq!(
        hello_claims(capabilities, &endpoint).window.pinned,
        expected
    );
}

/// The one GUI window's claim is endpoint-scoped too
/// (`add-gui-inline-video` design D16): only the local Owner link advertises
/// `single-gui-window`, because only that Owner can refuse a second window over
/// this one. A Client that claims no GUI window never advertises it.
#[rstest]
#[case::local_endpoint(DaemonEndpoint::Local, true, true)]
#[case::peer_endpoint(DaemonEndpoint::Tcp("127.0.0.1:9".parse().unwrap()), true, false)]
#[case::no_gui_window_claim(DaemonEndpoint::Local, false, false)]
fn the_single_gui_window_claim_is_made_on_the_local_endpoint_only(
    #[case] endpoint: DaemonEndpoint,
    #[case] claims_a_window: bool,
    #[case] expected: bool,
) {
    let capabilities = ClientCapabilities::empty().with(ClientCapability::SingleGuiWindow);
    let capabilities = if claims_a_window {
        capabilities
    } else {
        ClientCapabilities::empty()
    };

    assert_eq!(
        hello_claims(capabilities, &endpoint).gui_window != mbv_remote_player::GuiWindowClaim::None,
        expected
    );
}

#[test]
fn the_report_is_sent_on_the_suspended_home_link_not_the_active_peer() {
    let mut app = make_app_stub();
    app.set_player_for_test();
    app.set_suspended_local_for_test();
    app.set_player_endpoint_for_test(DaemonEndpoint::Tcp("127.0.0.1:9".parse().unwrap()));

    assert!(app.report_pinned_window(true, false));

    assert!(app.took_pinned_window_report_on_home_for_test(true));
    assert!(!app.took_pinned_window_report_on_active_for_test(true));
}

#[test]
fn the_report_is_not_sent_when_attached_to_a_peer_with_no_home_link() {
    let mut app = make_app_stub();
    app.set_player_endpoint_for_test(DaemonEndpoint::Tcp("127.0.0.1:9".parse().unwrap()));

    assert!(!app.report_pinned_window(true, false));
}

#[test]
fn a_drained_toggle_is_the_neutral_client_fact() {
    let mut app = make_app_stub();
    let (events, _) = app.link_senders_for_test();
    events.send(PlayerEvent::TogglePinnedWindow).unwrap();

    assert_eq!(
        app.drain_player_event(),
        PlayerEventDrain::Client(ClientLifecycle::TogglePinnedWindow)
    );
}
