use super::{duration_secs, parse_atom_entries, parse_feed_title, parse_rss_entries};
use mbv_queue::FeedKind;
use rstest::rstest;

#[test]
fn rss_entry_with_enclosure_guid_and_duration() {
    let item = r#"<item>
            <guid>ep-42</guid>
            <title>Episode 42</title>
            <link>https://example.test/ep-42</link>
            <enclosure url="https://example.test/ep-42.mp3" type="audio/mpeg" length="12345"/>
            <itunes:duration>01:02:03</itunes:duration>
            <pubDate>Sat, 09 Aug 2026 12:00:00 +0000</pubDate>
        </item>"#;
    let entries = parse_rss_entries(
        &format!("<channel>{item}</channel>"),
        FeedKind::Audio,
        "https://example.test/feed",
    );
    assert_eq!(entries.len(), 1);
    let e = &entries[0];
    assert_eq!(e.guid, "ep-42");
    assert_eq!(e.title, "Episode 42");
    assert_eq!(
        e.enclosure_url.as_deref(),
        Some("https://example.test/ep-42.mp3")
    );
    assert_eq!(e.mime_type.as_deref(), Some("audio/mpeg"));
    assert_eq!(e.duration_ticks, Some((3723) * 10_000_000));
    assert_eq!(e.pub_date_secs, Some(1_786_276_800));
}

#[test]
fn malformed_duration_yields_none_without_failing_the_feed() {
    let item = r#"<item>
            <guid>g1</guid>
            <title>Bad duration</title>
            <enclosure url="https://example.test/a.mp4" type="video/mp4"/>
            <itunes:duration>not-a-duration</itunes:duration>
        </item>
        <item>
            <guid>g2</guid>
            <title>Good entry after bad</title>
            <enclosure url="https://example.test/b.mp4" type="video/mp4"/>
        </item>"#;
    let entries = parse_rss_entries(
        &format!("<channel>{item}</channel>"),
        FeedKind::Video,
        "https://example.test/feed",
    );
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].duration_ticks, None);
    assert_eq!(entries[1].guid, "g2");
}

#[test]
fn atom_entry_with_enclosure_and_published() {
    let entry = r#"<entry>
            <id>tag:example.test,2026:ep7</id>
            <title>Atom Episode</title>
            <link rel="alternate" href="https://example.test/ep7"/>
            <link rel="enclosure" href="https://example.test/ep7.m4a" type="audio/mp4"/>
            <published>2026-08-09T12:00:00Z</published>
            <updated>2026-08-09T13:00:00Z</updated>
        </entry>"#;
    let entries = parse_atom_entries(
        &format!("<feed>{entry}</feed>"),
        FeedKind::Audio,
        "https://example.test/feed",
    );
    assert_eq!(entries.len(), 1);
    let e = &entries[0];
    assert_eq!(e.guid, "tag:example.test,2026:ep7");
    assert_eq!(
        e.enclosure_url.as_deref(),
        Some("https://example.test/ep7.m4a")
    );
    assert_eq!(e.mime_type.as_deref(), Some("audio/mp4"));
    assert_eq!(e.link.as_deref(), Some("https://example.test/ep7"));
    // `published` wins over `updated`.
    assert_eq!(e.pub_date_secs, Some(1_786_276_800));
}

#[test]
fn entries_without_any_source_are_skipped() {
    let item = r"<item><title>No source at all</title></item>";
    let entries = parse_rss_entries(
        &format!("<channel>{item}</channel>"),
        FeedKind::Video,
        "https://example.test/feed",
    );
    assert_eq!(entries, [] as [mbv_queue::FeedEntry; 0]);
}

/// Contract (change `per-source-settings-pages`, design D11): the feed's title
/// is the document's own — the RSS `channel`'s or the Atom feed's — not the
/// first entry's, so an add that holds no name takes the title a reader sees
/// for the whole feed.
#[rstest]
#[case::rss(
    "<channel><title>The Whole Feed</title><item><title>Episode 1</title></item></channel>"
)]
#[case::atom("<feed><title>The Whole Feed</title><entry><title>Episode 1</title></entry></feed>")]
fn the_feed_title_is_the_documents_own(#[case] body: &str) {
    assert_eq!(parse_feed_title(body), "The Whole Feed");
}

#[test]
fn a_feed_without_a_title_yields_none() {
    assert_eq!(parse_feed_title("<channel><item/></channel>"), "");
}

#[test]
fn duration_formats_parse_and_garbage_does_not() {
    assert_eq!(duration_secs("3723"), Some(3723));
    assert_eq!(duration_secs("62:03"), Some(62 * 60 + 3));
    assert_eq!(duration_secs("01:02:03"), Some(3723));
    assert_eq!(duration_secs("1:2:3"), Some(3723));
    assert_eq!(duration_secs("01:99:00"), None);
    assert_eq!(duration_secs("abc"), None);
    assert_eq!(duration_secs("1:2:3:4"), None);
}

#[test]
fn rss_entries_inherit_channel_cover_and_prefer_item_image() {
    let body = r#"<channel>
        <title>Podcast</title>
        <image><url>https://example.test/channel-fallback.jpg</url></image>
        <itunes:image href="https://example.test/channel-cover.jpg?ts=1"/>
        <item>
            <guid>ep-1</guid>
            <title>Inherits Channel</title>
            <enclosure url="https://example.test/ep1.mp3" type="audio/mpeg"/>
        </item>
        <item>
            <guid>ep-2</guid>
            <title>Own Thumb</title>
            <enclosure url="https://example.test/ep2.mp3" type="audio/mpeg"/>
            <media:thumbnail url="https://example.test/ep2-thumb.jpg"/>
        </item>
    </channel>"#;
    let entries = parse_rss_entries(body, FeedKind::Audio, "https://example.test/feed");
    assert_eq!(entries.len(), 2);
    assert_eq!(
        entries[0].image_url.as_deref(),
        Some("https://example.test/channel-cover.jpg?ts=1")
    );
    assert_eq!(
        entries[1].image_url.as_deref(),
        Some("https://example.test/ep2-thumb.jpg")
    );
}

#[test]
fn atom_entries_read_media_thumbnail_and_fall_back_to_feed_logo() {
    let body = r#"<feed>
        <title>Channel</title>
        <logo>https://example.test/logo.png</logo>
        <entry>
            <id>yt:video:abc</id>
            <title>Video With Thumb</title>
            <link rel="alternate" href="https://www.youtube.com/watch?v=abc"/>
            <media:group>
                <media:thumbnail url="https://i1.ytimg.com/vi/abc/hqdefault.jpg" width="480" height="360"/>
            </media:group>
        </entry>
        <entry>
            <id>yt:video:def</id>
            <title>Video Without Thumb</title>
            <link rel="alternate" href="https://www.youtube.com/watch?v=def"/>
        </entry>
    </feed>"#;
    let entries = parse_atom_entries(body, FeedKind::Video, "https://example.test/videos.xml");
    assert_eq!(entries.len(), 2);
    assert_eq!(
        entries[0].image_url.as_deref(),
        Some("https://i1.ytimg.com/vi/abc/hqdefault.jpg")
    );
    assert_eq!(
        entries[1].image_url.as_deref(),
        Some("https://example.test/logo.png")
    );
}
