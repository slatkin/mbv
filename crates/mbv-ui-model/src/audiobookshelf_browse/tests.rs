//! Regression tests for Audiobookshelf browse states and browse-kind resolution.

use crate::feed_age::FeedAgeGroup;
use mbv_audiobookshelf::{
    AudiobookshelfAudioFile, AudiobookshelfBook, AudiobookshelfDownloadedEpisode,
    AudiobookshelfLibrary, AudiobookshelfProgress, AudiobookshelfShow,
};

use super::*;
use mbv_audiobookshelf::audiobook_author_sort_key;
use std::collections::HashSet;

fn library() -> AudiobookshelfLibrary {
    AudiobookshelfLibrary {
        id: "library".into(),
        name: "Podcasts".into(),
        media_type: "podcast".into(),
    }
}

fn show(id: &str, title: &str) -> AudiobookshelfShow {
    AudiobookshelfShow {
        library_item_id: id.into(),
        updated_at_ms: 0,
        title: title.into(),
        author: None,
        description: None,
        cover_path: None,
        num_episodes: None,
    }
}

fn episode(show: &str, id: &str) -> AudiobookshelfDownloadedEpisode {
    AudiobookshelfDownloadedEpisode {
        library_item_id: show.into(),
        episode_id: id.into(),
        title: id.into(),
        description: None,
        published_at: None,
        duration_seconds: None,
    }
}

#[test]
fn episode_cache_fills_progressively_per_show_and_dedupes() {
    let mut state = AudiobookshelfBrowseState::new(library());
    state.append_page(1, 20, 2, vec![show("a", "A"), show("b", "B")]);

    // Each show's fetch lands separately and joins the flat view without
    // disturbing the other shows' cached entries.
    state.cache_detail(
        "a".into(),
        vec![episode("a", "a-one"), episode("a", "a-two")],
    );
    assert_eq!(
        state
            .visible_episodes(AudiobookshelfEpisodeFilter::All)
            .into_iter()
            .map(|episode| episode.episode_id.as_str())
            .collect::<Vec<_>>(),
        ["a-one", "a-two"]
    );

    state.cache_detail("b".into(), vec![episode("b", "b-one")]);
    assert_eq!(
        state
            .visible_episodes(AudiobookshelfEpisodeFilter::All)
            .into_iter()
            .map(|episode| episode.episode_id.as_str())
            .collect::<Vec<_>>(),
        ["a-one", "a-two", "b-one"],
        "the flat view concatenates the cached shows in show order"
    );
    assert_eq!(
        state.detail_cache["a"],
        vec![episode("a", "a-one"), episode("a", "a-two")]
    );

    // A re-arrival replaces the show's entry: append at most once, never
    // a duplicate.
    state.cache_detail("a".into(), vec![episode("a", "a-one")]);
    assert_eq!(
        state
            .visible_episodes(AudiobookshelfEpisodeFilter::All)
            .into_iter()
            .map(|episode| episode.episode_id.as_str())
            .collect::<Vec<_>>(),
        ["a-one", "b-one"]
    );
}

#[test]
fn catalog_replacement_stages_until_commit_reconciles() {
    let mut state = AudiobookshelfBrowseState::new(library());
    state.append_page(1, 20, 2, vec![show("a", "A"), show("b", "B")]);
    state.selected_episode = Some(("b".into(), "b-one".into()));

    // Staging keeps the published catalog and selection while loading, and a
    // partial page is never treated as proof that an identity is gone.
    let request = state.begin_catalog_replacement();
    assert_eq!(
        state.shows.len(),
        2,
        "the published catalog survives loading"
    );
    assert!(state.append_replacement_page(request, 0, 20, 2, vec![show("a", "A renamed")]));
    assert_eq!(state.replacement_needs_page(request), Some(1));
    assert_eq!(
        state.shows[0].title, "A",
        "staging does not mutate the published catalog"
    );
    assert_eq!(state.selected_id.as_deref(), Some("a"));
    assert_eq!(state.selected_episode, Some(("b".into(), "b-one".into())));

    // A failed traversal discards the batch and keeps the published catalog.
    assert!(state.abort_catalog_replacement(request));
    assert_eq!(state.shows.len(), 2);
    assert_eq!(state.selected_episode, Some(("b".into(), "b-one".into())));

    // A completed replacement is authoritative: changed metadata and
    // deletions publish, and the selection, committed pill and selected
    // episode reconcile against it.
    let request = state.begin_catalog_replacement();
    assert!(state.append_replacement_page(request, 0, 20, 1, vec![show("a", "A renamed")]));
    assert_eq!(state.replacement_needs_page(request), None);
    assert!(state.commit_catalog_replacement(request));
    assert_eq!(
        state
            .shows
            .iter()
            .map(|show| show.title.as_str())
            .collect::<Vec<_>>(),
        ["A renamed"],
        "the completed replacement updates metadata and removes deleted shows"
    );
    assert_eq!(
        state.selected_id.as_deref(),
        Some("a"),
        "a still-present selection is kept"
    );
    assert_eq!(
        state.selected_episode, None,
        "a removed show's selected episode is reconciled away at commit"
    );

    // #745: a refresh begun while a published page request is in flight
    // retires the superseded published mark, so aborting the replacement
    // cannot strand the published catalog behind a leaked loading mark.
    let mut paginating = AudiobookshelfBrowseState::new(library());
    paginating.append_page(0, 20, 2, vec![show("a", "A")]);
    paginating.loading_pages.insert(1);
    let request = paginating.begin_catalog_replacement();
    assert!(
        !paginating.loading_pages.contains(&1),
        "the superseded published page mark is retired"
    );
    assert!(paginating.abort_catalog_replacement(request));
    assert_eq!(
        paginating.needs_page(),
        Some(1),
        "the published catalog can still paginate after an aborted refresh"
    );
}

#[test]
fn commit_prunes_failure_marks_to_surviving_shows() {
    let mut state = AudiobookshelfBrowseState::new(library());
    state.append_page(1, 20, 2, vec![show("a", "A"), show("b", "B")]);
    state.detail_failed_ids = HashSet::from(["a".to_owned(), "b".to_owned()]);

    let request = state.begin_catalog_replacement();
    assert!(state.append_replacement_page(request, 0, 20, 1, vec![show("a", "A")]));
    assert!(state.commit_catalog_replacement(request));

    assert_eq!(
        state.detail_failed_ids,
        HashSet::from(["a".to_owned()]),
        "failure marks are pruned to the surviving shows"
    );
}

#[test]
fn a_committed_show_scope_outlives_its_show() {
    let mut state = AudiobookshelfBrowseState::new(library());
    state.append_page(1, 20, 2, vec![show("a", "A"), show("b", "B")]);
    // One writer (change `unify-tree-group-state-and-podcast-keys` design D4):
    // the GUI Client commits the scope, so the catalog commit reads it and
    // never closes it.
    state.detail_scope = PodcastDetailScope::Show("b".into());

    let request = state.begin_catalog_replacement();
    assert!(state.append_replacement_page(request, 0, 20, 1, vec![show("a", "A")]));
    assert!(state.commit_catalog_replacement(request));

    assert_eq!(
        state.detail_scope,
        PodcastDetailScope::Show("b".into()),
        "a catalog that dropped the show leaves the committed scope alone"
    );
}

#[test]
fn episode_by_identity_resolves_across_shows_and_requires_both_ids() {
    let mut state = AudiobookshelfBrowseState::new(library());
    state.append_page(1, 20, 2, vec![show("a", "A"), show("b", "B")]);
    state.cache_detail("a".into(), vec![episode("a", "shared")]);
    state.cache_detail("b".into(), vec![episode("b", "shared")]);

    assert_eq!(
        state
            .episode_by_identity("b", "shared")
            .map(|episode| episode.library_item_id.as_str()),
        Some("b"),
        "the same episode id on two shows stays isolated by show identity"
    );
    assert!(state.episode_by_identity("a", "missing").is_none());
    assert!(state.episode_by_identity("c", "shared").is_none());
}

fn progress(
    show: &str,
    id: &str,
    current_time_seconds: f64,
    is_finished: bool,
) -> AudiobookshelfProgress {
    AudiobookshelfProgress {
        library_item_id: show.into(),
        episode_id: id.into(),
        current_time_seconds,
        is_finished,
    }
}

#[test]
fn episode_progress_keeps_one_episode_id_apart_per_show() {
    let mut state = AudiobookshelfBrowseState::new(library());
    state.set_episode_progress(
        "a".into(),
        "shared".into(),
        progress("a", "shared", 60.0, false),
    );
    state.set_episode_progress(
        "b".into(),
        "shared".into(),
        progress("b", "shared", 120.0, true),
    );

    assert_eq!(
        state
            .episode_progress("a", "shared")
            .map(|progress| progress.current_time_seconds),
        Some(60.0),
        "the same episode id on two shows stays isolated by show identity"
    );
    assert_eq!(
        state
            .episode_progress("b", "shared")
            .map(|progress| progress.current_time_seconds),
        Some(120.0)
    );
    assert!(state.has_episode_progress("a", "shared"));
    assert!(state.has_episode_progress("b", "shared"));
    assert!(state.episode_progress("c", "shared").is_none());
    assert!(!state.has_episode_progress("c", "shared"));
}

#[test]
fn filters_completed_progress_and_treats_partial_as_unplayed() {
    let mut state = AudiobookshelfBrowseState::new(library());
    state.append_page(0, 20, 1, vec![show("a", "A")]);
    state.cache_detail(
        "a".into(),
        vec![
            episode("a", "finished"),
            episode("a", "partial"),
            episode("a", "missing"),
        ],
    );
    state.set_episode_progress(
        "a".into(),
        "finished".into(),
        AudiobookshelfProgress {
            library_item_id: "a".into(),
            episode_id: "finished".into(),
            current_time_seconds: 1.0,
            is_finished: true,
        },
    );
    state.set_episode_progress(
        "a".into(),
        "partial".into(),
        AudiobookshelfProgress {
            library_item_id: "a".into(),
            episode_id: "partial".into(),
            current_time_seconds: 1.0,
            is_finished: false,
        },
    );

    assert_eq!(
        state.visible_episodes(AudiobookshelfEpisodeFilter::Played)[0].episode_id,
        "finished"
    );
    assert_eq!(
        state
            .visible_episodes(AudiobookshelfEpisodeFilter::Unplayed)
            .into_iter()
            .map(|episode| episode.episode_id.as_str())
            .collect::<Vec<_>>(),
        ["partial", "missing"]
    );
}

#[test]
fn visible_episodes_are_newest_first_with_undated_last() {
    let mut state = AudiobookshelfBrowseState::new(library());
    state.append_page(0, 20, 2, vec![show("a", "A"), show("b", "B")]);
    state.cache_detail(
        "a".into(),
        vec![
            episode_with_date("a", "old", Some(1_767_225_600)),
            episode_with_date("a", "new", Some(1_786_492_800)),
        ],
    );
    state.cache_detail("b".into(), vec![episode_with_date("b", "undated", None)]);

    assert_eq!(
        state
            .visible_episodes(AudiobookshelfEpisodeFilter::All)
            .into_iter()
            .map(|episode| episode.episode_id.as_str())
            .collect::<Vec<_>>(),
        ["new", "old", "undated"],
        "the flat union sorts newest-first globally, undated episodes last"
    );
}

#[test]
fn display_rows_insert_non_selectable_groups_without_changing_indices() {
    const DAY: u64 = 24 * 60 * 60;
    let now = 30 * DAY;
    // Deliberately interleaved and unsorted: the builder sorts the flat
    // slice newest-first globally before merging consecutive runs, and a
    // group with no episodes produces no heading.
    let episodes = vec![
        episode_with_date("a", "month", Some(now - 30 * DAY)),
        episode_with_date("a", "new", Some(now)),
        episode_with_date("a", "undated", None),
        episode_with_date("a", "recent", Some(now - 2 * DAY)),
    ];

    assert_eq!(
        podcast_display_rows(&episodes, now),
        vec![
            PodcastDisplayRow::Heading(FeedAgeGroup::New),
            PodcastDisplayRow::Entry(1),
            PodcastDisplayRow::Spacer,
            PodcastDisplayRow::Heading(FeedAgeGroup::Recent),
            PodcastDisplayRow::Entry(3),
            PodcastDisplayRow::Spacer,
            PodcastDisplayRow::Heading(FeedAgeGroup::OlderThanMonth),
            PodcastDisplayRow::Entry(0),
            PodcastDisplayRow::Spacer,
            PodcastDisplayRow::Heading(FeedAgeGroup::Unknown),
            PodcastDisplayRow::Entry(2),
        ],
        "undated episodes sort last and group as `Unknown date`; empty groups are omitted"
    );
}

#[test]
fn book_pages_group_by_author_surname_only() {
    let mut state = AudiobookshelfBookBrowseState::new(library());
    state.append_page_books(
        0,
        3,
        vec![
            book("c", "Title C", "Zelda Author"),
            book("a", "Title A", "Alpha Author"),
            book("b", "Title B", "Beta Author"),
        ],
    );
    assert_eq!(
        state
            .books
            .iter()
            .map(|b| b.library_item_id.as_str())
            .collect::<Vec<_>>(),
        ["a", "b", "c"],
        "books group and sort by author surname, not title"
    );
}

#[test]
fn book_catalog_replacement_keeps_published_content_until_commit() {
    let mut state = AudiobookshelfBookBrowseState::new(library());
    state.append_page_books(
        0,
        2,
        vec![
            book("a", "Title A", "Alpha Author"),
            book("b", "Title B", "Zelda Author"),
        ],
    );
    state.selected_id = Some("b".into());

    let request = state.begin_catalog_replacement();
    assert!(state.append_replacement_page(
        request,
        0,
        1,
        vec![book("c", "Title C", "Beta Author")]
    ));
    assert_eq!(
        state.books.len(),
        2,
        "staging does not mutate the published catalog"
    );
    assert_eq!(state.selected_id.as_deref(), Some("b"));
    assert_eq!(state.replacement_needs_page(request), None);

    assert!(state.commit_catalog_replacement(request));
    assert_eq!(
        state
            .books
            .iter()
            .map(|b| b.library_item_id.as_str())
            .collect::<Vec<_>>(),
        ["c"],
        "the completed replacement replaces the published catalog"
    );
    assert_eq!(
        state.selected_id.as_deref(),
        Some("c"),
        "a vanished selection falls back to the first book"
    );
    assert_eq!(
        state.buckets.len(),
        1,
        "surname buckets are rebuilt against the replacement"
    );
    assert_eq!(state.buckets[0].label, "A\u{2013}C");

    // #745: the same published-mark retirement for the book catalog.
    let mut paginating = AudiobookshelfBookBrowseState::new(library());
    paginating.append_page_books(0, 2, vec![book("a", "Title A", "Alpha Author")]);
    paginating.loading_pages.insert(1);
    let request = paginating.begin_catalog_replacement();
    assert!(
        !paginating.loading_pages.contains(&1),
        "the superseded published page mark is retired"
    );
    assert!(paginating.abort_catalog_replacement(request));
    assert_eq!(
        paginating.needs_page(),
        Some(1),
        "the published catalog can still paginate after an aborted refresh"
    );
}

#[test]
fn visible_rows_fall_back_to_audio_files_when_chapters_empty() {
    let mut state = AudiobookshelfBookBrowseState::new(library());
    let id = "book-1";
    state.selected_id = Some(id.into());
    state.detail_cache.insert(
        id.into(),
        (
            Vec::new(),
            vec![
                AudiobookshelfAudioFile {
                    index: 1,
                    ino: "f1".into(),
                    duration: 100.0,
                },
                AudiobookshelfAudioFile {
                    index: 2,
                    ino: "f2".into(),
                    duration: 200.0,
                },
            ],
        ),
    );
    let rows = state.visible_rows(id);
    assert_eq!(rows.len(), 2);
    assert!(matches!(rows[0], BookRow::AudioFile { index: 1, .. }));
}

fn book(id: &str, title: &str, author: &str) -> AudiobookshelfBook {
    AudiobookshelfBook {
        library_item_id: id.into(),
        updated_at_ms: 0,
        added_at_ms: None,
        title: title.into(),
        author_display: Some(author.into()),
        author_sort_key: audiobook_author_sort_key(author),
        cover_path: None,
        duration_seconds: 0.0,
        narrator: None,
        published_year: None,
        genres: Vec::new(),
        description: None,
        series_name: None,
        chapters: Vec::new(),
        audio_files: Vec::new(),
    }
}

fn episode_with_date(
    show: &str,
    id: &str,
    published_at: Option<u64>,
) -> AudiobookshelfDownloadedEpisode {
    AudiobookshelfDownloadedEpisode {
        library_item_id: show.into(),
        episode_id: id.into(),
        title: id.into(),
        description: None,
        published_at,
        duration_seconds: None,
    }
}
