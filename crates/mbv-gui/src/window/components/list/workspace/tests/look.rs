//! The heights a Workspace look paints its rows at (change
//! `shows-hero-season-sections` design D6): a `Seasons` body's leaf is the
//! detailed episode row — the title line plus its description cut to two lines
//! — and every other role keeps the level's pitch. The paint itself is the
//! stylesheet's work, so no test opens a window or sleeps.

use super::*;

use crate::window::components::list::workspace::heights::workspace_heights;

/// A description's two lines, in logical pixels: the row's 12 px description at
/// the app's 1.5 leading.
const DESCRIPTION_PX: f32 = 2.0 * 12.0 * 1.5;

/// Contract (change `shows-hero-season-sections` design D6): the `Seasons` look
/// gives its leaf rows the detailed height — the title line plus a two-line
/// description — and moves no other role, so a Music track list keeps the
/// plain 38 px row.
#[test]
fn the_seasons_look_gives_only_its_leaf_the_detailed_height() {
    let tracklist = workspace_heights(WorkspaceLook::Tracklist);
    let seasons = workspace_heights(WorkspaceLook::Seasons);

    assert_eq!(
        seasons.leaf,
        tracklist.leaf + DESCRIPTION_PX,
        "the Seasons look's leaf is not the detailed row's height"
    );
    assert_eq!(
        (
            seasons.root,
            seasons.branch,
            seasons.heading,
            seasons.spacer,
            seasons.field
        ),
        (
            tracklist.root,
            tracklist.branch,
            tracklist.heading,
            tracklist.spacer,
            tracklist.field
        ),
        "the Seasons look moved a role that paints no detailed row"
    );
}
