//! The bounded per-album track fan-out's read (design D3): an album the queue
//! holds for a slot still owes its listing, so a caller that must not settle
//! early reads it as loading before the request starts. No request leaves the
//! process: the slots are seeded, and the queued album starts nothing.

use crate::app::tests::make_app_stub;
use mbv_queue::ServiceKind;

/// The queue's slot budget, as `MAX_ALBUM_TRACK_FETCHES` bounds it: the albums
/// a page already holds every slot for.
const BUSY_SLOTS: [&str; 6] = ["alb-1", "alb-2", "alb-3", "alb-4", "alb-5", "alb-6"];

/// The album key the fan-out addresses.
fn album_key(id: &str) -> mbv_music_model::MusicKey {
    mbv_music_model::MusicKey {
        service: ServiceKind::Emby,
        id: id.to_owned(),
    }
}

/// Contract (design D3): an album waiting in the fan-out's queue while every
/// slot is busy is still owed its track listing, so Find in Library's track
/// landing keeps waiting instead of settling on the album row — the read a
/// refresh of a whole artist page needs, whose albums outnumber the slots.
#[test]
fn a_queued_album_track_fetch_reads_as_loading() {
    let mut app = make_app_stub();
    for album_id in BUSY_SLOTS {
        app.album_track_fetches_in_flight
            .insert(album_id.to_owned());
    }

    app.request_albums_tracks(vec!["alb-queued".to_owned()]);

    assert!(
        app.pending_album_track_fetches
            .iter()
            .any(|pending| pending == "alb-queued"),
        "the album waits for a slot"
    );
    assert!(
        app.music_album_tracks_loading(&album_key("alb-queued")),
        "a queued album still owes its listing"
    );
    assert!(
        !app.music_album_tracks_loading(&album_key("alb-idle")),
        "an album the fan-out never armed owes nothing"
    );
}
