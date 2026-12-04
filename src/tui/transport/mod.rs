//! The Transport tab: the search and the saved transports at the left, and at the right the
//! results or the way there and the way back of the selected transport. `s` searches a trip with
//! Transitous, `a` saves one, `R` searches the way back, `x` removes a transport, and `od` and
//! `ol` open bahn.de and l.de.

pub(crate) mod app;
pub(crate) mod draw;
pub(crate) mod format;
mod help;
pub(crate) mod keys;
mod when;
