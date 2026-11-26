//! The Routes tab: the adventures in two groups at the left, and at the right the header, the
//! map of the tracks on the tiles of OSM Standard, basemap.de or CyclOSM (or in braille), the elevation
//! profile, the notes and the links of the selected adventure. The keys of the tab add, rename,
//! date and remove an adventure, edit its notes and links, and open brouter-web and
//! Outdooractive. `i` and `glisr route import` add the tracks.

pub(crate) mod app;
mod dates;
pub(crate) mod draw;
mod format;
mod help;
pub(crate) mod keys;
mod mouse;
mod path;
