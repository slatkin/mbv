//! Tests of the Podcasts destination's typed row keys (change
//! `unify-tree-group-state-and-podcast-keys`, tasks 1.1, 1.2, 4.1): a row key
//! parses in one step to the branch and the episode it names, a minted key
//! prints the bytes it parses with the show id named once, the borrowed mints
//! write those same bytes, and no form the typed keys do not mint parses at
//! all.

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

/// Contract (change `unify-tree-group-state-and-podcast-keys`, task 4.1, design
/// D5): one writer owns a key's bytes, so the mint a row build calls with the
/// ids it already borrows writes what the typed key's `Display` writes — on
/// either branch, and for a band's row — an id that holds the separator
/// included, because the encoding's length prefix is what splits the pair.
#[rstest]
#[case::a_show_row(
    PodcastRowKey::show_row("show-a", "a-old"),
    PodcastRowKey::Show(GuiPodcastEpisodeId::new("show-a".into(), "a-old".into())).to_string()
)]
#[case::a_show_row_whose_show_id_holds_the_separator(
    PodcastRowKey::show_row("show:1", "ep:2"),
    PodcastRowKey::Show(GuiPodcastEpisodeId::new("show:1".into(), "ep:2".into())).to_string()
)]
#[case::a_recent_row(
    PodcastRowKey::recent_row("show-a", "a-old"),
    PodcastRowKey::Recent(GuiPodcastEpisodeId::new("show-a".into(), "a-old".into())).to_string()
)]
#[case::a_recent_row_whose_show_id_holds_the_separator(
    PodcastRowKey::recent_row("show:1", "ep:2"),
    PodcastRowKey::Recent(GuiPodcastEpisodeId::new("show:1".into(), "ep:2".into())).to_string()
)]
#[case::a_band_row(
    PodcastGroupKey::row_of("show:1"),
    PodcastGroupKey::new("show:1".to_owned()).row()
)]
fn a_borrowed_mint_writes_the_typed_keys_bytes(#[case] minted: String, #[case] typed: String) {
    assert_eq!(minted, typed);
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
