//! Headless `HiDPI` (2x scale, 400×700 logical px) layout tests for `MENU`
//! viewport clamping: verifies that stage track-chip popovers, the session
//! (playback-target) dropdown, and the Queue chooser stay inside the visible
//! window bounds instead of overflowing off either side.

use blitz_dom::Document as _;
use blitz_traits::shell::{ColorScheme, Viewport};
use dioxus_native::prelude::*;
use dioxus_native::{DioxusDocument, DocumentConfig};
use mbv_client_core::{AttachedTargetKind, NowPlayingMediaKind};
use rstest::rstest;

use super::clamp_delta;
use crate::bridge::frame::overlay::{
    GuiOverlayFrame, GuiQueueChooserControls, GuiQueueChooserEntry, GuiTrackChipKind,
    GuiTrackPopoverChoice,
};
use crate::bridge::frame::playback::{
    GuiPlayerControls, GuiQueuePlayback, GuiTargetChoice, GuiTargetKey, GuiTrackChip,
    GuiTrackChips, GuiTransportAvailability,
};
use crate::bridge::frame::queue::{GuiQueueHeaderFacts, GuiQueueSummary};
use crate::bridge::layout::LayoutSize;
use crate::window::app::views::MiniView;
use crate::window::components::queue_chooser_menu::QueueChooserMenuState;
use crate::window::components::queue_header::QueueHeader;
use crate::window::components::track_chips::TrackChips;
use crate::window::layout::ViewportSize;
use crate::window::pin::state::{PinState, PinnedView};
use crate::window::sections::Sections;
use crate::window::test_fixture::poll_until_idle;

const APP_CSS: &str = include_str!("../../../../../assets/app.generated.css");
const LOGICAL_WIDTH: f32 = 400.0;
const LOGICAL_HEIGHT: f32 = 700.0;

fn provide_viewport() {
    let viewport = use_hook(ViewportSize::new);
    let size = use_signal(|| LayoutSize {
        width: LOGICAL_WIDTH,
        height: LOGICAL_HEIGHT,
    });
    use_hook(|| viewport.provide(size));
    provide_context(viewport);
}

fn settle(doc: &mut DioxusDocument) {
    for _ in 0..4 {
        doc.inner.borrow_mut().resolve(0.0);
        poll_until_idle(doc);
    }
    doc.inner.borrow_mut().resolve(0.0);
}

fn hidpi_doc(vdom: VirtualDom) -> DioxusDocument {
    let mut doc = DioxusDocument::new(
        vdom,
        DocumentConfig {
            viewport: Some(Viewport::new(800, 1400, 2.0, ColorScheme::Dark)),
            ..DocumentConfig::default()
        },
    );
    doc.initial_build();
    settle(&mut doc);
    doc
}

fn rect_of(doc: &DioxusDocument, selector: &str) -> (f64, f64, f64, f64) {
    let dom = doc.inner();
    let id = dom
        .query_selector(selector)
        .expect("the selector is valid")
        .unwrap_or_else(|| panic!("{selector} paints"));
    let rect = dom
        .get_client_bounding_rect(id)
        .expect("the node is laid out");
    (rect.x, rect.y, rect.width, rect.height)
}

#[rstest]
#[case::fits(40.0, 200.0, 400.0, 0.0)]
#[case::overflows_right(180.0, 260.0, 400.0, -48.0)]
#[case::overflows_left(-60.0, 260.0, 400.0, 68.0)]
#[case::wider_than_viewport(50.0, 420.0, 400.0, -42.0)]
fn clamp_delta_keeps_box_within_margins(
    #[case] start: f32,
    #[case] size: f32,
    #[case] limit: f32,
    #[case] expected: f32,
) {
    assert!((clamp_delta(start, size, limit, 8.0) - expected).abs() < 0.01);
}

fn stage_chip_app(chip: GuiTrackChipKind) -> Element {
    provide_viewport();
    let choices = vec![
        GuiTrackPopoverChoice {
            id: 1,
            label: "English — AAC 5.1 Surround".to_owned(),
            chosen: true,
            forced: false,
        },
        GuiTrackPopoverChoice {
            id: 2,
            label: "Japanese — FLAC Stereo".to_owned(),
            chosen: false,
            forced: false,
        },
    ];
    let chips = GuiTrackChips {
        video: Some("1080p".to_owned()),
        audio: GuiTrackChip {
            chosen: Some(1),
            choices: Vec::new(),
        },
        audio_lang_code: "EN".to_owned(),
        subtitles: GuiTrackChip {
            chosen: None,
            choices: Vec::new(),
        },
        audio_only_codec: None,
    };
    let overlay = Some(GuiOverlayFrame::TrackPopover {
        chip,
        cursor: 0,
        choices,
    });
    rsx! {
        style { "{APP_CSS}" }
        div {
            style: "width: 400px; height: 700px; padding: 10px 12px;",
            TrackChips { chips: Some(chips), overlay }
        }
    }
}

/// Regression (user report 2026-12-23): both the Audio and Subtitles track-chip
/// popovers in the stage stay within the 400 px `HiDPI` pinned window bounds.
#[rstest]
#[case::audio(GuiTrackChipKind::Audio)]
#[case::subtitles(GuiTrackChipKind::Subtitles)]
fn stage_track_chip_popovers_stay_within_hidpi_window(#[case] chip: GuiTrackChipKind) {
    let doc = hidpi_doc(VirtualDom::new_with_props(stage_chip_app, chip));
    let (x, y, w, h) = rect_of(&doc, "[data-popup='popover']");

    assert!(
        x >= 0.0,
        "popover left edge ({x}) overflowed left of window"
    );
    assert!(
        x + w <= f64::from(LOGICAL_WIDTH) + 0.5,
        "popover right edge ({x} + {w}) overflowed 400 px window"
    );
    assert!(y >= 0.0 && y + h <= f64::from(LOGICAL_HEIGHT) + 0.5);
}

#[derive(Clone, Copy)]
enum HeaderDropdown {
    Session,
    Queue,
}

fn stub_playback() -> GuiQueuePlayback {
    GuiQueuePlayback {
        host: "This machine".to_owned(),
        host_is_remote: false,
        attached_target: AttachedTargetKind::default(),
        shown: true,
        show_controls: true,
        now_playing_title: None,
        now_playing_media: NowPlayingMediaKind::default(),
        parent_line: None,
        episode_badge: None,
        availability: GuiTransportAvailability {
            stop: false,
            next: false,
            previous: false,
        },
        status_indicators: None,
        artwork: None,
        track_chips: None,
        target_choices: Vec::new(),
        controls: GuiPlayerControls::default(),
    }
}

fn session_overlay() -> GuiOverlayFrame {
    GuiOverlayFrame::TargetChooser {
        cursor: 0,
        choices: vec![
            GuiTargetChoice {
                key: GuiTargetKey::Local,
                label: "This machine".to_owned(),
                is_active: true,
                is_direct_peer: false,
                subtitle: Some(
                    "Alder Lake PCH-P High Definition Audio Controller Speaker + Headphones"
                        .to_owned(),
                ),
            },
            GuiTargetChoice {
                key: GuiTargetKey::Cast("cast-1".to_owned()),
                label: "Living Room Chromecast Ultra".to_owned(),
                is_active: false,
                is_direct_peer: false,
                subtitle: None,
            },
        ],
        refreshing: false,
    }
}

fn stub_summary() -> GuiQueueSummary {
    GuiQueueSummary {
        remaining: 2,
        next_title: None,
        tail_secs: None,
        filter: String::new(),
        filter_active: false,
        total_secs: 0,
        total_partial: false,
        marked_secs: None,
        marked_partial: false,
        video_in_window: None,
        header: GuiQueueHeaderFacts {
            shown_name: "Default".to_owned(),
            shown_len: 12,
        },
    }
}

fn queue_chooser_state() -> QueueChooserMenuState {
    QueueChooserMenuState {
        cursor: 0,
        entries: vec![
            GuiQueueChooserEntry {
                queue: Some(1),
                label: "Default".to_owned(),
                len: 12,
                shown: true,
                current: true,
                playing: false,
                controls: GuiQueueChooserControls { close: true },
            },
            GuiQueueChooserEntry {
                queue: Some(2),
                label: "Long Weekend Playlist Name For Narrow Window".to_owned(),
                len: 44,
                shown: false,
                current: false,
                playing: false,
                controls: GuiQueueChooserControls { close: true },
            },
        ],
        renaming: None,
    }
}

fn pinned_header_dropdown_app(which: HeaderDropdown) -> Element {
    provide_viewport();
    provide_context(use_signal(|| PinState::Pinned {
        view: PinnedView::Queue,
        pick: MiniView::Queue,
    }));
    let mut sections = use_hook(Sections::new);
    sections.playback.set(stub_playback());
    if matches!(which, HeaderDropdown::Session) {
        sections.overlay.set(Some(session_overlay()));
    }
    provide_context(sections);
    let chooser_state = matches!(which, HeaderDropdown::Queue).then(queue_chooser_state);

    rsx! {
        style { "{APP_CSS}" }
        // Pinned Queue view layout: 52 px navigation rail beside the 348 px Queue column.
        div {
            style: "width: 400px; height: 700px; display: flex;",
            div { style: "width: 52px; flex: none;" }
            div {
                style: "flex: 1; min-width: 0;",
                QueueHeader {
                    summary: stub_summary(),
                    chooser_open: chooser_state.is_some(),
                    chooser_state,
                    chooser_targets: Vec::new(),
                }
            }
        }
    }
}

/// Regression (user report 2026-12-23): beside the 52 px pinned navigation
/// rail on a 400 px `HiDPI` window, both the session dropdown and the Queue
/// chooser clamp inside the visible window instead of overflowing right.
#[rstest]
#[case::session(HeaderDropdown::Session, "[data-chooser-menu='target']")]
#[case::queue(HeaderDropdown::Queue, "[data-chooser-menu='queue']")]
fn pinned_header_dropdowns_stay_within_hidpi_window(
    #[case] which: HeaderDropdown,
    #[case] selector: &str,
) {
    let doc = hidpi_doc(VirtualDom::new_with_props(
        pinned_header_dropdown_app,
        which,
    ));
    let (x, y, w, h) = rect_of(&doc, selector);

    assert!(x >= 0.0, "{selector} left edge ({x}) overflowed left");
    assert!(
        x + w <= f64::from(LOGICAL_WIDTH) + 0.5,
        "{selector} right edge ({x} + {w}) overflowed 400 px window"
    );
    assert!(y >= 0.0 && y + h <= f64::from(LOGICAL_HEIGHT) + 0.5);
}

fn bottom_row_menu_app() -> Element {
    use crate::window::components::popup::PopupPlacement;
    use crate::window::components::popup::menu::entry::{MenuEntry, MenuTone};
    use crate::window::components::popup::menu::{Menu, MenuLook};

    provide_viewport();
    let entries = vec![
        MenuEntry {
            label: "Play All".to_owned(),
            ..MenuEntry::default()
        },
        MenuEntry {
            label: "Shuffle".to_owned(),
            ..MenuEntry::default()
        },
        MenuEntry {
            label: "Enqueue".to_owned(),
            ..MenuEntry::default()
        },
        MenuEntry {
            label: "Rename".to_owned(),
            ..MenuEntry::default()
        },
        MenuEntry {
            label: "Delete".to_owned(),
            tone: MenuTone::Destructive,
            ..MenuEntry::default()
        },
    ];
    let placement = PopupPlacement {
        top: Some(format!("{}px", LOGICAL_HEIGHT - 20.0)),
        left: Some("100px".to_owned()),
        ..PopupPlacement::default()
    };
    rsx! {
        style { "{APP_CSS}" }
        div {
            style: "width: 400px; height: 700px;",
            div {
                class: "fixed",
                style: "left: 0; top: 0; width: 0; height: 0; z-index: 37;",
                Menu { look: MenuLook::RowActions, placement, entries }
            }
        }
    }
}

/// Regression (user report 2027-01-02): a right-click row menu opened near the
/// bottom edge clamps upward inside the viewport instead of running off-screen.
#[test]
fn bottom_row_menu_clamps_within_viewport() {
    let doc = hidpi_doc(VirtualDom::new(bottom_row_menu_app));
    let (x, y, w, h) = rect_of(&doc, "[data-row-menu]");

    assert!(x >= 0.0 && x + w <= f64::from(LOGICAL_WIDTH) + 0.5);
    assert!(y >= 0.0, "row menu top edge ({y}) overflowed top of window");
    assert!(
        y + h <= f64::from(LOGICAL_HEIGHT) + 0.5,
        "row menu bottom edge ({y} + {h}) overflowed {LOGICAL_HEIGHT} px window"
    );
}
