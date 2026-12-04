//! The range row's pointer map: the value a pointer over the track names, and
//! the ends the row holds it inside. The map is pure, so the test needs no
//! layout.

use rstest::rstest;

use crate::window::input::slider_value_at;

/// Contract (`add-snapcast-service` design D6, D14): a pointer over the track
/// names the value at its column, and a pointer past either end stays inside
/// the range.
#[rstest]
#[case::left_edge(0.0, 0)]
#[case::quarter(50.0, 125)]
#[case::middle(100.0, 250)]
#[case::right_edge(200.0, 500)]
#[case::past_the_right_edge(260.0, 500)]
#[case::past_the_left_edge(-10.0, 0)]
fn the_track_maps_a_pointer_offset_to_a_value(#[case] x: f64, #[case] value: i64) {
    assert_eq!(slider_value_at(x, 200.0, 0, 500), value);
}
