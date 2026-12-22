//! The rail's overflow (`add-miniview-navigation-rail` design D4): the slots a
//! height holds, the window a section count, slot count and pin count give, and
//! the row one set paints.
//!
//! All three are pure. A height in CSS pixels, three counts and a set index go
//! in; numbers, a rail order and a mark placement come out. No function reads a
//! layout, holds a signal, or names a destination: the rail's sections are an
//! ordered list of [`RailSection`] carrying a caller-chosen identity key, so the
//! paint above it decides what a section is and this module only decides what
//! the user sees.
//!
//! Three rules shape the arithmetic. The rail's slots take the Queue header
//! bar's height — the row the rail leads — narrowed to a third of the rail
//! while fewer than three of those fit, so a slot and the bar beside it cannot
//! drift apart. When the sections outgrow the slots, the last slot becomes the
//! overflow button, the pinned sections keep the first slots, and each set holds
//! a slice of the rest. And the rail order puts the pins first, in the order the
//! user pinned them, so the current mark is a lookup of the shown section.

use mbv_emby_model::saturating_i64_from_f64;

use crate::window::chrome::QUEUE_HEADER_HEIGHT_PX;

/// The shortest slot the rail paints, in CSS pixels (design D4): the height it
/// narrows to while fewer than three full slots fit.
const SLOT_MIN_PX: f32 = 28.0;

/// The tallest slot the rail paints, in CSS pixels (design D4): the Queue header
/// bar's height, the row the rail leads, so a button and that bar share one
/// size. [`crate::window::chrome`] writes it for the stylesheet too.
const SLOT_FULL_PX: f32 = QUEUE_HEADER_HEIGHT_PX;

/// The height the divider between the pinned and the rotating sections takes,
/// in CSS pixels, which comes off the rail's height before the slots are
/// counted (design D4).
const DIVIDER_PX: f32 = 1.0;

/// The fewest slots the rail paints (design D4): a row is at least 56 px tall,
/// so two slots always have room.
const SLOTS_MIN: usize = 2;

/// The height one slot takes in a rail `height` CSS pixels tall (design D4; spec
/// *Overflow stays inside the rail*): the Queue header bar's height while three
/// of those fit, and a third of the rail while fewer do — the rule that keeps
/// the rail usable on a short row.
#[must_use]
pub fn slot_height(height: f32) -> f32 {
    let room = (height - DIVIDER_PX).max(0.0);
    if room >= SLOT_FULL_PX * 3.0 {
        SLOT_FULL_PX
    } else {
        (room / 3.0).max(SLOT_MIN_PX)
    }
}

/// The slots a rail `height` CSS pixels tall holds (design D4; spec *Overflow
/// stays inside the rail*).
#[must_use]
pub fn slots(height: f32) -> usize {
    let room = (height - DIVIDER_PX).max(0.0);
    let fit = (room / slot_height(height)).floor();
    usize::try_from(saturating_i64_from_f64(f64::from(fit)))
        .unwrap_or(SLOTS_MIN)
        .max(SLOTS_MIN)
}

/// The rail's window (design D4; spec *Overflow stays inside the rail*).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RailWindow {
    /// The pinned sections that show, the first of the pins in the order the
    /// user pinned them.
    pub pinned: usize,
    /// The rotating sections one set holds.
    pub per_set: usize,
    /// The sets the rotating sections take.
    pub sets: usize,
}

/// The window `sections` sections, `slots` slots and `pins` pins make (design
/// D4; spec *Overflow stays inside the rail*): the pinned sections that show,
/// the other sections one set holds, and the sets the rest takes.
///
/// While `sections` fits `slots`, every section shows in one set. Otherwise the
/// last slot is the overflow button, `P = min(pins, slots - 2)` pinned sections
/// show, each set holds `slots - 1 - P` others, and the rest takes as many sets
/// as that number divides it into, rounded up. With two slots no pin is fixed
/// and each set holds one section, so every section stays reachable.
#[must_use]
pub fn window(sections: usize, slots: usize, pins: usize) -> RailWindow {
    if sections <= slots {
        return RailWindow {
            pinned: pins,
            per_set: sections.saturating_sub(pins),
            sets: 1,
        };
    }
    let pinned = pins.min(slots.saturating_sub(2));
    let per_set = slots.saturating_sub(1).saturating_sub(pinned).max(1);
    let rest = sections.saturating_sub(pinned);
    RailWindow {
        pinned,
        per_set,
        sets: rest.div_ceil(per_set),
    }
}

/// One section of the rail as the paint above it lists it (design D3): the
/// section's identity, and whether the rail shows it now.
///
/// The key is the caller's: the rail never reads it beyond carrying it through,
/// so a destination tab, the Queue and Playlists compare and paint as their own
/// type names them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RailSection<K> {
    /// The section's identity, which a press on it shows.
    pub key: K,
    /// Whether the rail shows this section now.
    pub current: bool,
}

/// Where the current section's mark paints (spec *The rail marks the shown
/// section*).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RailMark {
    /// On the section at this index of [`RailRow::shown`].
    Section(usize),
    /// On the overflow button: the current section is in a set that is not
    /// shown, or is a pinned section that did not fit.
    Overflow,
    /// Nowhere, because no section of the rail shows.
    None,
}

/// The rail's row (design D3, D4): the sections one set shows, in rail order,
/// and where the current mark paints.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RailRow<K> {
    /// The section keys that show, in rail order: the pinned run first, then
    /// the set's rotating sections.
    pub shown: Vec<K>,
    /// The leading entries of `shown` the user pinned: each paints a pin mark,
    /// and the divider follows the last of them when there are any.
    pub pinned: usize,
    /// The set the row paints, held within the sets that exist.
    pub set: usize,
    /// Whether the last slot is the overflow button, because the sections take
    /// more than one set.
    pub overflow: bool,
    /// Where the current mark paints.
    pub mark: RailMark,
}

/// The rail's row for `set` (design D4; spec *Overflow stays inside the rail*
/// and *The rail marks the shown section*).
///
/// The rail order is the pins in the order the user pinned them, then the
/// sections in section order. The window's pinned count of them shows as one
/// run, the set's slice of what follows places behind it, and `set` past the
/// last set paints the last set. A pin past the shown run therefore leads the
/// rotating sections, and a pin whose section is not listed shows nothing. The
/// mark paints on the shown section, on the overflow button when the current
/// section is out of view, and nowhere when no section is current.
#[must_use]
pub fn rail_row<K: Clone + PartialEq>(
    sections: &[RailSection<K>],
    pins: &[K],
    window: RailWindow,
    set: usize,
) -> RailRow<K> {
    let mut ordered: Vec<&RailSection<K>> = pins
        .iter()
        .filter_map(|pin| sections.iter().find(|section| section.key == *pin))
        .collect();
    let pinned_run = ordered.len();
    ordered.extend(
        sections
            .iter()
            .filter(|section| !pins.contains(&section.key)),
    );
    let pinned = window.pinned.min(pinned_run);
    let set = set.min(window.sets.saturating_sub(1));
    let start = pinned.saturating_add(set.saturating_mul(window.per_set));
    let mut shown: Vec<K> = ordered
        .iter()
        .take(pinned)
        .map(|section| section.key.clone())
        .collect();
    shown.extend(
        ordered
            .iter()
            .skip(start)
            .take(window.per_set)
            .map(|section| section.key.clone()),
    );
    let overflow = window.sets > 1;
    let mark = match sections.iter().find(|section| section.current) {
        None => RailMark::None,
        Some(current) => match shown.iter().position(|key| *key == current.key) {
            Some(index) => RailMark::Section(index),
            None if overflow => RailMark::Overflow,
            None => RailMark::None,
        },
    };
    RailRow {
        shown,
        pinned,
        set,
        overflow,
        mark,
    }
}

#[cfg(test)]
mod tests;
