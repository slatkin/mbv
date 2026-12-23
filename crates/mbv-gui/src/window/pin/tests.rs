//! Tests of the panel host seam (design D3). The recording mock stands in for
//! the pinwin adapter, so the pin logic runs without a compositor.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use super::host::{Edge, Gutters, PanelError, PanelHost, PanelOptions, Reserve};
use crate::bridge::frame::GuiPanelToggles;
use crate::window::resize::DraggedWidths;

mod columns;
mod edge_handle;
mod header;
mod mini_browse;
mod snap;
mod start;

/// One control call as the mock received it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Call {
    Open(PanelOptions),
    Release,
    Toggle,
    SetEdge(Edge),
    SetGutters(Gutters),
    SetReserve(Reserve),
    SetSize {
        px: u32,
        reserve: Reserve,
        tween_ms: Option<u32>,
    },
}

#[derive(Default)]
struct MockState {
    calls: Vec<Call>,
    refusals: VecDeque<String>,
}

/// Records each control call and answers the scripted refusals in order. A
/// call with no refusal left succeeds. Clones share one state, so a test keeps
/// a handle after the clone goes into a `Box<dyn PanelHost>`.
#[derive(Clone, Default)]
struct RecordingHost {
    state: Rc<RefCell<MockState>>,
}

impl RecordingHost {
    /// Scripts the next control call to answer `Err(reason)`.
    fn refuse_next(&self, reason: &str) {
        self.state
            .borrow_mut()
            .refusals
            .push_back(reason.to_owned());
    }

    fn calls(&self) -> Vec<Call> {
        self.state.borrow().calls.clone()
    }

    fn answer(&self, call: Call) -> Result<(), PanelError> {
        let mut state = self.state.borrow_mut();
        state.calls.push(call);
        match state.refusals.pop_front() {
            Some(reason) => Err(PanelError::new(reason)),
            None => Ok(()),
        }
    }
}

impl PanelHost for RecordingHost {
    fn open_panel(&self, options: &PanelOptions) -> Result<(), PanelError> {
        self.answer(Call::Open(*options))
    }

    fn release_panel(&self) -> Result<(), PanelError> {
        self.answer(Call::Release)
    }

    fn toggle(&self) -> Result<(), PanelError> {
        self.answer(Call::Toggle)
    }

    fn set_size(&self, px: u32, reserve: Reserve, tween_ms: Option<u32>) -> Result<(), PanelError> {
        self.answer(Call::SetSize {
            px,
            reserve,
            tween_ms,
        })
    }

    fn set_edge(&self, edge: Edge) -> Result<(), PanelError> {
        self.answer(Call::SetEdge(edge))
    }

    fn set_gutters(&self, gutters: Gutters) -> Result<(), PanelError> {
        self.answer(Call::SetGutters(gutters))
    }

    fn set_reserve(&self, reserve: Reserve) -> Result<(), PanelError> {
        self.answer(Call::SetReserve(reserve))
    }

    fn output_size(&self) -> Option<(u32, u32)> {
        None
    }
}

fn panel_options() -> PanelOptions {
    PanelOptions {
        edge: Edge::Right,
        size_px: 360,
        reserve: Reserve::Push,
        focus_ring: None,
        gutters: Gutters {
            top: 0,
            bottom: 0,
            left: 0,
            right: 0,
        },
        tween_ms: 200,
    }
}

#[test]
fn open_panel_reaches_the_host_through_the_trait_object() {
    let host = RecordingHost::default();
    let panel: Box<dyn PanelHost> = Box::new(host.clone());
    let options = panel_options();

    panel
        .open_panel(&options)
        .expect("the mock accepts an unscripted open");

    assert_eq!(host.calls(), [Call::Open(options)]);
}

#[test]
fn scripted_refusal_is_returned_once_and_each_call_is_recorded() {
    let host = RecordingHost::default();
    host.refuse_next("gutter outside the screen");
    let gutters = Gutters {
        top: 0,
        bottom: 0,
        left: -4,
        right: 0,
    };

    let refused = host.set_gutters(gutters);
    let accepted = host.set_gutters(gutters);

    assert_eq!(
        refused.unwrap_err().to_string(),
        "gutter outside the screen"
    );
    accepted.expect("the call after the scripted refusal is accepted");
    assert_eq!(
        host.calls(),
        [Call::SetGutters(gutters), Call::SetGutters(gutters)]
    );
}

fn toggles(collapsed: bool) -> GuiPanelToggles {
    GuiPanelToggles {
        collapsed,
        queue_folded: false,
        ui_reset_epoch: 0,
        user_play_epoch: 0,
        config: mbv_config::PanelConfig::default(),
    }
}

fn dragged(queue: Option<f32>) -> DraggedWidths {
    DraggedWidths { queue, hero: None }
}

fn no_gutters() -> Gutters {
    Gutters {
        top: 0,
        bottom: 0,
        left: 0,
        right: 0,
    }
}

mod state_rules {
    use super::super::host::{Edge, Gutters, Reserve};
    use super::super::state::{
        PinState, PinnedView, full_view_width, pinned_collapse_view, pinned_focus_loss_view,
        pinned_play_view, pinned_reserve, pinned_tween, queue_view_width,
    };
    use super::{dragged, no_gutters, toggles};
    use crate::window::app::views::MiniView;

    /// The pinned Full view on the Queue pick, the state the view rules read.
    const FULL_VIEW: PinState = PinState::Pinned {
        view: PinnedView::Full,
        pick: MiniView::Queue,
    };

    /// The pinned Full view while the Mini browse shows, whose pick a close keeps.
    const FULL_VIEW_ON_LIBRARY: PinState = PinState::Pinned {
        view: PinnedView::Full,
        pick: MiniView::Library,
    };

    /// The pinned Queue view on the Queue pick.
    const QUEUE_VIEW: PinState = PinState::Pinned {
        view: PinnedView::Queue,
        pick: MiniView::Queue,
    };

    /// The pinned Queue view while the Mini browse shows.
    const QUEUE_VIEW_ON_LIBRARY: PinState = PinState::Pinned {
        view: PinnedView::Queue,
        pick: MiniView::Library,
    };

    /// Contract (design D5 of `gui-pinned-mini-browse`, spec "A play shows the
    /// Queue"): a play shows the Queue in the Queue view, from the Full view and
    /// from the Mini browse alike; the Queue view on the Queue writes nothing.
    #[rstest::rstest]
    #[case::a_play_in_the_full_view_shows_the_queue(FULL_VIEW, true, Some(QUEUE_VIEW))]
    #[case::a_play_in_the_mini_browse_shows_the_queue(
        QUEUE_VIEW_ON_LIBRARY,
        true,
        Some(QUEUE_VIEW)
    )]
    #[case::a_play_in_the_queue_view_writes_nothing(QUEUE_VIEW, true, None)]
    fn pinned_play_picks_the_view_and_the_pick(
        #[case] state: PinState,
        #[case] played: bool,
        #[case] expected: Option<PinState>,
    ) {
        assert_eq!(pinned_play_view(state, played), expected);
    }

    /// Contract (design D6 of `gui-pinned-mini-browse`): a loss from the Full
    /// view shows the Queue view, keeping the pick; a guarded loss and the Queue
    /// view write nothing.
    #[rstest::rstest]
    #[case::an_unguarded_loss_keeps_the_mini_browse(
        FULL_VIEW_ON_LIBRARY,
        false,
        Some(QUEUE_VIEW_ON_LIBRARY)
    )]
    #[case::a_guarded_loss_from_the_full_view_writes_nothing(FULL_VIEW, true, None)]
    #[case::a_loss_in_the_queue_view_writes_nothing(QUEUE_VIEW, false, None)]
    fn pinned_focus_loss_picks_the_view_and_the_pick(
        #[case] state: PinState,
        #[case] guarded: bool,
        #[case] expected: Option<PinState>,
    ) {
        assert_eq!(pinned_focus_loss_view(state, guarded), expected);
    }

    /// Contract (design D6 of `gui-pinned-mini-browse`): a collapse that turns
    /// on in the pinned Full view shows the Queue view first, keeping the pick.
    #[rstest::rstest]
    #[case::a_collapse_turning_on_in_the_full_view_keeps_the_mini_browse(
        FULL_VIEW_ON_LIBRARY,
        false,
        true,
        Some(QUEUE_VIEW_ON_LIBRARY)
    )]
    #[case::a_collapse_turning_on_in_the_queue_view_writes_nothing(QUEUE_VIEW, false, true, None)]
    #[case::an_expand_in_the_full_view_writes_nothing(FULL_VIEW, true, false, None)]
    #[case::an_unpinned_collapse_writes_nothing(PinState::Unpinned, false, true, None)]
    fn pinned_collapse_picks_the_view_and_the_pick(
        #[case] state: PinState,
        #[case] collapsed_before: bool,
        #[case] collapsed_after: bool,
        #[case] expected: Option<PinState>,
    ) {
        assert_eq!(
            pinned_collapse_view(state, collapsed_before, collapsed_after),
            expected
        );
    }

    #[rstest::rstest]
    #[case::collapsed_is_the_rail(true, Some(600.0), 72.0)]
    #[case::expanded_defaults_to_the_canvas_width(false, None, 400.0)]
    #[case::expanded_uses_the_stored_drag(false, Some(600.0), 600.0)]
    fn queue_view_width_reads_the_stored_drag(
        #[case] collapsed: bool,
        #[case] stored: Option<f32>,
        #[case] expected: f32,
    ) {
        assert_eq!(
            queue_view_width(&toggles(collapsed), &dragged(stored)),
            expected
        );
    }

    #[rstest::rstest]
    #[case::default_is_expanded_queue_plus_wide_min(
        None,
        None,
        Some((1920, 1080)),
        1280.0
    )]
    #[case::a_saved_width_in_range_wins(Some(1200.0), None, Some((1920, 1080)), 1200.0)]
    #[case::a_saved_width_below_the_floor_clamps_up(Some(300.0), None, Some((1920, 1080)), 880.0)]
    #[case::a_saved_width_past_the_output_clamps_to_gutters_gap(
        Some(2500.0),
        None,
        Some((1920, 1080)),
        1900.0
    )]
    fn full_view_width_clamps_to_the_floor_and_the_output(
        #[case] saved: Option<f32>,
        #[case] stored_queue: Option<f32>,
        #[case] output: Option<(u32, u32)>,
        #[case] expected: f32,
    ) {
        let gutters = Gutters {
            left: 10,
            right: 10,
            ..no_gutters()
        };
        assert_eq!(
            full_view_width(saved, &dragged(stored_queue), output, gutters),
            expected
        );
    }

    #[rstest::rstest]
    #[case::queue_view_pushes_when_reserve_is_on(PinnedView::Queue, true, Reserve::Push)]
    #[case::queue_view_releases_when_reserve_is_off(PinnedView::Queue, false, Reserve::None)]
    #[case::full_view_covers_when_reserve_is_on(PinnedView::Full, true, Reserve::Cover)]
    #[case::full_view_releases_when_reserve_is_off(PinnedView::Full, false, Reserve::None)]
    fn pinned_reserve_follows_the_view(
        #[case] view: PinnedView,
        #[case] reserve: bool,
        #[case] expected: Reserve,
    ) {
        assert_eq!(pinned_reserve(view, reserve), expected);
    }

    #[rstest::rstest]
    #[case::left_dock_snaps(Edge::Left, Some(0))]
    #[case::right_dock_keeps_the_default_tween(Edge::Right, None)]
    fn pinned_tween_follows_the_edge(#[case] edge: Edge, #[case] expected: Option<u32>) {
        assert_eq!(pinned_tween(edge), expected);
    }
}

mod edge_drag {
    use super::super::edge_handle::{clamp_pinned_drag_width, drag_target_width};
    use super::super::host::{Edge, Gutters};
    use super::super::state::PinnedView;
    use super::{dragged, no_gutters};

    /// Contract (gui-pin-window design D8): the target is the distance from the
    /// docked edge plus the press offset, and the right dock reads the live
    /// window width. A right-dock case after the window grew leftward keeps the
    /// handle under the pointer at the start width.
    #[rstest::rstest]
    #[case::left_first_move_reproduces_the_start_width(Edge::Left, 50.0, 1000.0, 450.0, 500.0)]
    #[case::right_first_move_reproduces_the_start_width(Edge::Right, 900.0, 1000.0, 400.0, 500.0)]
    #[case::right_dock_after_live_growth_uses_the_live_width(
        Edge::Right,
        1100.0,
        1200.0,
        400.0,
        500.0
    )]
    fn drag_target_width_measures_from_the_docked_edge(
        #[case] edge: Edge,
        #[case] pointer_x: f64,
        #[case] window_width: f64,
        #[case] press_offset: f64,
        #[case] expected: f32,
    ) {
        assert_eq!(
            drag_target_width(edge, pointer_x, window_width, press_offset),
            expected
        );
    }

    /// Contract (gui-pin-window design D8, D6): a Queue target holds to the
    /// Queue panel's 400..800 px range; a Full target holds to the expanded
    /// Queue plus the Library's Mini threshold, and to the output minus the
    /// horizontal gutters.
    #[rstest::rstest]
    #[case::queue_below_the_canvas_width_clamps_up(PinnedView::Queue, 300.0, None, 400.0)]
    #[case::queue_past_the_cap_clamps_down(PinnedView::Queue, 1000.0, None, 800.0)]
    #[case::full_below_the_floor_clamps_up(PinnedView::Full, 500.0, None, 880.0)]
    #[case::full_floor_follows_the_stored_queue_width(PinnedView::Full, 500.0, Some(600.0), 1080.0)]
    #[case::full_in_range_holds(PinnedView::Full, 1200.0, None, 1200.0)]
    #[case::full_past_the_output_clamps_to_gutters_gap(PinnedView::Full, 2500.0, None, 1900.0)]
    fn pinned_drag_width_clamps_to_the_view_bounds(
        #[case] view: PinnedView,
        #[case] width: f32,
        #[case] stored_queue: Option<f32>,
        #[case] expected: f32,
    ) {
        let gutters = Gutters {
            left: 10,
            right: 10,
            ..no_gutters()
        };
        assert_eq!(
            clamp_pinned_drag_width(
                view,
                width,
                &dragged(stored_queue),
                Some((1920, 1080)),
                gutters
            ),
            expected
        );
    }
}

mod host_request {
    use super::super::request::apply_pin_request;
    use super::*;
    use crate::gui_core::GuiPinCommand;
    use crate::window::launch::RedockEvent;

    #[test]
    fn an_accepted_pin_opens_the_panel_and_reports_pinned() {
        let host = RecordingHost::default();
        let options = panel_options();

        let answer = apply_pin_request(&host, &RedockEvent::Pin(options));

        assert_eq!(answer, Ok(GuiPinCommand::Pinned(true)));
        assert_eq!(host.calls(), [Call::Open(options)]);
    }

    #[test]
    fn an_accepted_unpin_releases_the_panel_and_reports_unpinned() {
        let host = RecordingHost::default();

        let answer = apply_pin_request(&host, &RedockEvent::Unpin);

        assert_eq!(answer, Ok(GuiPinCommand::Pinned(false)));
        assert_eq!(host.calls(), [Call::Release]);
    }

    #[test]
    fn a_refused_open_reports_the_host_reason_and_records_the_call() {
        let host = RecordingHost::default();
        host.refuse_next("the output has no room");
        let options = panel_options();

        let answer = apply_pin_request(&host, &RedockEvent::Pin(options));

        assert_eq!(
            answer,
            Err(GuiPinCommand::Refused {
                reason: "the output has no room".to_owned(),
            })
        );
        assert_eq!(host.calls(), [Call::Open(options)]);
    }
}

mod panel_settings {
    use mbv_config::PanelConfig;
    use mbv_ui_model::settings::SettingKey;

    use super::super::host::{Gutters, Reserve};
    use super::super::panel_settings::{PanelSettingOutcome, pinned_panel_setting};
    use super::super::state::PinnedView;
    use super::{Call, RecordingHost};

    fn panel() -> PanelConfig {
        PanelConfig {
            gutter_top: 4,
            gutter_bottom: 6,
            gutter_left: 8,
            gutter_right: 10,
            reserve: true,
            ..PanelConfig::default()
        }
    }

    /// Design D9: a refused gutter step sends the full gutter set to the host,
    /// and the outcome carries the host's reason, with no candidate to save.
    #[test]
    fn a_refused_gutter_step_reports_the_host_reason_and_saves_nothing() {
        let host = RecordingHost::default();
        host.refuse_next("gutter outside the screen");

        let outcome = pinned_panel_setting(
            SettingKey::PanelGutterTop,
            &panel(),
            1,
            PinnedView::Queue,
            &host,
        );

        assert_eq!(
            outcome,
            Some(PanelSettingOutcome::Refused {
                reason: "gutter outside the screen".to_owned(),
            })
        );
        assert_eq!(
            host.calls(),
            [Call::SetGutters(Gutters {
                top: 5,
                bottom: 6,
                left: 8,
                right: 10,
            })]
        );
    }

    /// Disabling Reserve space releases any held strip immediately in either
    /// view via `Reserve::None`; enabling pushes immediately in the Queue view
    /// and defers in the Full view so the Full view's width is never pushed.
    #[rstest::rstest]
    #[case::disable_in_queue_view(PinnedView::Queue, true, Some(Reserve::None))]
    #[case::disable_in_full_view(PinnedView::Full, true, Some(Reserve::None))]
    #[case::enable_in_queue_view(PinnedView::Queue, false, Some(Reserve::Push))]
    #[case::enable_in_full_view_defers(PinnedView::Full, false, None)]
    fn reserve_step_applies_live_except_enabling_in_the_full_view(
        #[case] view: PinnedView,
        #[case] before: bool,
        #[case] expected_call: Option<Reserve>,
    ) {
        let host = RecordingHost::default();
        let initial = PanelConfig {
            reserve: before,
            ..panel()
        };

        let outcome = pinned_panel_setting(SettingKey::PanelReserve, &initial, 1, view, &host);

        assert_eq!(
            outcome,
            Some(PanelSettingOutcome::Accepted(PanelConfig {
                reserve: !before,
                ..initial
            }))
        );
        let expected_calls: Vec<Call> = expected_call.into_iter().map(Call::SetReserve).collect();
        assert_eq!(host.calls(), expected_calls);
    }

    /// Design D9: an Accent step makes no host call and is deferred to the
    /// next pin.
    #[test]
    fn an_accent_step_defers_to_the_next_pin_without_a_host_call() {
        let host = RecordingHost::default();

        let outcome = pinned_panel_setting(
            SettingKey::PanelAccent,
            &panel(),
            1,
            PinnedView::Queue,
            &host,
        );

        assert_eq!(
            outcome,
            Some(PanelSettingOutcome::AccentDeferred(PanelConfig {
                accent: !panel().accent,
                ..panel()
            }))
        );
        assert_eq!(host.calls(), [] as [Call; 0]);
    }
}

mod redock_options {
    use std::num::NonZeroU16;

    use mbv_config::{PanelAccentColor, PanelConfig, PanelSide};

    use super::super::host::{Edge, Gutters, PanelOptions, Reserve};
    use super::super::request::redock_options;
    use super::{dragged, toggles};

    fn panel() -> PanelConfig {
        PanelConfig {
            side: PanelSide::Right,
            reserve: false,
            gutter_top: 4,
            gutter_bottom: 6,
            gutter_left: 8,
            gutter_right: 10,
            accent: true,
            accent_color: PanelAccentColor([0x10, 0x20, 0x30]),
            accent_width: NonZeroU16::new(3).unwrap_or(NonZeroU16::MIN),
        }
    }

    #[test]
    fn an_unpin_carries_no_panel_options() {
        let options = redock_options(false, &toggles(false), &dragged(Some(560.0)), &panel());
        assert_eq!(options, None);
    }

    #[test]
    fn a_pin_opens_the_queue_view_width_with_the_panel_config() {
        let options = redock_options(true, &toggles(false), &dragged(Some(560.0)), &panel());
        assert_eq!(
            options,
            Some(PanelOptions {
                edge: Edge::Right,
                size_px: 560,
                reserve: Reserve::None,
                focus_ring: Some((0x10, 0x20, 0x30, 3)),
                gutters: Gutters {
                    top: 4,
                    bottom: 6,
                    left: 8,
                    right: 10,
                },
                tween_ms: 200,
            })
        );
    }

    #[test]
    fn a_left_dock_pin_snaps_at_the_rail_width_when_collapsed() {
        let config = PanelConfig {
            side: PanelSide::Left,
            reserve: true,
            accent: false,
            ..panel()
        };
        let options = redock_options(true, &toggles(true), &dragged(Some(560.0)), &config);
        assert_eq!(
            options,
            Some(PanelOptions {
                edge: Edge::Left,
                size_px: 72,
                reserve: Reserve::Push,
                focus_ring: None,
                gutters: Gutters {
                    top: 4,
                    bottom: 6,
                    left: 8,
                    right: 10,
                },
                tween_ms: 0,
            })
        );
    }
}

mod toggle {
    use super::super::host::PinAvailability;
    use super::super::state::{PinState, PinnedView, toggle_pinned_window};
    use super::super::visibility::PanelVisibility;
    use super::{Call, RecordingHost};
    use crate::window::app::views::MiniView;

    /// Contract (gui-pin-window design D12): a toggle while pinned reaches the
    /// host once, through the helper the window's drain calls.
    #[test]
    fn a_toggle_while_pinned_calls_the_host_once() {
        let host = RecordingHost::default();
        let availability = PinAvailability::Available(Box::new(host.clone()));
        let state = PinState::Pinned {
            view: PinnedView::Queue,
            pick: MiniView::Queue,
        };

        let answer = toggle_pinned_window(state, Some(&availability));

        assert_eq!(answer, Some(Ok(())));
        assert_eq!(host.calls(), [Call::Toggle]);
    }

    /// Contract (spec "A hidden pinned window keeps its state": a Pin shows the
    /// window): pinwin keeps its hidden flag when the panel window ends, so a
    /// Pin after an Unpin of a hidden panel shows it before the new panel opens.
    #[test]
    fn a_pin_after_a_hidden_unpin_shows_the_panel_first() {
        let host = RecordingHost::default();
        let mut visibility = PanelVisibility::default();
        visibility.toggle();

        visibility.show_before_pin(&host);

        assert_eq!(host.calls(), [Call::Toggle]);
        assert!(visibility.presents(true));
    }

    /// Contract (gui-pin-window design D12): a toggle while unpinned is ignored,
    /// so the host sees no call.
    #[test]
    fn a_toggle_while_unpinned_makes_no_host_call() {
        let host = RecordingHost::default();
        let availability = PinAvailability::Available(Box::new(host.clone()));

        let answer = toggle_pinned_window(PinState::Unpinned, Some(&availability));

        assert_eq!(answer, None);
        assert_eq!(host.calls(), [] as [Call; 0]);
    }
}

mod size_sync {
    use super::super::host::{Edge, PanelHost, Reserve};
    use super::super::size_effect::{PinnedSizeSettings, SizeRequest, size_request, sync_size};
    use super::super::state::{PinState, PinnedView};
    use super::{Call, RecordingHost, dragged, no_gutters, toggles};
    use crate::window::app::views::MiniView;

    fn settings() -> PinnedSizeSettings {
        PinnedSizeSettings {
            edge: Edge::Left,
            reserve: true,
            gutters: no_gutters(),
        }
    }

    /// The request the Queue view makes at `collapsed`, with no drag and no
    /// output size.
    fn queue_request(collapsed: bool) -> SizeRequest {
        size_request(
            PinnedView::Queue,
            &toggles(collapsed),
            &dragged(None),
            None,
            None,
            settings(),
        )
    }

    #[test]
    fn collapse_in_the_queue_view_sends_one_set_size_at_the_rail_width() {
        let host = RecordingHost::default();
        let panel: Box<dyn PanelHost> = Box::new(host.clone());
        let mut sent = None;
        sync_size(panel.as_ref(), &mut sent, Some(queue_request(false)))
            .expect("the mock accepts the expanded width");

        sync_size(panel.as_ref(), &mut sent, Some(queue_request(true)))
            .expect("the mock accepts the rail width");

        assert_eq!(
            host.calls(),
            [
                Call::SetSize {
                    px: 400,
                    reserve: Reserve::Push,
                    tween_ms: Some(0),
                },
                Call::SetSize {
                    px: 72,
                    reserve: Reserve::Push,
                    tween_ms: Some(0),
                },
            ]
        );
    }

    /// Contract: add-gui-pin-window design D13 — an Owner pin request changes the
    /// window only when the window is not already in the requested state.
    #[rstest::rstest]
    #[case::pin_while_unpinned_changes(PinState::Unpinned, true, true)]
    #[case::unpin_while_pinned_changes(
        PinState::Pinned {
            view: PinnedView::Queue,
            pick: MiniView::Queue,
        },
        false,
        true
    )]
    #[case::pin_while_pinned_does_nothing(
        PinState::Pinned {
            view: PinnedView::Full,
            pick: MiniView::Queue,
        },
        true,
        false
    )]
    #[case::unpin_while_unpinned_does_nothing(PinState::Unpinned, false, false)]
    fn an_owner_pin_request_changes_the_window_only_when_it_differs(
        #[case] state: PinState,
        #[case] pinned: bool,
        #[case] changes: bool,
    ) {
        assert_eq!(
            super::super::request::set_pin_changes(state, pinned),
            changes
        );
    }
}
