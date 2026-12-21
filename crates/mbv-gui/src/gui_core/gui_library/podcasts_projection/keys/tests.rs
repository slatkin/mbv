//! Tests of the Podcasts destination's typed row keys (change
//! `unify-tree-group-state-and-podcast-keys`, tasks 1.1, 1.2): a row key parses
//! in one step to the branch and the episode it names, a minted key prints the
//! bytes it parses with the show id named once, and no form the typed keys do
//! not mint parses at all.

use rstest::rstest;

use super::*;

/// Contract (change `unify-tree-group-state-and-podcast-keys`, task 1.2): a row
/// key parses to its branch and its episode in one step — the encoding's length
/// prefix, not a scan over the separator, says where the ids split — and the
/// forms the typed key replaces parse to nothing: the old doubled show id is no
/// encoding, a bare encoded id carries no branch, and a band row is no episode.
#[rstest]
#[case::a_show_row(
    "podcast-show:6:show-aa-old",
    Ok(PodcastRowKey::Show(GuiPodcastEpisodeId::new(
        "show-a".into(),
        "a-old".into()
    )))
)]
#[case::a_show_row_whose_id_holds_the_separator(
    "podcast-show:6:show:1ep:2",
    Ok(PodcastRowKey::Show(GuiPodcastEpisodeId::new(
        "show:1".into(),
        "ep:2".into()
    )))
)]
#[case::a_recent_row(
    "podcast-recent:6:show-aa-old",
    Ok(PodcastRowKey::Recent(GuiPodcastEpisodeId::new(
        "show-a".into(),
        "a-old".into()
    )))
)]
#[case::the_dropped_doubled_show_row(
    "podcast-show:show-a:6:show-aa-old",
    Err(PodcastRowKeyError::NotAnEpisodeId)
)]
#[case::a_bare_encoded_id("6:show-aa-old", Err(PodcastRowKeyError::UnknownBranch))]
#[case::a_band_row("podcast-group:show:show-a", Err(PodcastRowKeyError::UnknownBranch))]
fn a_row_key_parses_only_the_forms_it_mints(
    #[case] row: &str,
    #[case] expected: Result<PodcastRowKey, PodcastRowKeyError>,
) {
    assert_eq!(row.parse::<PodcastRowKey>(), expected);
}

/// Contract (change `unify-tree-group-state-and-podcast-keys`, task 1.2): a
/// minted row key prints the bytes it parses, the show id named once — the
/// doubled show id of the key it replaces is gone.
#[test]
fn a_show_row_key_prints_the_bytes_it_parses() {
    let key = PodcastRowKey::Show(GuiPodcastEpisodeId::new("show-a".into(), "a-old".into()));
    let row = key.to_string();

    assert_eq!(row, "podcast-show:6:show-aa-old");
    assert_eq!(row.parse::<PodcastRowKey>(), Ok(key));
}

/// Contract (change `unify-tree-group-state-and-podcast-keys`, task 1.2): one
/// typed key owns both of a band's bytes — the tree row that opens the show and
/// the saved entry that reopens it — and reads either back to the show it
/// names. The shared group codec writes the saved form from this key's id, so
/// the test names that form's bytes and reads them back through the type.
#[test]
fn a_band_key_owns_both_of_its_forms() {
    let band = PodcastGroupKey::new("show-a".to_owned());

    assert_eq!(band.row(), "podcast-group:show:show-a");
    assert_eq!(PodcastGroupKey::parse(&band.row()), Some(band.clone()));
    assert_eq!(PodcastGroupKey::parse("show:show-a"), Some(band.clone()));
    assert_eq!(band.show_id(), "show-a");
}
