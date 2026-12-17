//! The mounted Workspace table (change `gui-component-architecture` D11, task
//! 13.32; `gui-drag-and-drop`): the painted table over a laid-out headless
//! document — the acts a press or a drag sends, the rows a look paints, and the
//! sections an album header opens. The parent module carries the fixtures and
//! the tests that read a frame without a document.

use super::*;

/// Contract (`gui-drag-and-drop`, "A Library or Workspace row that offers
/// Enqueue can be dragged", scenario "A Workspace track row is dragged"): a
/// plain primary press on a track row arms the window's drag, carrying that
/// row.
#[test]
fn a_track_row_arms_a_drag() {
    let mut table = painted_table(body(), WorkspaceLook::Table);
    let (x, y) = table.centre("[data-list-row=\"leaf\"]", 0);

    table.press(x, y);
    table.settle();

    assert!(
        table.session.armed() && table.gesture.armed(),
        "the press arms the window's one drag, and its gesture with it"
    );
    assert_eq!(
        table.session.carried(),
        Some(vec![GuiRowKey::new(TRACK)]),
        "the drag carries the pressed track row"
    );
}

/// Contract (design D3, `gui-drag-and-drop` "A row with no Enqueue does not
/// drag"): neither heading painter arms a drag — the base's label line, and the
/// album header the shared host hands to the level (change
/// `artist-page-album-sections` design D6).
#[test]
fn a_heading_row_arms_none() {
    let mut label = painted_table(body(), WorkspaceLook::Table);
    let (x, y) = label.centre("[data-list-row=\"heading\"]", 0);

    label.press(x, y);
    label.settle();

    assert_no_drag(&label, "a heading row arms no drag");

    let mut header = painted_table(
        tracklist_body(&[(ALBUM, Some("2013"))]),
        WorkspaceLook::Tracklist,
    );
    let (x, y) = header.centre("[data-list-row=\"heading\"]", 0);

    header.press(x, y);
    header.settle();

    assert_no_drag(&header, "an album header arms no drag");
}

/// Contract (change `artist-page-album-sections` design D4, D6): a press on an
/// album header opens or closes its section through the window's list state, and
/// sends no list act — a press closes the header the first frame opened, while
/// the state still holds no section.
#[test]
fn a_press_on_an_album_header_toggles_its_section_and_sends_no_act() {
    let mut table = painted_table(
        tracklist_body(&[(ALBUM, Some("2013"))]),
        WorkspaceLook::Tracklist,
    );
    let header = table.centre("[data-list-row=\"heading\"]", 0);

    table.click(header);
    table.settle();

    assert_eq!(
        table.sections.state(&list_id()).sections,
        Some(None),
        "the press did not close the section the first frame opened"
    );
    let sent = table.sent.borrow();
    assert!(
        !sent
            .iter()
            .any(|intent| names_the_row(intent, &GuiRowKey::new(ALBUM))),
        "the header sent the core an act about its row: {:?}",
        *sent
    );
}

/// Contract (change `artist-page-album-sections` design D4): a press on a closed
/// album header opens its section.
#[test]
fn a_press_on_a_closed_album_header_opens_its_section() {
    let mut table = painted_table(
        tracklist_body(&[(ALBUM, Some("2013")), (NEXT_ALBUM, None)]),
        WorkspaceLook::Tracklist,
    );
    let header = table.centre("[data-list-row=\"heading\"]", 1);

    table.click(header);
    table.settle();

    assert_eq!(
        table.sections.state(&list_id()).sections,
        Some(Some(GuiRowKey::new(NEXT_ALBUM))),
        "the press did not open the pressed section"
    );
}

/// Contract (change `artist-page-album-sections` design D1, D6): an album header
/// paints its title in the swatch colour of its position among the body's album
/// headings, so two adjacent headers are told apart.
#[test]
fn an_album_header_paints_the_swatch_of_its_position() {
    let table = painted_table(
        tracklist_body(&[(ALBUM, Some("2013")), (NEXT_ALBUM, None)]),
        WorkspaceLook::Tracklist,
    );

    let titles = values(&table, "[data-list-heading]", "style");

    assert_eq!(
        titles.len(),
        2,
        "the body paints one title per album header"
    );
    assert!(
        titles[0].contains(&format!("color: {}", swatch_var(0))),
        "the first header paints no first swatch: {}",
        titles[0]
    );
    assert!(
        titles[1].contains(&format!("color: {}", swatch_var(1))),
        "the second header paints no second swatch: {}",
        titles[1]
    );
}

/// Contract (design D3, `gui-drag-and-drop` "A row with no Enqueue does not
/// drag"): an Audiobooks chapter row offers Play alone, so a press on it arms
/// no drag.
#[test]
fn an_audiobooks_chapter_row_that_offers_no_enqueue_arms_none() {
    let mut table = painted_table(body(), WorkspaceLook::Table);
    let (x, y) = table.centre("[data-list-row=\"leaf\"]", 1);

    table.press(x, y);
    table.settle();

    assert_no_drag(&table, "a row that offers no Enqueue arms no drag");
}

/// Contract (change `artist-page-album-sections` design D2): the Tracklist look
/// names no columns over its rows, while the Table look still paints them.
#[rstest]
#[case::tracklist(WorkspaceLook::Tracklist, 0)]
#[case::table(WorkspaceLook::Table, 1)]
fn the_tracklist_look_paints_no_column_header_row(
    #[case] look: WorkspaceLook,
    #[case] columns: usize,
) {
    let table = painted_table(tracklist_body(&[(ALBUM, Some("2013"))]), look);

    assert_eq!(
        table.all("[data-workspace-columns]").len(),
        columns,
        "the {look:?} look painted the wrong column header rows"
    );
}

/// Contract (change `artist-page-album-sections` design D2): the playing mark in
/// the number cell alone names a playing row of the Tracklist look, whose title
/// is the bold sand every sectioned row's title is, while a Table row keeps its
/// emphasised title.
#[rstest]
#[case::tracklist(WorkspaceLook::Tracklist, "#DABC7F".to_owned(), 600.0)]
#[case::table(WorkspaceLook::Table, canvas_var("heading"), 600.0)]
fn a_tracklist_playing_row_paints_the_playing_mark_and_the_section_title_look(
    #[case] look: WorkspaceLook,
    #[case] tone: String,
    #[case] weight: f32,
) {
    let table = painted_table(playing_body(), look);

    assert_eq!(
        table
            .all("[data-list-playing] [data-list-number] .playing-bars")
            .len(),
        1,
        "the playing row paints no playing mark in its number cell"
    );
    let titles = values(&table, "[data-list-title]", "style");
    assert_eq!(titles.len(), 1, "the body paints one title");
    assert!(
        titles[0].contains(&format!("color: {tone};")),
        "the playing row's title paints no {tone} tone: {}",
        titles[0]
    );
    assert!(
        titles[0].contains(&format!("font-weight: {weight};")),
        "the playing row's title paints no {weight} weight: {}",
        titles[0]
    );
}
