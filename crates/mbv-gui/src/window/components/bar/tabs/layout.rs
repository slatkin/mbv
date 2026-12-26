//! The top bar's tab layout (`gui-library-tab-bar` design, *Layout
//! calculation*): a pure function that picks which destination tabs paint, how
//! their names paint, and which tabs move into the "+N" menu. It keeps nothing
//! between calls, so the same width gives the same layout every time.
//!
//! The function tries five steps in order and returns the first that fits.
//! Widths are in CSS pixels. A named tab is its icon, its name, and its padding.
//! An icon tab is its icon and its padding alone.

#[cfg(test)]
mod tests;

/// The width of an icon-only tab: its 18 px icon and its padding.
pub const ICON_TAB: f32 = 32.0;

/// The width a named tab adds to its name: its padding, its 18 px icon, the gap
/// before the name, and the padding after it.
pub const NAMED_TAB_CHROME: f32 = 38.0;

/// The gap between two tabs, and between the last tab and the "+N" button.
pub const TAB_GAP: f32 = 2.0;

/// The width of the "+N" button. It holds two digits, so its width does not
/// change with the count.
pub const MORE_BUTTON: f32 = 48.0;

/// The least room a cut name gets. With less room, the current tab paints its
/// icon alone.
pub const MIN_CUT_NAME: f32 = 24.0;

/// One destination's name width, at the two weights a tab paints.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NameWidth {
    /// The width at weight 500, the weight of a tab that is not current.
    pub rest: f32,
    /// The width at weight 600, the weight of the current tab.
    pub current: f32,
}

/// How the tabs paint their names.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TabNames {
    /// Every visible tab shows its name.
    All,
    /// Only the current tab shows its name. Other tabs show their icon.
    Current,
    /// The current tab shows its name cut to this width. Other tabs show their
    /// icon.
    CurrentCut(f32),
    /// Every visible tab shows its icon alone.
    None,
}

/// The result of the layout.
#[derive(Debug, Clone, PartialEq)]
pub struct TabLayout {
    /// The tabs that paint, in paint order. A current tab that is not among the
    /// first tabs that fit takes the last place.
    pub visible: Vec<usize>,
    /// The tabs in the "+N" menu, in library order.
    pub hidden: Vec<usize>,
    /// How the visible tabs paint their names.
    pub names: TabNames,
}

/// The layout of `names` in `avail` CSS pixels, with `current` as the current
/// tab. A width of zero or less is a bar that is not measured yet: every tab
/// paints its icon alone.
#[must_use]
pub fn tab_layout(avail: f32, names: &[NameWidth], current: Option<usize>) -> TabLayout {
    let count = names.len();
    if avail <= 0.0 {
        return shown((0..count).collect(), TabNames::None, count);
    }
    // Step 2: every tab with its name.
    let all: Vec<f32> = names.iter().map(|name| named(name.rest)).collect();
    if fits(&all, false, avail) {
        return shown((0..count).collect(), TabNames::All, count);
    }
    // Step 3: every tab, with the current tab's name only.
    let every = (0..count).collect::<Vec<usize>>();
    let current_only = widths(names, &every, current);
    if fits(&current_only, false, avail) {
        return shown(every, TabNames::Current, count);
    }
    // Step 4: the first k tabs and the "+N" button, for k from the most down.
    for k in (1..count).rev() {
        let visible = first_slots(k, current);
        let slot_widths = widths(names, &visible, current);
        if fits(&slot_widths, true, avail) {
            return shown(visible, TabNames::Current, count);
        }
    }
    // Step 5: the current tab (or the first) and the "+N" button, with its name
    // cut to the room left.
    let Some(current) = current else {
        return shown(vec![0], TabNames::None, count);
    };
    let more = count > 1;
    let reserved = NAMED_TAB_CHROME + if more { TAB_GAP + MORE_BUTTON } else { 0.0 };
    let room = avail - reserved;
    let cut = if room >= MIN_CUT_NAME {
        TabNames::CurrentCut(room)
    } else {
        TabNames::None
    };
    shown(vec![current], cut, count)
}

/// The width of a named tab whose name is `name` wide, rounded up to whole
/// pixels.
fn named(name: f32) -> f32 {
    NAMED_TAB_CHROME + name.ceil()
}

/// Whether tabs of these widths fit `avail`, with the "+N" button when `more`.
fn fits(tab_widths: &[f32], more: bool, avail: f32) -> bool {
    row_width(tab_widths, more) <= avail
}

/// The width a row of tabs of these widths takes: the tabs, one gap between each
/// pair of neighbours, and the "+N" button with its gap when `more`.
pub(super) fn row_width(tab_widths: &[f32], more: bool) -> f32 {
    let tabs: f32 = tab_widths.iter().sum();
    // One gap between each pair of neighbouring tabs: every tab after the first.
    let gaps: f32 = tab_widths.iter().skip(1).map(|_| TAB_GAP).sum();
    let button = if more { TAB_GAP + MORE_BUTTON } else { 0.0 };
    tabs + gaps + button
}

/// The widths of the `visible` tabs: the current tab named at its current
/// weight, and every other tab an icon.
fn widths(names: &[NameWidth], visible: &[usize], current: Option<usize>) -> Vec<f32> {
    visible
        .iter()
        .map(|&index| match (current, names.get(index)) {
            (Some(current), Some(name)) if current == index => named(name.current),
            _ => ICON_TAB,
        })
        .collect()
}

/// The tabs step 4 shows for `k` slots: the first `k - 1` tabs, then the current
/// tab when it is not among the first `k`. Without a current tab, the first `k`.
fn first_slots(k: usize, current: Option<usize>) -> Vec<usize> {
    match current {
        Some(current) if current >= k => (0..k - 1).chain(std::iter::once(current)).collect(),
        _ => (0..k).collect(),
    }
}

/// The layout that shows `visible` with `names`, and moves the rest into the
/// menu in library order.
fn shown(visible: Vec<usize>, names: TabNames, count: usize) -> TabLayout {
    let hidden = (0..count)
        .filter(|index| !visible.contains(index))
        .collect();
    TabLayout {
        visible,
        hidden,
        names,
    }
}
