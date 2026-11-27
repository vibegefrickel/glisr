//! The texts of the Routes tab: the dates of an adventure, its days, the second row of its
//! entry and the departures of its trips.

use jiff::{civil::Date, tz::TimeZone};

use crate::{
    areas::sections,
    model::{Adventure, AreaSection, Stats, Status, TrackKind, Trip},
    tracks::summary,
    tui::transport::format::{clock, day},
};

/// The dates as short as they stay clear: `18 May 2026`, `18–20 May 2026`,
/// `30 May – 2 Jun 2026` or `30 Dec 2026 – 2 Jan 2027`. `no date` without a start date.
pub(crate) fn dates(start: Option<Date>, end: Option<Date>) -> String {
    let Some(start) = start else {
        return "no date".to_owned();
    };
    let day = |date: Date, pattern: &str| date.strftime(pattern).to_string();
    match end.filter(|&end| end > start) {
        None => day(start, "%-d %b %Y"),
        Some(end) if end.year() != start.year() => {
            format!("{} – {}", day(start, "%-d %b %Y"), day(end, "%-d %b %Y"))
        }
        Some(end) if end.month() != start.month() => {
            format!("{} – {}", day(start, "%-d %b"), day(end, "%-d %b %Y"))
        }
        Some(end) => format!("{}–{}", start.day(), day(end, "%-d %b %Y")),
    }
}

/// The days from the start date to the end date, both included: `1 day`, `3 days`. `None`
/// without both dates.
pub(crate) fn days(adventure: &Adventure) -> Option<String> {
    let (start, end) = (adventure.start_date?, adventure.end_date?);
    let count = start.until(end).ok()?.get_days().max(0) + 1;
    Some(if count == 1 {
        "1 day".to_owned()
    } else {
        format!("{count} days")
    })
}

/// The second row of an entry. A done adventure shows the distance, the ascent and the days of
/// its tracked track, a planned adventure its date and the distance of its planned track.
pub(crate) fn second_row(adventure: &Adventure) -> String {
    let (kind, first) = match adventure.status {
        Status::Done => (TrackKind::Tracked, None),
        Status::Planned => (
            TrackKind::Planned,
            Some(dates(adventure.start_date, adventure.end_date)),
        ),
    };
    let track = adventure
        .track(kind)
        .or_else(|| adventure.tracks.first())
        .map(|track| {
            let stats = &track.stats;
            format!(
                "{:.1} km · ↑{} m",
                f64::from(stats.distance_m) / 1000.0,
                stats.ascent_m
            )
        });
    let days = (adventure.status == Status::Done)
        .then(|| days(adventure))
        .flatten();
    first
        .into_iter()
        .chain(track)
        .chain(days)
        .collect::<Vec<_>>()
        .join(" · ")
}

/// The stats row of one track in the header: `tracked  174.8 km · ↑3611 m ↓3390 m · 41:20 h,
/// moving 33:05 h · 2 areas, 6.1 km`. The heights stay out, because the heading of the profile
/// shows them.
pub(crate) fn track_row(kind: TrackKind, adventure: &Adventure) -> Option<String> {
    let track = adventure.track(kind)?;
    let stats = Stats {
        lowest_m: None,
        highest_m: None,
        ..track.stats
    };
    let areas = area_stats(&track.areas).map_or_else(String::new, |text| format!(" · {text}"));
    Some(format!("{:<7}  {}{areas}", kind.key(), summary(&stats)))
}

/// The row of the trips in the header: `out Mon 18 May 06:12 Leipzig Hbf · back Wed 20 May
/// 16:48 Blankenstein`, with the departure and the start place of each stored trip. `None`
/// without a trip.
pub(crate) fn trips_row(
    outbound: Option<&Trip>,
    back: Option<&Trip>,
    zone: &TimeZone,
) -> Option<String> {
    let departure = |word: &str, trip: &Trip| {
        let at = trip.itinerary.departure;
        format!(
            "{word} {} {} {}",
            day(at, zone),
            clock(at, zone),
            trip.origin
        )
    };
    let parts: Vec<String> = [
        outbound.map(|trip| departure("out", trip)),
        back.map(|trip| departure("back", trip)),
    ]
    .into_iter()
    .flatten()
    .collect();
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// `2 areas, 6.1 km`: the number of the areas and the km of the track inside them. `None`
/// without an area.
pub(crate) fn area_stats(areas: &[AreaSection]) -> Option<String> {
    let (count, inside_m) = sections::summary(areas);
    let noun = if count == 1 { "area" } else { "areas" };
    (count > 0).then(|| format!("{count} {noun}, {}", kilometres(inside_m)))
}

/// Metres as km with one decimal: `6.1 km`.
pub(crate) fn kilometres(metres: u32) -> String {
    format!("{:.1} km", f64::from(metres) / 1000.0)
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;
    use crate::model::{AdventureId, Coordinate, Track};

    fn track(kind: TrackKind, distance_m: u32) -> Track {
        let at = Coordinate {
            latitude: 50.0,
            longitude: 10.0,
        };
        Track {
            kind,
            file_names: Vec::new(),
            areas: Vec::new(),
            pois: Vec::new(),
            stats: Stats {
                distance_m,
                ascent_m: 980,
                descent_m: 950,
                lowest_m: None,
                highest_m: None,
                total_s: None,
                moving_s: None,
                start: at,
                end: at,
                south_west: at,
                north_east: at,
            },
        }
    }

    fn adventure(status: Status, start: Option<Date>, end: Option<Date>) -> Adventure {
        Adventure {
            id: AdventureId(1),
            name: "Ridge".to_owned(),
            status,
            start_date: start,
            end_date: end,
            region: None,
            notes: String::new(),
            post_notes: String::new(),
            links: Vec::new(),
            outdooractive_url: None,
            map_layer: crate::model::MapLayer::default(),
            list_id: None,
            tracks: vec![
                track(TrackKind::Planned, 60_000),
                track(TrackKind::Tracked, 62_149),
            ],
        }
    }

    #[test]
    fn the_dates_are_as_short_as_they_stay_clear() {
        let (may, june) = (date(2026, 5, 18), date(2026, 6, 2));
        assert_eq!(dates(None, None), "no date");
        assert_eq!(dates(Some(may), None), "18 May 2026");
        assert_eq!(dates(Some(may), Some(may)), "18 May 2026");
        assert_eq!(dates(Some(may), Some(date(2026, 5, 20))), "18–20 May 2026");
        assert_eq!(dates(Some(may), Some(june)), "18 May – 2 Jun 2026");
        assert_eq!(
            dates(Some(date(2026, 12, 30)), Some(date(2027, 1, 2))),
            "30 Dec 2026 – 2 Jan 2027"
        );
    }

    #[test]
    fn a_done_entry_shows_its_tracked_stats_and_days() {
        let done = adventure(Status::Done, Some(date(2026, 4, 3)), Some(date(2026, 4, 5)));
        assert_eq!(second_row(&done), "62.1 km · ↑980 m · 3 days");
        let one_day = adventure(Status::Done, Some(date(2026, 4, 3)), Some(date(2026, 4, 3)));
        assert_eq!(days(&one_day).as_deref(), Some("1 day"));
    }

    #[test]
    fn a_planned_entry_shows_its_date_and_its_planned_distance() {
        let planned = adventure(Status::Planned, Some(date(2026, 6, 14)), None);
        assert_eq!(second_row(&planned), "14 Jun 2026 · 60.0 km · ↑980 m");
        let mut bare = adventure(Status::Planned, None, None);
        bare.tracks.clear();
        assert_eq!(second_row(&bare), "no date");
    }

    #[test]
    fn a_track_row_names_its_kind() {
        let done = adventure(Status::Done, None, None);
        assert_eq!(
            track_row(TrackKind::Tracked, &done).as_deref(),
            Some("tracked  62.1 km · ↑980 m ↓950 m")
        );
        let mut bare = done;
        bare.tracks.clear();
        assert_eq!(track_row(TrackKind::Planned, &bare), None);
    }

    #[test]
    fn a_track_row_counts_its_areas_and_the_km_inside() {
        let mut done = adventure(Status::Done, None, None);
        let section = |name: &str, from_m: u32, to_m: u32| AreaSection {
            source: crate::model::AreaSource::Bfn,
            class: crate::model::AreaClass::Naturschutzgebiet,
            name: name.to_owned(),
            area_id: format!("NSG-{name}"),
            from_m,
            to_m,
        };
        done.tracks[1].areas = vec![section("Invented Moor", 41_200, 44_000)];
        assert_eq!(
            track_row(TrackKind::Tracked, &done).as_deref(),
            Some("tracked  62.1 km · ↑980 m ↓950 m · 1 area, 2.8 km")
        );
        done.tracks[1]
            .areas
            .push(section("Invented Fen", 50_000, 53_300));
        assert_eq!(
            area_stats(&done.tracks[1].areas).as_deref(),
            Some("2 areas, 6.1 km")
        );
        assert_eq!(area_stats(&[]), None);
    }

    fn trip(direction: crate::model::Direction, origin: &str, departure: &str) -> Trip {
        let departure: jiff::Timestamp = departure.parse().unwrap();
        Trip {
            adventure: AdventureId(1),
            direction,
            origin: origin.to_owned(),
            destination: "Fernhill".to_owned(),
            itinerary: crate::model::Itinerary {
                departure,
                arrival: departure,
                transfers: 0,
                legs: Vec::new(),
            },
            fetched_at: departure,
        }
    }

    #[test]
    fn the_trips_row_shows_each_departure_with_its_start_place() {
        use crate::model::Direction::{Outbound, Return};
        let zone = TimeZone::UTC;
        let out = trip(Outbound, "Ashford Hbf", "2026-05-18T05:12:00Z");
        let back = trip(Return, "Fernhill", "2026-05-20T16:48:00Z");
        assert_eq!(trips_row(None, None, &zone), None);
        assert_eq!(
            trips_row(Some(&out), Some(&back), &zone).as_deref(),
            Some("out Mon 18 May 05:12 Ashford Hbf · back Wed 20 May 16:48 Fernhill")
        );
        assert_eq!(
            trips_row(None, Some(&back), &zone).as_deref(),
            Some("back Wed 20 May 16:48 Fernhill")
        );
        assert_eq!(
            trips_row(Some(&out), None, &zone).as_deref(),
            Some("out Mon 18 May 05:12 Ashford Hbf")
        );
    }
}
