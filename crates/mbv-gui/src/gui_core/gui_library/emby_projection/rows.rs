//! The plain Emby-library list's row shape (row 8.1): one row of the plain
//! list, of the Favourites list, and of the feed-group lists — the TUI browse
//! row's primary label and kind, the mode's own subtitle, the item's facts for
//! the Fact columns, its description, its rail letter, its row art, and the
//! shared play state. A split of `emby_projection`'s responsibility, not a
//! second rule: the projection's vocabulary, its modes, and its item lookup
//! live one level up.

use std::collections::HashMap;

use mbv_emby_model::{EmbyItem, TICKS_PER_SECOND};
use mbv_ui_model::media_list::MediaSemanticState;
use mbv_ui_model::ui_util::clean_overview;
use mbv_ui_model::ui_util::fmt_duration_short;

use super::super::artwork::{emby_media_kind, emby_row_source, row_art};
use super::super::list_layout::GuiListLayout;
use super::{GuiEmbyRow, GuiEmbyRowKind};
use mbv_client_core::App;

/// One row of the plain list (row 8.1): the TUI browse row's primary label, the
/// item's own facts for the Fact columns, with no subtitle — the plain list's
/// rail replaces the TUI's letter-range pill row.
pub(in crate::gui_core::gui_library) fn plain_row(
    app: &App,
    layout: Option<GuiListLayout>,
    item: &EmbyItem,
    sort_letter: Option<char>,
) -> GuiEmbyRow {
    emby_row(app, layout, item, None, sort_letter)
}

/// One row of the Favourites list (emby-favourites design D6): the plain
/// list's row shape, with no rail letter — the Favourites view paints no
/// letter heading and no rail.
pub(in crate::gui_core::gui_library) fn favourites_row(
    app: &App,
    layout: Option<GuiListLayout>,
    item: &EmbyItem,
) -> GuiEmbyRow {
    plain_row(app, layout, item, None)
}

/// One row of the feed-group lists (row 8.1): the TUI row's primary label,
/// with the programme (root folder) the item sits in on `subtitle` — the user
/// rule of 2026-12-30, so a flat All row names the programme it belongs to —
/// and the production year filling the Date column.
pub(super) fn feed_row(
    app: &App,
    layout: Option<GuiListLayout>,
    item: &EmbyItem,
    programme: Option<String>,
    sort_letter: Option<char>,
) -> GuiEmbyRow {
    emby_row(app, layout, item, programme, sort_letter)
}

/// One row of the active list (row 8.1): the TUI row's primary label and
/// kind, the mode's own subtitle, the item's facts for the Fact columns, its
/// description, its rail letter, the row art its item's Hero artwork policy
/// declares (gui-delineated-rows design D5), read from the cache alone, and the
/// shared play state the one Emby derivation gives the item.
fn emby_row(
    app: &App,
    layout: Option<GuiListLayout>,
    item: &EmbyItem,
    subtitle: Option<String>,
    sort_letter: Option<char>,
) -> GuiEmbyRow {
    GuiEmbyRow {
        id: item.id.clone(),
        title: row_title(item),
        subtitle,
        year: row_year(item),
        runtime: row_runtime(item),
        genre: row_genre(item),
        description: row_description(item),
        sort_letter,
        kind: row_kind(item),
        art: row_art(app, layout, emby_row_source(item).as_ref()),
        media: emby_media_kind(item),
        state: MediaSemanticState::from_emby(item),
    }
}

/// The row's production year (design D8): the Year column's fact on a plain
/// Emby list and its Favourites, and the Date column's in the feed-group mode,
/// as the TUI's feed-group rows paint it. `None` when the item carries no year.
fn row_year(item: &EmbyItem) -> Option<String> {
    (item.production_year > 0).then(|| item.production_year.to_string())
}

/// The row's runtime in the list's short form (design D8): the row's Runtime
/// column. `None` when the item carries no runtime.
fn row_runtime(item: &EmbyItem) -> Option<String> {
    (item.runtime_ticks > 0).then(|| fmt_duration_short(item.runtime_ticks / TICKS_PER_SECOND))
}

/// The row's genres joined with `/` (design D8), the convention the item's
/// other genre lists follow. `None` when the item carries no non-empty genre.
fn row_genre(item: &EmbyItem) -> Option<String> {
    let genres = item
        .genres
        .iter()
        .filter(|genre| !genre.is_empty())
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join("/");
    (!genres.is_empty()).then_some(genres)
}

/// The row's description line (design D8): the item's overview, cleaned by the
/// one shared cleaner, `None` when it cleans to nothing.
fn row_description(item: &EmbyItem) -> Option<String> {
    let overview = clean_overview(&item.overview);
    (!overview.is_empty()).then_some(overview)
}

/// The programme (root folder) an item sits in (row 8.1): the root listing's
/// folder whose id is the item's containing item's id. `None` for a loose
/// root video — whose containing item is the library itself — and for an
/// item whose folder the listing does not hold. `programmes` is the id-to-
/// name map the projection built once, so the lookup is one probe.
pub(super) fn programme_of(item: &EmbyItem, programmes: &HashMap<&str, &str>) -> Option<String> {
    programmes
        .get(item.parent_id.as_str())
        .copied()
        .map(str::to_string)
}

/// The TUI browse row's primary label (`row_for`, `crates/mbv-components/
/// src/emby_library_content.rs`): a root folder's item-count decorations,
/// else the item's display name.
fn row_title(item: &EmbyItem) -> String {
    if item.is_folder && item.item_type == "Folder" && item.total_count > 0 {
        format!("{} · {} items", item.display_name(), item.total_count)
    } else if item.is_folder && item.unplayed_item_count > 0 && item.item_type != "Series" {
        format!("{} [{}]", item.display_name(), item.unplayed_item_count)
    } else {
        item.display_name()
    }
}

/// The row's kind (row 8.1): a folder or a boxset is the container the
/// folder-play rule expands. The Favourites list's collections group is the
/// same rule (emby-favourites design D6).
pub(in crate::gui_core::gui_library) fn row_kind(item: &EmbyItem) -> GuiEmbyRowKind {
    if item.is_folder || item.item_type == "BoxSet" {
        GuiEmbyRowKind::Collection
    } else {
        GuiEmbyRowKind::Media
    }
}
