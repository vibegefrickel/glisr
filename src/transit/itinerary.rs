//! The itinerary of the MOTIS 2 API of Transitous, read from the received JSON. The store keeps
//! the JSON as it is and reads the legs again with this module.

use anyhow::{Context, Result};
use jiff::Timestamp;
use serde::Deserialize;

use crate::model::{Coordinate, Itinerary, Leg, TransitStop};

/// The fields of an itinerary that glisr shows. The JSON has many more, and serde skips them.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ItineraryJson {
    start_time: Timestamp,
    end_time: Timestamp,
    transfers: u32,
    legs: Vec<LegJson>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LegJson {
    mode: String,
    from: PlaceJson,
    to: PlaceJson,
    start_time: Timestamp,
    end_time: Timestamp,
    /// The time of the timetable. `start_time` holds the delay of a ride with live data.
    scheduled_start_time: Option<Timestamp>,
    scheduled_end_time: Option<Timestamp>,
    display_name: Option<String>,
    route_short_name: Option<String>,
}

#[derive(Deserialize)]
struct PlaceJson {
    name: String,
    lat: Option<f64>,
    lon: Option<f64>,
    /// The platform of a train station, if the feed has one.
    track: Option<String>,
    /// The DELFI feed puts the bay of a bus or a tram here, for example `Steig 3B`, sometimes
    /// after the name of the stop.
    description: Option<String>,
}

/// Reads one itinerary of the answer.
pub(crate) fn from_value(value: serde_json::Value) -> Result<Itinerary> {
    let json: ItineraryJson = serde_json::from_value(value).context("read the itinerary")?;
    Ok(convert(json))
}

/// Reads the stored JSON of a trip.
pub(crate) fn from_text(text: &str) -> Result<Itinerary> {
    let json: ItineraryJson = serde_json::from_str(text).context("read the stored itinerary")?;
    Ok(convert(json))
}

/// The times of the timetable, without a delay: bahn.de lists a train by its time in the
/// timetable, and a second search of the same connection with another delay is still the same
/// connection.
fn convert(json: ItineraryJson) -> Itinerary {
    let legs: Vec<Leg> = json.legs.into_iter().map(leg).collect();
    Itinerary {
        departure: legs
            .first()
            .map_or(json.start_time, |first| first.departure),
        arrival: legs.last().map_or(json.end_time, |last| last.arrival),
        transfers: json.transfers,
        legs,
    }
}

/// A walk has no line. A ride takes the display name, else the short name of the route.
fn leg(json: LegJson) -> Leg {
    let line = if json.mode == "WALK" {
        None
    } else {
        json.display_name
            .or(json.route_short_name)
            .filter(|line| !line.trim().is_empty())
    };
    Leg {
        mode: json.mode,
        line,
        from: stop(json.from),
        to: stop(json.to),
        departure: json.scheduled_start_time.unwrap_or(json.start_time),
        arrival: json.scheduled_end_time.unwrap_or(json.end_time),
    }
}

fn stop(place: PlaceJson) -> TransitStop {
    let platform = platform(&place);
    TransitStop {
        point: place
            .lat
            .zip(place.lon)
            .map(|(latitude, longitude)| Coordinate {
                latitude,
                longitude,
            }),
        name: place.name,
        platform,
    }
}

/// The track of a station first. Else the description, without the name of the stop in front.
/// A description that only repeats the name is no platform.
fn platform(place: &PlaceJson) -> Option<String> {
    if let Some(track) = place.track.as_deref().map(str::trim)
        && !track.is_empty()
    {
        return Some(track.to_owned());
    }
    let description = place.description.as_deref()?.trim();
    let rest = description
        .strip_prefix(place.name.as_str())
        .unwrap_or(description)
        .trim();
    (!rest.is_empty()).then(|| rest.to_owned())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn place(name: &str, track: Option<&str>, description: Option<&str>) -> PlaceJson {
        PlaceJson {
            name: name.to_owned(),
            lat: None,
            lon: None,
            track: track.map(str::to_owned),
            description: description.map(str::to_owned),
        }
    }

    fn itinerary() -> serde_json::Value {
        json!({
            "duration": 5400,
            "startTime": "2026-05-18T04:50:00Z",
            "endTime": "2026-05-18T06:20:00Z",
            "transfers": 1,
            "legs": [
                {
                    "mode": "WALK",
                    "from": { "name": "START", "lat": 51.0, "lon": 12.0 },
                    "to": { "name": "Ashford Hbf", "track": "3" },
                    "startTime": "2026-05-18T04:50:00Z",
                    "endTime": "2026-05-18T04:55:00Z",
                    "legGeometry": { "points": "abc", "precision": 6 }
                },
                {
                    "mode": "REGIONAL_RAIL",
                    "from": { "name": "Ashford Hbf", "track": "3" },
                    "to": { "name": "Brookmere", "track": " " },
                    "startTime": "2026-05-18T04:55:00Z",
                    "endTime": "2026-05-18T06:00:00Z",
                    "displayName": "RE 7",
                    "routeShortName": "RE7"
                },
                {
                    "mode": "BUS",
                    "from": { "name": "Brookmere", "description": "Brookmere Steig 2" },
                    "to": { "name": "Fernhill", "description": "Fernhill" },
                    "startTime": "2026-05-18T06:05:00Z",
                    "endTime": "2026-05-18T06:20:00Z",
                    "displayName": "",
                    "routeShortName": "312"
                }
            ]
        })
    }

    #[test]
    fn an_itinerary_reads_its_times_its_transfers_and_its_legs() {
        let read = from_value(itinerary()).unwrap();
        assert_eq!(read.departure, "2026-05-18T04:50:00Z".parse().unwrap());
        assert_eq!(read.arrival, "2026-05-18T06:20:00Z".parse().unwrap());
        assert_eq!(read.transfers, 1);
        let lines: Vec<Option<&str>> = read.legs.iter().map(|leg| leg.line.as_deref()).collect();
        assert_eq!(lines, [None, Some("RE 7"), None]);
        let platforms: Vec<Option<&str>> = read
            .legs
            .iter()
            .map(|leg| leg.from.platform.as_deref())
            .collect();
        assert_eq!(platforms, [None, Some("3"), Some("Steig 2")]);
        assert_eq!(read.legs[1].to.platform, None);
        assert_eq!(
            read.legs[0].from.point,
            Some(Coordinate {
                latitude: 51.0,
                longitude: 12.0
            })
        );
        assert_eq!(read.legs[2].to.point, None);
        assert_eq!(read.legs[2].to.platform, None);
        assert_eq!(read.legs[0].from.name, "START");
    }

    /// A delayed train: the itinerary and the leg show the time of the timetable, so the link
    /// to bahn.de finds the train, and a second search with another delay finds the same trip.
    #[test]
    fn a_delay_keeps_the_times_of_the_timetable() {
        let mut delayed = itinerary();
        let ride = &mut delayed["legs"][1];
        ride["scheduledStartTime"] = json!("2026-05-18T04:55:00Z");
        ride["scheduledEndTime"] = json!("2026-05-18T06:00:00Z");
        ride["startTime"] = json!("2026-05-18T05:02:00Z");
        ride["endTime"] = json!("2026-05-18T06:07:00Z");
        let read = from_value(delayed).unwrap();
        assert_eq!(read, from_value(itinerary()).unwrap());
        assert_eq!(
            read.legs[1].departure,
            "2026-05-18T04:55:00Z".parse().unwrap()
        );
    }

    #[test]
    fn the_stored_text_reads_the_same_itinerary() {
        let text = itinerary().to_string();
        assert_eq!(from_text(&text).unwrap(), from_value(itinerary()).unwrap());
    }

    #[test]
    fn an_itinerary_without_legs_is_an_error() {
        let error = from_value(json!({ "startTime": "2026-05-18T04:50:00Z" })).unwrap_err();
        assert!(
            format!("{error:#}").contains("read the itinerary"),
            "{error:#}"
        );
        let error = from_text("not json").unwrap_err();
        assert!(
            format!("{error:#}").contains("stored itinerary"),
            "{error:#}"
        );
    }

    #[test]
    fn the_platform_takes_the_track_else_the_rest_of_the_description() {
        assert_eq!(
            platform(&place("Ashford", Some("4a"), None)).as_deref(),
            Some("4a")
        );
        assert_eq!(
            platform(&place("Ashford", Some(""), Some("Steig 1"))).as_deref(),
            Some("Steig 1")
        );
        assert_eq!(
            platform(&place("Ashford, ZOB", None, Some("Ashford, ZOB Steig 3B"))).as_deref(),
            Some("Steig 3B")
        );
        assert_eq!(platform(&place("Ashford", None, Some(" Ashford "))), None);
        assert_eq!(platform(&place("Ashford", None, None)), None);
    }
}
