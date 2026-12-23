use super::*;
use mbv_net::mock_http::MockHttp;
use rstest::rstest;

const BOUND: Duration = Duration::from_secs(1);

fn searching_client(body: &str) -> (AudiobookshelfClient, MockHttp) {
    let http = MockHttp::new();
    http.respond(200, body);
    let client = AudiobookshelfClient::new("http://127.0.0.1:1")
        .unwrap()
        .with_test_agent(http.agent());
    (client, http)
}

#[rstest]
#[case::plain_id_and_query(
    "lib-books",
    "dune",
    "GET /api/libraries/lib-books/search?q=dune&limit=5 HTTP/1.1"
)]
#[case::reserved_characters_are_encoded(
    "lib/books",
    "dune & messiah",
    "GET /api/libraries/lib%2Fbooks/search?q=dune%20%26%20messiah&limit=5 HTTP/1.1"
)]
#[case::plus_signs_are_encoded_not_spaces(
    "lib-books",
    "Dune (2024) c++",
    "GET /api/libraries/lib-books/search?q=Dune%20%282024%29%20c%2B%2B&limit=5 HTTP/1.1"
)]
fn search_request_encodes_the_library_id_and_the_query(
    #[case] library_id: &str,
    #[case] query: &str,
    #[case] expected_request: &str,
) {
    let (client, http) = searching_client("{}");

    client
        .search_library_bounded("secret", library_id, query, 5, BOUND)
        .unwrap();

    let captured = http.requests();
    assert_eq!(captured.len(), 1);
    assert!(captured[0].starts_with(expected_request));
}

#[test]
fn search_request_carries_the_bearer_key() {
    let (client, http) = searching_client("{}");

    client
        .search_library_bounded("secret", "lib-books", "dune", 5, BOUND)
        .unwrap();

    assert!(
        http.requests()[0]
            .to_ascii_lowercase()
            .contains("authorization: bearer secret\r\n")
    );
}

#[test]
fn search_maps_a_wrapped_book_hit() {
    let (client, _) = searching_client(
        r#"{"book":[
            {
                "libraryItem": {
                    "id": "book-1",
                    "media": {
                        "duration": 48720.17,
                        "metadata": {"title": "Other Rivers", "authorName": "Peter Hessler"}
                    }
                },
                "matchKey": "title",
                "matchText": "Rivers"
            }
        ]}"#,
    );

    let results = client
        .search_library_bounded("secret", "lib-books", "rivers", 5, BOUND)
        .unwrap();

    assert_eq!(results.books.len(), 1);
    let book = &results.books[0];
    assert_eq!(book.library_item_id, "book-1");
    assert_eq!(book.title, "Other Rivers");
    assert_eq!(book.author_display.as_deref(), Some("Peter Hessler"));
    assert_eq!(book.author_sort_key, "Hessler");
    assert_eq!(
        book.duration_seconds, 48720.17,
        "the hit's library item keeps the book conversion's duration"
    );
    assert!(results.podcasts.is_empty() && results.episodes.is_empty());
}

#[test]
fn search_maps_a_wrapped_podcast_hit() {
    let (client, _) = searching_client(
        r#"{"podcast":[
            {
                "libraryItem": {
                    "id": "show-2",
                    "updatedAt": 1700000000000,
                    "media": {
                        "coverPath": "/api/items/show-2/cover",
                        "numEpisodes": 3,
                        "metadata": {
                            "title": "Second Show",
                            "author": "Jane Doe",
                            "description": "Second show description."
                        }
                    }
                },
                "matchKey": "author"
            }
        ]}"#,
    );

    let results = client
        .search_library_bounded("secret", "lib-podcast", "jane", 5, BOUND)
        .unwrap();

    assert_eq!(results.podcasts.len(), 1);
    let show = &results.podcasts[0];
    assert_eq!(show.library_item_id, "show-2");
    assert_eq!(show.title, "Second Show");
    assert_eq!(show.author.as_deref(), Some("Jane Doe"));
    assert_eq!(show.num_episodes, Some(3));
    assert_eq!(show.cover_path.as_deref(), Some("/api/items/show-2/cover"));
    assert_eq!(
        show.updated_at_ms, 1_700_000_000_000,
        "the hit's library item keeps the show conversion's updatedAt"
    );
    assert!(results.books.is_empty() && results.episodes.is_empty());
}

#[test]
fn search_maps_a_wrapped_episode_hit() {
    let (client, _) = searching_client(
        r#"{"episodes":[
            {
                "libraryItem": {
                    "id": "show-2",
                    "media": {"metadata": {"title": "Second Show"}}
                },
                "episode": {
                    "id": "episode-1",
                    "title": "Downloaded episode",
                    "description": "<p>Episode one description.</p>",
                    "publishedAt": 1704153600000,
                    "duration": 1234.5
                }
            }
        ]}"#,
    );

    let results = client
        .search_library_bounded("secret", "lib-podcast", "episode", 5, BOUND)
        .unwrap();

    assert_eq!(results.episodes.len(), 1);
    let episode = &results.episodes[0];
    assert_eq!(
        episode.library_item_id, "show-2",
        "an episode hit belongs to the podcast library item that wraps it"
    );
    assert_eq!(episode.episode_id, "episode-1");
    assert_eq!(episode.title, "Downloaded episode");
    assert_eq!(
        episode.description.as_deref(),
        Some("Episode one description."),
        "the episode conversion still turns HTML into terminal text"
    );
    assert_eq!(
        episode.published_at,
        Some(1_704_153_600),
        "the episode conversion still normalises milliseconds to unix seconds"
    );
    assert_eq!(episode.duration_seconds, Some(1234.5));
    assert!(results.books.is_empty() && results.podcasts.is_empty());
}

#[test]
fn search_response_without_an_episodes_list_maps_to_no_episodes() {
    let (client, _) = searching_client(r#"{"podcast":[{"libraryItem":{"id":"show-2"}}]}"#);

    let results = client
        .search_library_bounded("secret", "lib-podcast", "show", 5, BOUND)
        .unwrap();

    assert_eq!(results.podcasts.len(), 1, "the hit lists present still map");
    assert!(
        results.episodes.is_empty(),
        "a server that sends no episodes list yields no episode rows"
    );
}

#[test]
fn search_response_wire_defaults_every_absent_hit_list() {
    let response: SearchResponseWire = serde_json::from_str("{}").unwrap();
    assert!(response.book.is_empty());
    assert!(response.podcast.is_empty());
    assert!(response.episodes.is_empty());
}

#[rstest]
#[case::auth_rejected(401, "", AudiobookshelfFailureClass::AuthenticationRejected)]
#[case::server_failure(500, "server details", AudiobookshelfFailureClass::Server)]
#[case::missing_route(404, "missing", AudiobookshelfFailureClass::Protocol)]
#[case::unreadable_body(200, "not-json", AudiobookshelfFailureClass::MalformedResponse)]
fn search_failures_keep_the_crate_taxonomy(
    #[case] status: u16,
    #[case] body: &str,
    #[case] expected: AudiobookshelfFailureClass,
) {
    let http = MockHttp::new();
    http.respond(status, body);
    let client = AudiobookshelfClient::new("http://127.0.0.1:1")
        .unwrap()
        .with_test_agent(http.agent());

    let error = client
        .search_library_bounded("secret", "lib-books", "dune", 5, BOUND)
        .unwrap_err();

    assert_eq!(error.class, expected);
}

#[test]
fn search_past_the_bound_is_unavailable() {
    let http = MockHttp::new();
    http.stall(Duration::from_secs(3600));
    let client = AudiobookshelfClient::new("http://127.0.0.1:1")
        .unwrap()
        .with_test_agent(http.agent());

    let error = client
        .search_library_bounded("secret", "lib-books", "dune", 5, Duration::from_millis(20))
        .unwrap_err();

    assert_eq!(error.class, AudiobookshelfFailureClass::Unavailable);
}
