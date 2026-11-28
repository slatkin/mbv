//! The player panel's top block (`replace-tauri-with-blitz` task 5.2, the
//! port of `QueuePlaybackPanel`'s artwork, title, and transport parts): the
//! expanded canvas artboard's stage with its overlays, the title block with
//! its media-kind icon, and the no-image column. The canvas, not the TUI
//! band, is the reference; the paint uses the theme's roles and chrome fills
//! through `--mbv-<name>` properties only (design D7), but for the two
//! media-kind icons: their accent sand is a fixed paint no role names.
//!
//! The stage is the block's topmost content: the panel paints no header row
//! above it (`move-playback-header-into-queue-footer` D6), so the column's top
//! edge under the window's global header is the stage itself. The playback
//! target's chooser and the collapse control live in the Queue footer's band
//! with their regions (`queue_footer.rs`); this block reports neither. The
//! canvas paints no queue-fold control here (`main` audit 4); `q` stays a
//! chord and the folded line owns the expand control.
//!
//! The stage, its two overlay layers, and the control row are this module's
//! second file, `queue_playback_panel/art_stage.rs` (`gui-art-player-overlay`
//! design D1, D8): the stage is the visual slot's wrapper, the media box owns
//! the clip, the top layer holds the track chips and the episode badge, and
//! the bottom layer holds the solid scrim and the control row.
//!
//! The scrubber — the track, the played fill, the thumb, and the time tip —
//! is this module's third file, `queue_playback_panel/scrubber.rs` (task
//! 5.3; `gui-queue-panel-redesign` design D4): the component paints it as
//! the control rows' seek row.
//!
//! Every press of the block sends its own act (design D8, task 10.5): the
//! transport controls and the seekbar name the target they painted and the
//! core runs the per-target handling, so no point is resolved for them. The
//! panel reports no region; the stage's mounted event is kept for the control
//! row's scale alone. A right press sends the context act, and the window keeps
//! the press point in its menu anchor, so the player menu opens at the pointer
//! as it did through the hit map.

use dioxus_native::prelude::*;

use mbv_client_core::NowPlayingMediaKind;

use crate::art::GuiArtRef;
use crate::bridge::frame::overlay::GuiOverlayFrame;
use crate::bridge::intent::{GuiPointerAct, GuiPointerGesture};
use crate::bridge::layout::{QueuePlaybackTargetId, RegionTarget};
use crate::window::channel::CoreLink;
use crate::window::components::popup::PopupPlacement;
use crate::window::components::popup::menu::entry::{MenuEntry, MenuFlag, MenuMark};
use crate::window::components::popup::menu::{Menu, MenuLook};
use crate::window::icons::{EighthNotes, MonitorPlay};
use crate::window::input::f32_from_f64;
use crate::window::layout::LayoutEpoch;
use crate::window::menu_anchor::MenuAnchor;
use crate::window::playhead::Playhead;
use crate::window::sections::Sections;
use crate::window::theme::{EfToken, ef_var};
use crate::window::truncate::{TextStyle, Truncate};

mod art_stage;
mod scrubber;

use art_stage::{ArtStage, ChipsAndBadge, ControlRow, ControlRowHandles, player_scale};

/// The title block's media-kind icon size, in CSS pixels (user request
/// 2026-11-20): a large glyph against the block's 18 px title.
const KIND_ICON_SIZE: u16 = 28;
/// The media-kind icon's colour: the panel accent's sand, the user's named
/// hex for both kind icons (2026-11-20). No theme role names it.
const KIND_ICON_COLOR: &str = "#DABC7F";

/// The title block's leading icon (user request 2026-11-20): the eighth-notes
/// pair for audio, the playing monitor for video, both in the accent sand.
fn kind_icon(kind: NowPlayingMediaKind) -> Element {
    let audio = kind == NowPlayingMediaKind::Audio;
    rsx! {
        if audio {
            EighthNotes {
                size: KIND_ICON_SIZE,
                color: KIND_ICON_COLOR.to_owned(),
            }
        } else {
            MonitorPlay {
                size: KIND_ICON_SIZE,
                color: KIND_ICON_COLOR.to_owned(),
            }
        }
    }
}

/// The press one transport control sends (design D8, task 10.4): the control
/// names the target it painted and the core runs the per-target handling the
/// hit map reaches today. A tree with no link — a headless test paints none —
/// sends nothing, as the scrubber's drag sends no seek without one.
fn press_act(link: Option<CoreLink>, target: RegionTarget) -> Option<Callback<()>> {
    let link = link?;
    Some(Callback::new(move |()| {
        link.pointer_act(GuiPointerAct {
            target,
            gesture: GuiPointerGesture::Press,
        });
    }))
}

/// The artwork the stage paints: `Some` for the two states that carry a media
/// box, `None` for the states that paint the no-image column (design D6).
fn stage_art(art: Option<&GuiArtRef>) -> Option<GuiArtRef> {
    match art {
        Some(art @ (GuiArtRef::Image { .. } | GuiArtRef::Loading)) => Some(art.clone()),
        Some(GuiArtRef::Placeholder { .. }) | None => None,
    }
}

/// The control row's scale (`gui-art-player-overlay` design D3, D4): the
/// stage's measured height through [`player_scale`], re-read on the stage's
/// mount and on every layout move, written only when the value moves. The
/// panel keeps the stage's mounted event for this measure alone, as
/// `track_width` measures the box it sizes.
fn track_stage_scale(mounted: Signal<Option<Event<MountedData>>>, mut scale: Signal<f32>) {
    let epoch = consume_context::<LayoutEpoch>();
    use_effect(move || {
        // Reading the epoch re-measures the stage on every layout move.
        let _epoch = epoch.0.cloned();
        let mounted = mounted.cloned();
        spawn(async move {
            let Some(mounted) = mounted else {
                return;
            };
            let Ok(rect) = mounted.get_client_rect().await else {
                return;
            };
            // A stage with no laid-out height carries no aspect to measure: the
            // art has not decoded yet, or its load failed and the media box is
            // empty. The last scale stands then, so the controls do not
            // collapse into a box that is not there. The formula itself has no
            // floor (design D3).
            let stage_height = f32_from_f64(rect.height());
            if stage_height <= 0.0 {
                return;
            }
            let measured = player_scale(stage_height);
            if scale.peek().total_cmp(&measured).is_ne() {
                scale.set(measured);
            }
        });
    });
}

/// The player panel's top block (task 5.2). The block reads the `playback`
/// and `overlay` sections and the playhead's anchor (the paused fact), and the
/// layout epoch — the `ResizeObserver` the former effect watched (D9) —
/// re-measures the stage on every layout change.
#[component]
pub fn QueuePlaybackPanel() -> Element {
    let sections = consume_context::<Sections>();
    let playhead = consume_context::<Playhead>();
    // The window's link, the edge a press leaves through (design D8). A tree
    // without one sends no act.
    let link = try_consume_context::<CoreLink>();
    // The window's pointer anchor: a right press keeps its point there for the
    // menu's card, because the context act carries no point (design D8).
    let anchor = try_consume_context::<MenuAnchor>();

    // The control row's scale (design D3): layout, not interaction state. The
    // panel measures the stage and writes it; the stage paints it as
    // `--player-scale`, so the rows take at most a third of the art. Its
    // measure needs the stage's own mounted event, kept here.
    let stage_scale: Signal<f32> = use_signal(|| 1.0);
    let stage_handle: Signal<Option<Event<MountedData>>> = use_signal(|| None);
    track_stage_scale(stage_handle, stage_scale);

    let playback = sections.playback.cloned();
    // Whether the transport is paused: the playhead anchor's fact (design
    // D5). `true` while no anchor holds — the idle transport paints a play
    // control.
    let paused = playhead.anchor.cloned().is_none_or(|anchor| anchor.paused);
    let title = playback.now_playing_title.as_ref();
    let stage = stage_art(playback.artwork.as_ref());
    // The block paints no control row when neither a title block nor a
    // startable transport paints.
    let controls_paint = title.is_some() || playback.controls.can_start;
    // The stage's mounted event, kept for the control row's scale alone: the
    // block reports no region, so the stage sends no mark.
    let mut stage_handle = stage_handle;
    let stage_mounted = EventHandler::new(move |event: Event<MountedData>| {
        stage_handle.set(Some(event));
    });
    let rows = if controls_paint {
        ControlRowHandles {
            play_pause: press_act(
                link.clone(),
                RegionTarget::QueuePlayback(QueuePlaybackTargetId::PlayPause),
            ),
            previous: press_act(
                link.clone(),
                RegionTarget::QueuePlayback(QueuePlaybackTargetId::Previous),
            ),
            seek_back: press_act(
                link.clone(),
                RegionTarget::QueuePlayback(QueuePlaybackTargetId::SeekBack),
            ),
            seek_forward: press_act(
                link.clone(),
                RegionTarget::QueuePlayback(QueuePlaybackTargetId::SeekForward),
            ),
            next: press_act(
                link.clone(),
                RegionTarget::QueuePlayback(QueuePlaybackTargetId::Next),
            ),
        }
    } else {
        ControlRowHandles::default()
    };
    // The two arrangements (design D6): the stage for a media box, and the
    // no-image column — the chips-and-badge line, then the control row —
    // for `Placeholder` and `None`. The no-image column carries no stage, so
    // no auto-hide attribute applies there (design D2).
    let art_section = if let Some(art) = stage {
        rsx! {
            ArtStage {
                art,
                episode_badge: playback.episode_badge.clone(),
                chips: playback.track_chips.clone(),
                overlay: sections.overlay.cloned(),
                paused,
                availability: playback.availability,
                auto_hide: playback.controls.auto_hide,
                scale: stage_scale(),
                stage_mounted,
                rows,
            }
        }
    } else {
        rsx! {
            div {
                class: "flex flex-col",
                style: "padding: 10px 0 0;",
                div {
                    style: "padding: 0 16px;",
                    ChipsAndBadge {
                        chips: playback.track_chips.clone(),
                        overlay: sections.overlay.cloned(),
                        episode_badge: playback.episode_badge.clone(),
                    }
                }
                ControlRow {
                    paused,
                    availability: playback.availability,
                    rows,
                }
            }
        }
    };

    // The open player menu (gui-player-overlay-menu): the core's cursor, the
    // right press's window anchor, and the entry the playback section's
    // checked fact marks. The card paints in a fixed wrapper at the window's
    // origin, as the Library's right-click menu does, so the anchor addresses
    // the window, not the panel's own box. The context act carries no point,
    // so the window's anchor is the press point the card paints at; the
    // frame's own point stands while no anchor holds (a tree that opens the
    // menu without a pointer). The entries send their own acts (design D8), so
    // the panel reports no overlay region.
    let player_menu = match sections.overlay.cloned().as_ref() {
        Some(GuiOverlayFrame::PlayerMenu { cursor, x, y }) => {
            let point = anchor.and_then(|anchor| anchor.point());
            let (x, y) = point.map_or((*x, *y), |point| (point.x, point.y));
            Some((*cursor, x, y))
        }
        _ => None,
    };

    rsx! {
        // The player panel block on the canvas's backdrop: the stage or the
        // no-image column, then the title and parent line
        // (`align-gui-with-design-canvas` U3; `Main.dc.html` is the
        // reference). The canvas paints no outer pad and no gutter between
        // these blocks: the stage is full-bleed at the column's top edge
        // (D6), and the title carries its own 16 px insets.
        // The no-image column and the stopped state paint their rows at full
        // size (design D6, D7): the panel's own `--player-scale` is 1.0, and
        // only the stage's bottom layer overrides it with the measured value.
        div {
            class: "flex flex-col",
            style: "--player-scale: 1;",
            // The block's right press (design D8): the context act names the
            // visual slot, and the window keeps the press point in its anchor
            // for the menu's card. The root's own handler only turns the
            // browser menu off, so the press still reaches it.
            oncontextmenu: move |event: MouseEvent| {
                event.prevent_default();
                let Some(link) = link.clone() else {
                    return;
                };
                let coordinates = event.client_coordinates();
                if let Some(anchor) = anchor {
                    anchor.open(f32_from_f64(coordinates.x), f32_from_f64(coordinates.y));
                }
                link.pointer_act(GuiPointerAct {
                    target: RegionTarget::QueuePlayback(QueuePlaybackTargetId::VisualSlot),
                    gesture: GuiPointerGesture::Context,
                });
            },
            if let Some(title) = title {
                {art_section}
                // The title block of the canvas's layering (design D2): the
                // panel fill, its 9/20/11 insets (user request 2026-11-24,
                // tightened from the canvas's 16/20/18 so the block sits
                // shorter), the rule that separates it
                // from the queue header, the title in the mono face's 18 px/700
                // (user request 2026-11-24: no longer uppercased), and the parent
                // line under it in the mono face's 14 px/400 (user request
                // 2026-11-24). The canvas draws the parent line as an `<a href="#">`,
                // but the GUI presents no surface to go to: the static line
                // carries no region and the press is a no-op. The block's
                // leading edge carries the item's media-kind icon (user request
                // 2026-11-20): the eighth-notes pair for audio, the playing
                // monitor for video, both in the accent sand.
                div {
                    class: "flex items-center",
                    style: format!(
                        "padding: 9px 20px 11px; gap: 10px; background: {}; border-bottom: 1px solid {};",
                        ef_var(EfToken::Bg0),
                        ef_var(EfToken::Bg3)
                    ),
                    {kind_icon(playback.now_playing_media)}
                    div {
                        class: "flex min-w-0 flex-1 flex-col",
                        style: "gap: 0;",
                        // The title wraps rather than truncating (user request
                        // 2026-11-24): the block is one row of the column, so a
                        // long name takes the lines it needs, and a long token
                        // breaks rather than overflowing the column. The size
                        // is one step under the Hero's series-level heading
                        // (user request 2026-11-27): the Hero paints an item's
                        // name at 16 px (its episode step), so the same title
                        // here reads the same size.
                        span {
                            "data-now-playing-title": "",
                            style: format!(
                                "font-family: var(--font-mono); font-size: 16px; font-weight: 700; line-height: 1.15; letter-spacing: 0.06em; overflow-wrap: break-word; color: {};",
                                ef_var(EfToken::Fg)
                            ),
                            "{title}"
                        }
                        if let Some(parent_line) = playback.parent_line.as_ref() {
                            Truncate {
                                text: parent_line.clone(),
                                css: format!(
                                    "font-family: var(--font-mono); font-size: 14px; font-weight: 400; line-height: 1.35; color: {};",
                                    ef_var(EfToken::Red)
                                ),
                                style: TextStyle::mono(14.0, 400.0),
                            }
                        }
                    }
                }
            } else if playback.controls.can_start {
                // The stopped state (design D7): the control row alone,
                // with no stage, no chips line, and no title. The scrubber
                // paints its empty track, because the playhead predicts no
                // progress.
                ControlRow {
                    paused,
                    availability: playback.availability,
                    rows,
                }
            }
            if let Some((cursor, x, y)) = player_menu {
                {
                    let placement = PopupPlacement {
                        top: Some(format!("{y}px")),
                        left: Some(format!("{x}px")),
                        ..PopupPlacement::default()
                    };
                    let entries = vec![MenuEntry {
                        label: "Auto-hide controls".to_owned(),
                        shortcut: Some("Enter".to_owned()),
                        mark: Some(MenuMark::Checkbox(playback.controls.auto_hide)),
                        flags: if cursor == 0 {
                            vec![MenuFlag::Current]
                        } else {
                            Vec::new()
                        },
                        ..MenuEntry::default()
                    }];
                    // The player menu's entries send their own act (design D8):
                    // each painted row names the set's one menu entry, so the
                    // menu reports no region and a closed menu leaves none.
                    let row_targets = entries
                        .iter()
                        .map(|_| {
                            RegionTarget::QueuePlayback(
                                QueuePlaybackTargetId::PlayerMenuEntry,
                            )
                        })
                        .collect::<Vec<_>>();
                    rsx! {
                        div {
                            class: "fixed",
                            style: "left: 0; top: 0; width: 0; height: 0;",
                            Menu {
                                look: MenuLook::RowActions,
                                placement,
                                entries,
                                label: Some("Player panel".to_owned()),
                                row_targets,
                            }
                        }
                    }
                }
            }
        }
    }
}
