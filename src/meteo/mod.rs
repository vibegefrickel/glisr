//! The Open-Meteo forecast request, its parse, the fetch with its cache files, the forecast at
//! the start of a route, the WMO code table and the embedded weather pictures.

pub(crate) mod cache;
pub(crate) mod codes;
pub(crate) mod forecast;
pub(crate) mod pictures;
pub(crate) mod route;
pub(crate) mod update;
