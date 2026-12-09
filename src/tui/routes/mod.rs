//! The Routes tab: the adventures in two groups at the left. At the right it shows the header,
//! the map of the tracks, the elevation profile, the notes and the links of the selected
//! adventure. The map uses the tiles of OSM Standard, CyclOSM or TopPlusOpen, or braille dots. The
//! keys of the tab add, rename, date and remove an adventure, edit its notes and links, and open
//! brouter-web and Outdooractive. `:import` and `glisr route import` add the tracks.

pub(crate) mod app;
pub(crate) mod dates;
pub(crate) mod draw;
pub(crate) mod format;
mod help;
pub(crate) mod keys;
mod mouse;
mod path;
