//! The Routes tab: the adventures in two groups at the left, and at the right the header, the
//! map of the tracks on the tiles of OpenTopoMap or CyclOSM (or in braille), the elevation
//! profile, the notes and the links of the selected adventure. The tab reads only.
//! `glisr route import` adds the tracks.

pub(crate) mod app;
pub(crate) mod draw;
mod format;
mod help;
pub(crate) mod keys;
mod mouse;
