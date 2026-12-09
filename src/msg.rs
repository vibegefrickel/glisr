//! `Msg`: what the background tasks send to the TUI loop over one `mpsc::UnboundedSender`. A
//! task never touches the app state.

use crate::{
    areas::{self, Stamp},
    geo::{reverse::ClosestName, search::Hit},
    map::{MapPicture, MapSpec},
    meteo::route,
    model::{AdventureId, Fetched, Forecast, PlaceId, TrackDraft, TrackKind},
    pois,
    tracks::{import::Loaded, merge::Overlaps, shape::Shapes},
    transit::{Plan, Search},
};

/// The error is the text of the error chain (`{error:#}`), so the loop can clone and show a
/// message.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Msg {
    /// A fetch of all places ended: the forecasts in the order of the places and the places that
    /// dropped out, or the error.
    ForecastsFetched(Result<Fetched, String>),
    /// The fetch of all places with this number ended, after its `ForecastsFetched`. The next
    /// fetch can start. The end of an older fetch changes nothing.
    FetchEnded(u64),
    /// A search ended. `query` is the text that the user typed, so the loop can drop an old answer.
    SearchFinished {
        query: String,
        result: Result<Vec<Hit>, String>,
    },
    /// The place search of `ob` in the Routes tab ended. `query` is the typed name, so the
    /// loop can drop an old answer.
    PlacesFound {
        query: String,
        result: Result<Vec<Hit>, String>,
    },
    /// A reverse lookup ended: the closest name of the place `id`, or the error.
    NameFound {
        id: PlaceId,
        result: Result<ClosestName, String>,
    },
    /// The load of the GPX files of the adventure `id` ended: the shapes, and the error of each
    /// track that does not load. The adventure can be out of view by now.
    ShapesLoaded { id: AdventureId, shapes: Shapes },
    /// The task of the map picture of `spec` ended: the picture with the tiles and the tracks,
    /// or the error when no tile came.
    MapRendered {
        spec: MapSpec,
        result: Result<MapPicture, String>,
    },
    /// The read of the GPX file of `:import` and its join with the stored track ended: the question
    /// or the track to save, the notes of the elevations and the stored track that the join
    /// saw, or the error. One import runs at a time.
    ImportLoaded(Result<Box<Loaded>, String>),
    /// The stats and the region of the track of `:import` are ready, or the error.
    ImportDrafted(Result<Box<TrackDraft>, String>),
    /// The search of the Transport tab ended: the itineraries of Transitous, or the error. One
    /// search runs at a time.
    TripsFound {
        search: Box<Search>,
        result: Result<Plan, String>,
    },
    /// A lookup of the Transport tab ended: the stations and places of a name from the geocoder
    /// of Transitous, or the stops near the track end for `gt` from its stop search, or the
    /// error. Only the answer of the waiting lookup (`App::lookup`) counts.
    TransportPlacesFound {
        query: String,
        result: Result<Vec<Hit>, String>,
    },
    /// The fetch of the protected areas along the track of `kind` of the adventure `id` ended.
    /// `stamp` names the track at the start, so the loop drops the result for a changed track.
    AreasFetched {
        id: AdventureId,
        kind: TrackKind,
        stamp: Stamp,
        result: Result<areas::Fetched, String>,
    },
    /// The fetch of the POIs along the track of `kind` of the adventure `id` ended. `stamp`
    /// names the track at the start, as in `AreasFetched`.
    PoisFetched {
        id: AdventureId,
        kind: TrackKind,
        stamp: Stamp,
        result: Result<pois::Fetched, String>,
    },
    /// The fetch of the daily forecast at the start of the track of the adventure `id` ended.
    /// `stamp` names the days and the start point at the start, so the loop drops the result
    /// for a changed adventure.
    RouteForecastFetched {
        id: AdventureId,
        stamp: route::Stamp,
        result: Result<Forecast, String>,
    },
    /// The task of `:sheet` wrote the sheet of an adventure: the path of its PDF file, or the
    /// error.
    SheetWritten(Result<std::path::PathBuf, String>),
    /// The task of the question of `:merge` read the overlap of the lines of `from` and `into`,
    /// or the error.
    MergeOverlapRead {
        from: AdventureId,
        into: AdventureId,
        result: Result<Overlaps, String>,
    },
    /// The task of `:merge` merged `from` into `into`, or the error. `names` are the names of
    /// both at the start of the merge, for the message row.
    Merged {
        from: AdventureId,
        into: AdventureId,
        names: (String, String),
        result: Result<(), String>,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Place;

    #[test]
    fn a_message_can_be_cloned_and_compared() {
        let place = Place {
            latitude: 48.771,
            longitude: 9.882,
            name: None,
            country: None,
            starred: false,
        };
        let failed = Msg::ForecastsFetched(Err("no network".to_owned()));
        assert_eq!(failed.clone(), failed);
        let search = Msg::SearchFinished {
            query: "Leipzig".to_owned(),
            result: Ok(Vec::new()),
        };
        assert_ne!(search, failed);
        let name = Msg::NameFound {
            id: place.id(),
            result: Err("no town".to_owned()),
        };
        assert_ne!(name, search);
        assert_ne!(Msg::FetchEnded(1), name);
    }
}
