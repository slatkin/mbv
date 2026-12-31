//! LIST BASE's shell reports and the rules that follow them (design D3, D5,
//! D11): the scroller's measured box, the scroll content's height, the native
//! scroll offset, and the reveal of the cursor and the pick, which the two
//! `onresize` handlers re-run.
//!
//! The shell is one render function over these hooks, so they attach to the
//! calling list's own scope; they live apart from its markup because each is a
//! rule of its own, and the shell's component reads none of them directly.
//!
//! No hook measures with a `ResizeObserver` or asks for an animation frame: the
//! boxes that carry a size report it through `onresize`, and every write travels
//! through the list's scroll store.

use dioxus_html::geometry::PixelsVector2D;
use dioxus_native::prelude::*;

use crate::window::components::list::ListRow;
use crate::window::components::list::ListSource;
use crate::window::components::list::viewport::scroll::{
    ListScroll, reveal_span, scroll_span_to_top, set_scroll_top,
};
use crate::window::components::list::viewport::window::RowLayout;
use crate::window::components::list_drag::resolve::ListBox;
use crate::window::input::f32_from_f64;
use crate::window::layout::length_moved;

use super::ViewportWiring;

/// Report the list's measured box (design D3, D4, D5): the rows in view follow
/// the height, and a drag resolves its drop against the box and keeps the last
/// insertion point outside it. This is the scroller's `onresize` handler: the
/// border box the event names is the viewport's size, and the box's origin —
/// the one fact a resize event does not carry — comes from the mounted
/// handle's client rect, re-read on the same event. The box the drag resolves
/// against is that size at that origin on every resize — a width-only resize
/// from a divider drag moves the box too — while the size reaches the list's
/// scroll store, and the cursor reveal re-runs (D5) only when the height moves
/// by more than half a pixel (D5). The width reaches the store beside the
/// height because a flat list fits its row and its Fact columns to it
/// (gui-library-first-layout design D8).
pub(super) fn measured_height_resize(
    mounted: Signal<Option<Event<MountedData>>>,
    viewport: Signal<ListBox>,
    on_measure: Callback<(f32, f32)>,
    mut reveal: Signal<u64>,
) -> impl FnMut(Event<ResizeData>) + 'static {
    let mut last_width: Signal<Option<f32>> = use_signal(|| None);
    let mut last_height: Signal<Option<f32>> = use_signal(|| None);
    move |event: Event<ResizeData>| {
        let Ok(border) = event.data().get_border_box_size() else {
            return;
        };
        let width = f32_from_f64(border.width);
        let height = f32_from_f64(border.height);
        let width_moved = length_moved(last_width.cloned(), width);
        let height_moved = length_moved(last_height.cloned(), height);
        if !width_moved && !height_moved {
            return;
        }
        if width_moved {
            last_width.set(Some(width));
        }
        if height_moved {
            last_height.set(Some(height));
        }
        on_measure.call((width, height));
        if height_moved {
            *reveal.write() += 1;
        }
        let mounted = mounted.cloned();
        let mut viewport = viewport;
        spawn(async move {
            let Some(event) = mounted else {
                return;
            };
            let Ok(rect) = event.get_client_rect().await else {
                return;
            };
            viewport.set(ListBox::new(
                f32_from_f64(rect.origin.x),
                f32_from_f64(rect.origin.y),
                width,
                height,
            ));
        });
    }
}

/// Measure a list whose store holds no viewport height (the Audiobooks and
/// Feeds opens that showed no row until a refresh): the scroller's `onresize`
/// fires only when its box changes, so a list that opens into the box the
/// previous list left never reports its height and its window stays empty.
/// The effect follows the list instance and its unmeasured fact, and reads
/// the mounted box once for an unmeasured list; a flat list's Fact columns and
/// its Large row need the width, so the one read reports both sides.
pub(super) fn use_measure_unmeasured(
    mounted: Signal<Option<Event<MountedData>>>,
    list: String,
    view: ListScroll,
    on_measure: Callback<(f32, f32)>,
) {
    let unmeasured = view.viewport_height <= 0.0;
    use_effect(use_reactive(
        &(list, unmeasured),
        move |(_list, unmeasured)| {
            if !unmeasured {
                return;
            }
            let Some(event) = mounted.cloned() else {
                return;
            };
            spawn(async move {
                if let Ok(rect) = event.get_client_rect().await {
                    let height = f32_from_f64(rect.size.height);
                    if height > 0.0 {
                        on_measure.call((f32_from_f64(rect.size.width), height));
                    }
                }
            });
        },
    ));
}

/// The cursor reveal's two re-run events (design D5): a layout change moves the
/// cursor row out of view only when the viewport resizes or the scroll content
/// changes height, so the reveal follows the two `onresize` handlers beside the
/// cursor row. The handlers are the shell's scroller and scroll-content
/// handlers, returned for it to attach.
pub(super) fn use_reveal_on_resize<S: ListSource>(
    wiring: &ViewportWiring<'_, S>,
    mounted: Signal<Option<Event<MountedData>>>,
    viewport: Signal<ListBox>,
    rows: &[ListRow<S::Key, S::Extra>],
    layout: &RowLayout,
    total: f32,
    pressed: Signal<Option<S::Key>>,
    trigger: Signal<u64>,
) -> (
    impl FnMut(Event<ResizeData>) + 'static,
    impl FnMut(Event<ResizeData>) + 'static,
) {
    let measured = measured_height_resize(mounted, viewport, wiring.on_measure, trigger);
    let content = content_height_resize(trigger);
    use_cursor_reveal(
        wiring.store,
        total,
        cursor_span(rows, layout, wiring.source),
        trigger(),
    );
    use_pick_reveal(
        wiring.store,
        (wiring.source.id().to_string(), total),
        pick_span(rows, layout, wiring.source),
        wiring.scroll.viewport_height > 0.0,
        pressed,
        wiring.keep_pick_in_view,
        rows.iter().any(|row| row.motion.moves()),
    );
    (measured, content)
}

/// The scroll content's `onresize` handler (design D5): the spacers and rows
/// grow or shrink when a row is inserted or removed, so the cursor row can
/// leave the viewport under a viewport that never resized. The event re-runs
/// the cursor reveal, and a height that moves by half a pixel or less bumps
/// nothing (D5). The handler reads the border box for the dedupe only; the
/// reveal reads the rows' own heights.
fn content_height_resize(mut reveal: Signal<u64>) -> impl FnMut(Event<ResizeData>) + 'static {
    let mut last_height: Signal<Option<f32>> = use_signal(|| None);
    move |event: Event<ResizeData>| {
        let Ok(border) = event.data().get_border_box_size() else {
            return;
        };
        let height = f32_from_f64(border.height);
        if !length_moved(last_height.cloned(), height) {
            return;
        }
        last_height.set(Some(height));
        *reveal.write() += 1;
    }
}

/// The list's keyboard cursor row and its span (task 10 correction): the row the
/// source marks as the cursor, with its top edge and its height, so the base
/// reveals it from the heights whether or not the window paints it. No list but
/// the Queue marks a cursor row, and a list that marks none names no row.
fn cursor_span<S: ListSource>(
    rows: &[ListRow<S::Key, S::Extra>],
    layout: &RowLayout,
    source: &S,
) -> Option<(S::Key, (f32, f32))> {
    let cursor = source.cursor()?;
    let index = rows.iter().position(|row| &row.key == cursor)?;
    let span = layout.span(index)?;
    Some((cursor.clone(), span))
}

/// A row's span: its top edge and its painted height, in logical pixels.
type Span = (f32, f32);

/// The picked row's key and, while the window paints that row, its span (as
/// [`cursor_span`] reads the cursor's): a pick the tree hides — a collapsed
/// parent, or a `/` filter with no match — still names its key, so the reveal
/// tells a hidden pick from no pick at all.
fn pick_span<S: ListSource>(
    rows: &[ListRow<S::Key, S::Extra>],
    layout: &RowLayout,
    source: &S,
) -> Option<(S::Key, Option<Span>)> {
    let pick = source.pick()?;
    let span = rows
        .iter()
        .position(|row| &row.key == pick)
        .and_then(|index| layout.span(index));
    Some((pick.clone(), span))
}

/// What the pick reveal has taken as its own (design D7): the list, the picked
/// key, the offset its last write left, and whether the user's own press or
/// toggle owns the offset. The key is remembered whether or not the window
/// paints its row, so a parent the user collapses and opens again — or a
/// previously pressed row when the user clicks another row to toggle it — reads
/// as the same pick rather than as a navigation.
#[derive(Clone, PartialEq)]
struct Picked<Key> {
    list: String,
    key: Key,
    /// The offset this hook last wrote for `key`, `None` until it writes: a pick
    /// whose row lands after it (a page of Search results) still reveals once.
    written: Option<f32>,
    /// Whether the user's own press or toggle owns this key's scroll. Once set,
    /// the reveal leaves this key's offset alone for as long as it stays the
    /// pick.
    user_owned: bool,
}

/// Scroll a list to its picked row when a navigation moves the pick: a pick a
/// navigation moved (a Search result or a Home Hero opened in its library) can
/// sit far below the window, and nothing else scrolls to it. A pick the user's
/// own press on the row moved is no navigation — the row the press found stays
/// where it is — so the shell passes the row a pointer last pressed, and the
/// reveal remembers that key as user-owned rather than forgetting it, so a later
/// click on another row (a tree toggle or a collection band that leaves
/// `frame.selected` unchanged) never yanks the list back to the pressed row. A
/// pick the window's own highlight moved (`keep_in_view`) is no navigation
/// either: the row must stay visible, but the list keeps the offset it has, so
/// a dropdown opens on its first row and an arrow that stays in the viewport
/// moves nothing. The reveal waits for the viewport's measurement and for the
/// row to exist. While the user has not scrolled, a change of the row's place —
/// rows landing above it as pages load — scrolls to it again; once the offset
/// differs from the one this hook wrote, the user owns the scroll and the hook
/// leaves it alone. `place` is the list's identity and painted height, which the
/// effect needs fresh because its closure is not renewed.
///
/// A pick whose row the window does not paint is still a pick: the tree paints
/// no child of a closed node, so collapsing the group of the picked Movies row
/// takes its span away without moving the core's pick. The key stays recorded
/// through that, and `toggling` — a row of this list carrying an open or close
/// mark — keeps the reveal off the offset while rows animate, whatever the
/// key's history, because the accordion's anchor owns the offset then.
pub(super) fn use_pick_reveal<Key: Clone + PartialEq + 'static>(
    store: Signal<ListScroll>,
    place: (String, f32),
    pick: Option<(Key, Option<Span>)>,
    measured: bool,
    pressed: Signal<Option<Key>>,
    keep_in_view: bool,
    toggling: bool,
) {
    let mut picked: Signal<Option<Picked<Key>>> = use_signal(|| None);
    use_effect(use_reactive(
        &(place, pick, measured, toggling),
        move |((list, total), pick, measured, toggling)| {
            let Some((key, span)) = pick else {
                // The list holds no pick at all: the next one is a navigation.
                picked.set(None);
                return;
            };
            let held = picked
                .peek()
                .clone()
                .filter(|held| held.list == list && held.key == key);
            // The row is not painted — its tree parent is closed, or the `/`
            // filter hides it. That is no fact of the pick's: remember the key
            // and keep what this key already recorded, so reopening the parent
            // is the same pick and not a navigation.
            let Some(span) = span else {
                let user_owned = toggling || pressed.peek().as_ref() == Some(&key);
                match held {
                    None => picked.set(Some(Picked {
                        list,
                        key,
                        written: None,
                        user_owned,
                    })),
                    Some(held) if user_owned && !held.user_owned => {
                        picked.set(Some(Picked {
                            user_owned: true,
                            ..held
                        }));
                    }
                    Some(_) => {}
                }
                return;
            };
            if !measured {
                return;
            }
            // A pick the user's own press on the row moved, or any render while
            // a user's toggle is animating, is no navigation: remember the key
            // as user-owned so a later click on another row never reads this
            // key as a fresh navigation and yanks the list to it.
            if pressed.peek().as_ref() == Some(&key) || toggling {
                picked.set(Some(Picked {
                    list,
                    key,
                    written: None,
                    user_owned: true,
                }));
                return;
            }
            if let Some(held) = held {
                if held.user_owned {
                    return;
                }
                // Once the offset differs from the one this hook wrote, the user
                // owns the scroll.
                if let Some(written) = held.written
                    && (store.peek().scroll_top - written).abs() > 1.0
                {
                    return;
                }
            }
            let written = if keep_in_view {
                reveal_span(store, total, span);
                store.peek().scroll_top
            } else {
                scroll_span_to_top(store, total, span)
            };
            picked.set(Some(Picked {
                list,
                key,
                written: Some(written),
                user_owned: false,
            }));
        },
    ));
}

/// Keep the cursor row whole in the viewport, from the base (task 10
/// correction): the row-mounted reveal fires only on the row that paints
/// `cursor: true`, and the window paints only its rows plus its overscan rows
/// either side, so a key that jumps farther — First
/// or Last, or any jump across a queue longer than twice the overscan — lands on
/// a row that never mounts, and nothing scrolls. The base therefore writes the
/// offset the cursor's span needs into the list's scroll store, which moves the
/// window onto the row. The effect follows the cursor row and the reveal
/// trigger (design D5): the shell bumps it when the viewport or the scroll
/// content resizes, because either can move the cursor row out of view under
/// an unchanged span.
fn use_cursor_reveal<Key: Clone + PartialEq + 'static>(
    store: Signal<ListScroll>,
    total: f32,
    cursor: Option<(Key, (f32, f32))>,
    reveal: u64,
) {
    use_effect(use_reactive(&(cursor, reveal), move |(cursor, _reveal)| {
        let Some((_key, span)) = cursor else {
            return;
        };
        reveal_span(store, total, span);
    }));
}

/// Write the offset the shell painted at back to the list's scroll store when
/// the shell held it inside the rows' range (`held_in_range`): the store and the
/// scroller agree again, and a later wheel or key moves from the offset in view.
pub(super) fn use_scroll_clamp(store: Signal<ListScroll>, held: f32, clamped: f32) {
    use_effect(use_reactive(&(held, clamped), move |(held, clamped)| {
        // The clamp only ever lowers the offset.
        if clamped < held {
            set_scroll_top(store, clamped);
        }
    }));
}

/// Mirror the list's scroll store onto the element (design D3): a key that moved
/// the offset set it, and the element follows it. A user scroll already wrote
/// the offset back, so this write is a no-op for it.
///
/// The mirror writes again on each layout trigger (`laid_out`, which the
/// scroller's and the scroll content's `onresize` bump). A list that mounts
/// again (Settings, then Back) holds its old offset in its store, but the
/// mount's write lands before the scroller's first layout, and Blitz clamps a
/// scroll to the laid-out range, so the element stays at 0. The window then
/// paints the rows at the held offset while the element shows the top spacer,
/// and the list is blank until a wheel tick. The first `onresize` comes after
/// that first layout, so its write lands.
pub(super) fn use_scroll_mirror(
    mounted: Signal<Option<Event<MountedData>>>,
    scroll_top: f32,
    laid_out: u64,
) {
    use_effect(use_reactive(
        &(scroll_top, laid_out),
        move |(scroll_top, _laid_out)| {
            let Some(event) = mounted.cloned() else {
                return;
            };
            spawn(async move {
                // The offset's round trip through the store's `f32` keeps sub-pixel
                // noise from re-scrolling an element the user just scrolled; a real
                // difference is at least a fraction of a row.
                if let Ok(offset) = event.get_scroll_offset().await
                    && (offset.y - f64::from(scroll_top)).abs() > 0.001
                {
                    let _ = event
                        .scroll(
                            PixelsVector2D::new(0.0, f64::from(scroll_top)),
                            ScrollBehavior::Instant,
                        )
                        .await;
                }
            });
        },
    ));
}
