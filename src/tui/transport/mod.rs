//! The Transport tab: the adventures in the two groups of the Routes tab at the left, and at the
//! right the outbound trip and the return trip of the selected adventure. `f` searches a trip
//! with Transitous, the picker stores one, `x` removes it, and `od` and `ol` open bahn.de and
//! l.de.

pub(crate) mod app;
pub(crate) mod draw;
pub(crate) mod format;
mod help;
pub(crate) mod keys;
mod when;
