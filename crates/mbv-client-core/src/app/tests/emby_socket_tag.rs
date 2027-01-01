use super::*;
use crate::app::inbox::AppEvent;
use mbv_ws::WsEvent;

/// A buffered event from a replaced Emby socket is skipped, and the next
/// event of the current socket is the one the drain reads.
#[test]
fn stale_emby_event_is_skipped_for_the_next_current_one() {
    let mut app = tests::make_app_stub();
    app.ws_tag = 2;
    let sender = app.inbox.sender();
    assert!(sender.send(AppEvent::EmbyWs {
        tag: 1,
        event: WsEvent::Stop,
    }));
    assert!(sender.send(AppEvent::EmbyWs {
        tag: 2,
        event: WsEvent::Pause,
    }));

    assert!(matches!(app.next_current_ws_event(), Some(WsEvent::Pause)));
}
