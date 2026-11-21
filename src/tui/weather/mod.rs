//! The Weather tab: the places on the left, and the forecast of the selected place on the right.

pub(crate) mod app;
pub(crate) mod draw;
pub(crate) mod format;
mod help;
pub(crate) mod keys;
pub(crate) mod mouse;

pub(crate) use crate::tui::{frame, tabs};
