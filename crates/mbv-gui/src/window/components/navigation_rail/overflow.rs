//! The rail's overflow (`add-miniview-navigation-rail` design D4): the slots a
//! height holds, the window a section count, slot count and pin count give, and
//! the row one set paints.
//!
//! Both are pure. A height in CSS pixels, three counts and a set index go in;
//! numbers, a rail order and a mark placement come out. No function reads a
//! layout, holds a signal, or names a destination: the rail's sections are an
//! ordered list of [`RailSection`] carrying a caller-chosen identity key, so the
//! paint above it decides what a section is and this module only decides what
//! the user sees.
//!
//! Two rules shape the arithmetic. The rail's slots are a third of its height,
//! held between [`SLOT_MIN_PX`] and [`SLOT_MAX_PX`], so a tall rail gains slots
//! and a short one keeps two. And when the sections outgrow the slots, the last
//! slot becomes the overflow button, the pinned sections keep the first slots,
//! and each set holds a slice of the rest.

use mbv_emby_model::saturating_i64_from_f64;

/// The shortest slot the rail paints, in CSS pixels (design D4).
const SLOT_MIN_PX: f32 = 28.0;

/// The tallest slot the rail paints, in CSS pixels (design D4).
const SLOT_MAX_PX: f32 = 46.0;

/// The height the divider between the pinned and the rotating sections takes,
/// in CSS pixels, which comes off the rail's height before the slots are
/// counted (design D4).
const DIVIDER_PX: f32 = 1.0;

/// The fewest slots the rail paints (design D4): a row is at least 56 px tall,
/// so two slots always have room.
const SLOTS_MIN: usize = 2;

/// The slots a rail `height` CSS pixels tall holds (design D4; spec *Overflow
/// stays inside the rail*).
#[must_use]
pub fn slots(height: f32) -> usize {
    let room = (height - DIVIDER_PX).max(0.0);
    let slot = (room / 3.0).clamp(SLOT_MIN_PX, SLOT_MAX_PX);
    let fit = (room / slot).floor();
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

#[cfg(test)]
mod tests;
