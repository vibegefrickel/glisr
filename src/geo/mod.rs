//! The place search of Open-Meteo and the reverse lookup of Nominatim (OpenStreetMap), which
//! gives the closest name for coordinates. `add` and `list` are the commands `glisr weather add`
//! and `glisr weather list`.

pub(crate) mod add;
pub(crate) mod coordinates;
pub(crate) mod list;
pub(crate) mod reverse;
pub(crate) mod search;
