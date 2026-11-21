//! The Gear tab: the closet and the lists on the left, and the content of the selected entry on
//! the right.

pub(crate) mod app;
mod colors;
pub(crate) mod draw;
mod format;
mod help;
pub(crate) mod keys;
pub(crate) mod mouse;

pub(crate) use crate::tui::{frame, pictures, tabs};
