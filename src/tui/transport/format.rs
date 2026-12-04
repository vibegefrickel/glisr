//! The texts of the Transport tab: the two rows of an entry, the summary and the legs of a
//! trip, and the rows of the results. The times show in the zone of the system.

use jiff::{SignedDuration, Timestamp, civil::Date, tz::TimeZone};

use crate::model::{Itinerary, Leg, Transport, TransportKind, Trip};

/// The name that MOTIS gives the place at the start of a search, and at its end.
const START: &str = "START";
const END: &str = "END";

/// One leg of a box, in columns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LegRow {
    pub(crate) time: String,
    /// The line with its mode, or `walk 4 min`.
    pub(crate) line: String,
    /// `from → to`.
    pub(crate) stops: String,
    /// `pl. 4`, or empty.
    pub(crate) platform: String,
}

/// `06:12` in `zone`.
pub(crate) fn clock(at: Timestamp, zone: &TimeZone) -> String {
    at.to_zoned_datetime(zone.clone())
        .strftime("%H:%M")
        .to_string()
}

/// `Mon 18 May` in `zone`.
pub(crate) fn day(at: Timestamp, zone: &TimeZone) -> String {
    at.to_zoned_datetime(zone.clone())
        .strftime("%a %-d %b")
        .to_string()
}

/// The date of `at` in `zone`.
pub(crate) fn date(at: Timestamp, zone: &TimeZone) -> Date {
    at.to_zoned_datetime(zone.clone()).date()
}

/// The dates of the header: `18 May 2026`, `18 May – 20 May 2026`, or `no date`.
pub(crate) fn dates(start: Option<Date>, end: Option<Date>) -> String {
    let Some(start) = start else {
        return "no date".to_owned();
    };
    match end.filter(|&end| end > start) {
        None => start.strftime("%-d %b %Y").to_string(),
        Some(end) if end.year() == start.year() => {
            format!(
                "{} – {}",
                start.strftime("%-d %b"),
                end.strftime("%-d %b %Y")
            )
        }
        Some(end) => format!(
            "{} – {}",
            start.strftime("%-d %b %Y"),
            end.strftime("%-d %b %Y")
        ),
    }
}

/// `2:30 h`.
pub(crate) fn duration(time: SignedDuration) -> String {
    let minutes = time.as_mins().max(0);
    format!("{}:{:02} h", minutes / 60, minutes % 60)
}

/// `1 transfer`, `2 transfers` or `direct`.
pub(crate) fn transfers(count: u32) -> String {
    match count {
        0 => "direct".to_owned(),
        1 => "1 transfer".to_owned(),
        _ => format!("{count} transfers"),
    }
}

/// `Mon 18 May 06:12` in `zone`.
pub(crate) fn departure(at: Timestamp, zone: &TimeZone) -> String {
    format!("{} {}", day(at, zone), clock(at, zone))
}

/// The places of one way: `Ashford → Fernhill`.
pub(crate) fn way_places(trip: &Trip) -> String {
    format!("{} → {}", trip.origin, trip.destination)
}

/// Row 1 of an entry: `A → B` for one way, `A ⇄ B` there and back, and `A → B · C → A` back
/// from another place.
pub(crate) fn places(transport: &Transport) -> String {
    let there = &transport.there;
    match (transport.kind(), &transport.back) {
        (TransportKind::ThereAndBack, _) => format!("{} ⇄ {}", there.origin, there.destination),
        (TransportKind::BackFromAnotherPlace, Some(back)) => {
            format!("{} · {}", way_places(there), way_places(back))
        }
        _ => way_places(there),
    }
}

/// The kind in the header of a transport.
pub(crate) const fn kind(kind: TransportKind) -> &'static str {
    match kind {
        TransportKind::OneWay => "one way",
        TransportKind::ThereAndBack => "there and back",
        TransportKind::BackFromAnotherPlace => "back from another place",
    }
}

/// The row between the two boxes of a transport back from another place: `on the track:
/// Fernhill → Glenwood`. `None` for the other kinds.
pub(crate) fn gap(transport: &Transport) -> Option<String> {
    let (end, start) = transport.gap()?;
    Some(format!("on the track: {end} → {start}"))
}

/// The facts of one way in the header: `back Wed 20 May 16:00 · 2:30 h · 1 transfer`.
pub(crate) fn way_facts(word: &str, trip: &Trip, zone: &TimeZone) -> String {
    let itinerary = &trip.itinerary;
    format!(
        "{word} {} · {} · {}",
        departure(itinerary.departure, zone),
        duration(itinerary.duration()),
        transfers(itinerary.transfers)
    )
}

/// One way in a question: `Ashford → Fernhill on Mon 18 May 06:12`.
pub(crate) fn route(trip: &Trip, zone: &TimeZone) -> String {
    format!(
        "{} on {}",
        way_places(trip),
        departure(trip.itinerary.departure, zone)
    )
}

/// Row 2 of an entry: `Mon 18 May 06:12 · 2:30 h · 1 transfer` for one way, `Mon 18 May 06:12
/// · back Wed 20 May` with a way back. The name of the adventure of a linked transport shows
/// at the right edge.
pub(crate) fn second_row(transport: &Transport, zone: &TimeZone) -> String {
    let itinerary = &transport.there.itinerary;
    let start = departure(itinerary.departure, zone);
    match &transport.back {
        Some(back) => format!("{start} · back {}", day(back.itinerary.departure, zone)),
        None => format!(
            "{start} · {} · {}",
            duration(itinerary.duration()),
            transfers(itinerary.transfers)
        ),
    }
}

/// The first row of a box: `Mon 18 May 06:12 → 08:42 · 2:30 h · 1 transfer`. An arrival on
/// another day shows its day too.
pub(crate) fn summary(itinerary: &Itinerary, zone: &TimeZone) -> String {
    let (departure, arrival) = (itinerary.departure, itinerary.arrival);
    let arrival_text = if date(departure, zone) == date(arrival, zone) {
        clock(arrival, zone)
    } else {
        format!("{} {}", day(arrival, zone), clock(arrival, zone))
    };
    format!(
        "{} {} → {arrival_text} · {} · {}",
        day(departure, zone),
        clock(departure, zone),
        duration(itinerary.duration()),
        transfers(itinerary.transfers)
    )
}

/// The line with the word of its mode, when the name is only a number: `Tram 11`, `Bus 312`. A
/// ride without a name shows the mode.
pub(crate) fn line_name(leg: &Leg) -> String {
    let word = match leg.mode.as_str() {
        "TRAM" => "Tram",
        "BUS" => "Bus",
        "COACH" => "Coach",
        "SUBWAY" => "U",
        "SUBURBAN" => "S",
        "FERRY" => "Ferry",
        "FUNICULAR" => "Funicular",
        "AERIAL_LIFT" => "Lift",
        _ => "",
    };
    match leg.line.as_deref() {
        Some(line)
            if line.starts_with(|first: char| first.is_ascii_digit()) && !word.is_empty() =>
        {
            format!("{word} {line}")
        }
        Some(line) => line.to_owned(),
        None if word.is_empty() => leg.mode.to_lowercase().replace('_', " "),
        None => word.to_owned(),
    }
}

/// The columns of a leg. The places of the search show with the names of the trip, not as
/// `START` and `END`.
pub(crate) fn leg_row(leg: &Leg, origin: &str, destination: &str, zone: &TimeZone) -> LegRow {
    let name = |stop: &str| match stop {
        START => origin.to_owned(),
        END => destination.to_owned(),
        _ => stop.to_owned(),
    };
    let line = if leg.is_walk() {
        format!("walk {} min", leg.minutes())
    } else {
        line_name(leg)
    };
    LegRow {
        time: clock(leg.departure, zone),
        line,
        stops: format!("{} → {}", name(&leg.from.name), name(&leg.to.name)),
        platform: leg
            .from
            .platform
            .as_ref()
            .filter(|_| !leg.is_walk())
            .map_or_else(String::new, |platform| format!("pl. {platform}")),
    }
}

/// The label of a choice in the picker: `06:12–08:42  RE 9 · Tram 4`. A departure on another day
/// than `date` shows its day first.
pub(crate) fn choice_label(itinerary: &Itinerary, date_of_search: Date, zone: &TimeZone) -> String {
    let (departure, arrival) = (itinerary.departure, itinerary.arrival);
    let prefix = if date(departure, zone) == date_of_search {
        String::new()
    } else {
        format!("{} ", day(departure, zone))
    };
    let lines: Vec<String> = itinerary.rides().map(line_name).collect();
    let lines = if lines.is_empty() {
        "walk".to_owned()
    } else {
        lines.join(" · ")
    };
    format!(
        "{prefix}{}–{}  {lines}",
        clock(departure, zone),
        clock(arrival, zone)
    )
}

/// The detail of a choice: `2:30 h · 1 transfer`.
pub(crate) fn choice_detail(itinerary: &Itinerary) -> String {
    format!(
        "{} · {}",
        duration(itinerary.duration()),
        transfers(itinerary.transfers)
    )
}

/// The kind of transport that takes the most time of a trip, for the icon of its entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mainly {
    /// Every ride that is no bus: a train, a tram, a subway or a ferry.
    Rail,
    Bus,
    Walk,
    Mixed,
}

/// The kind that takes more than half of the minutes of `legs`. Legs without such a kind, or
/// no legs, are mixed.
pub(crate) fn mainly<'a>(legs: impl IntoIterator<Item = &'a Leg>) -> Mainly {
    let kinds = [Mainly::Rail, Mainly::Bus, Mainly::Walk];
    let mut minutes = [0_i64; 3];
    for leg in legs {
        let kind = match leg.mode.as_str() {
            _ if leg.is_walk() => 2,
            "BUS" | "COACH" => 1,
            _ => 0,
        };
        minutes[kind] += leg.minutes();
    }
    let total: i64 = minutes.iter().sum();
    kinds
        .into_iter()
        .zip(minutes)
        .find(|&(_, kind)| kind * 2 > total)
        .map_or(Mainly::Mixed, |(kind, _)| kind)
}

/// The kind of both ways of a transport, for its icon.
pub(crate) fn transport_mainly(transport: &Transport) -> Mainly {
    let back = transport.back.iter().flat_map(|back| &back.itinerary.legs);
    mainly(transport.there.itinerary.legs.iter().chain(back))
}

#[cfg(test)]
mod tests {
    use jiff::civil::date as civil_date;

    use super::*;
    use crate::model::TransitStop;

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    fn berlin() -> TimeZone {
        TimeZone::get("Europe/Berlin").unwrap()
    }

    fn leg(mode: &str, line: Option<&str>, from: &str, to: &str) -> Leg {
        Leg {
            mode: mode.to_owned(),
            line: line.map(str::to_owned),
            from: TransitStop {
                name: from.to_owned(),
                platform: Some("4".to_owned()),
                point: None,
            },
            to: TransitStop {
                name: to.to_owned(),
                platform: None,
                point: None,
            },
            departure: at("2026-05-18T04:12:00Z"),
            arrival: at("2026-05-18T04:15:30Z"),
        }
    }

    fn itinerary(legs: Vec<Leg>, arrival: &str, transfers: u32) -> Itinerary {
        Itinerary {
            departure: at("2026-05-18T04:12:00Z"),
            arrival: at(arrival),
            transfers,
            legs,
        }
    }

    #[test]
    fn the_kind_with_more_than_half_of_the_minutes_gives_the_icon() {
        let timed = |mode: &str, minutes: i64| Leg {
            arrival: at("2026-05-18T04:12:00Z") + SignedDuration::from_mins(minutes),
            ..leg(mode, None, "A", "B")
        };
        let rail = [timed("WALK", 5), timed("REGIONAL_RAIL", 108)];
        assert_eq!(mainly(&rail), Mainly::Rail);
        let tram = [timed("TRAM", 20)];
        assert_eq!(mainly(&tram), Mainly::Rail);
        let bus = [timed("BUS", 40), timed("RAIL", 30), timed("WALK", 5)];
        assert_eq!(mainly(&bus), Mainly::Bus);
        let walk = [timed("WALK", 25)];
        assert_eq!(mainly(&walk), Mainly::Walk);
        let even = [timed("RAIL", 30), timed("COACH", 30), timed("WALK", 10)];
        assert_eq!(mainly(&even), Mainly::Mixed);
        assert_eq!(mainly(std::iter::empty()), Mainly::Mixed);
    }

    #[test]
    fn the_dates_stay_short_and_a_missing_start_gives_no_date() {
        let day = |month, day| Some(civil_date(2026, month, day));
        assert_eq!(dates(day(5, 18), day(5, 20)), "18 May – 20 May 2026");
        assert_eq!(dates(day(5, 18), day(5, 18)), "18 May 2026");
        assert_eq!(
            dates(day(12, 30), Some(civil_date(2027, 1, 2))),
            "30 Dec 2026 – 2 Jan 2027"
        );
        assert_eq!(dates(None, day(5, 18)), "no date");
    }

    /// A way from `origin` to `destination` with one train between the two stops.
    fn way(origin: &str, destination: &str, stops: (&str, &str), departure: &str) -> Trip {
        let mut ride = leg("REGIONAL_RAIL", Some("RE 9"), stops.0, stops.1);
        ride.departure = at(departure);
        ride.arrival = at(departure) + SignedDuration::from_mins(150);
        Trip {
            origin: origin.to_owned(),
            destination: destination.to_owned(),
            itinerary: Itinerary {
                departure: at(departure),
                arrival: ride.arrival,
                transfers: 1,
                legs: vec![ride],
            },
            fetched_at: at("2026-05-01T10:00:00Z"),
        }
    }

    fn transport(back: Option<Trip>) -> Transport {
        Transport {
            id: crate::model::TransportId(1),
            adventure: None,
            there: way(
                "Ashford",
                "Fernhill",
                ("Ashford Hbf", "Fernhill Bf"),
                "2026-05-18T04:12:00Z",
            ),
            back,
        }
    }

    #[test]
    fn the_rows_of_an_entry_show_the_places_of_each_kind_and_the_times() {
        let zone = berlin();
        let one_way = transport(None);
        assert_eq!(places(&one_way), "Ashford → Fernhill");
        assert_eq!(kind(one_way.kind()), "one way");
        assert_eq!(
            second_row(&one_way, &zone),
            "Mon 18 May 06:12 · 2:30 h · 1 transfer"
        );
        assert_eq!(gap(&one_way), None);
        assert_eq!(
            way_facts("there", &one_way.there, &zone),
            "there Mon 18 May 06:12 · 2:30 h · 1 transfer"
        );
        assert_eq!(
            route(&one_way.there, &zone),
            "Ashford → Fernhill on Mon 18 May 06:12"
        );
        let round = transport(Some(way(
            "Fernhill",
            "Ashford",
            ("Fernhill Bf", "Ashford Hbf"),
            "2026-05-20T14:00:00Z",
        )));
        assert_eq!(places(&round), "Ashford ⇄ Fernhill");
        assert_eq!(kind(round.kind()), "there and back");
        assert_eq!(
            second_row(&round, &zone),
            "Mon 18 May 06:12 · back Wed 20 May"
        );
        let traverse = transport(Some(way(
            "Glenwood",
            "Ashford",
            ("Glenwood Bf", "Ashford Hbf"),
            "2026-05-20T14:00:00Z",
        )));
        assert_eq!(places(&traverse), "Ashford → Fernhill · Glenwood → Ashford");
        assert_eq!(kind(traverse.kind()), "back from another place");
        assert_eq!(
            gap(&traverse).as_deref(),
            Some("on the track: Fernhill Bf → Glenwood Bf")
        );
    }

    #[test]
    fn the_icon_of_a_transport_counts_the_minutes_of_both_ways() {
        let mut bus_back = way("Fernhill", "Ashford", ("A", "B"), "2026-05-20T14:00:00Z");
        bus_back.itinerary.legs[0].mode = "BUS".to_owned();
        assert_eq!(transport_mainly(&transport(None)), Mainly::Rail);
        assert_eq!(transport_mainly(&transport(Some(bus_back))), Mainly::Mixed);
    }

    #[test]
    fn the_summary_gives_the_times_the_duration_and_the_transfers() {
        let same_day = itinerary(Vec::new(), "2026-05-18T06:42:00Z", 1);
        assert_eq!(
            summary(&same_day, &berlin()),
            "Mon 18 May 06:12 → 08:42 · 2:30 h · 1 transfer"
        );
        let next_day = itinerary(Vec::new(), "2026-05-18T22:30:00Z", 3);
        assert_eq!(
            summary(&next_day, &berlin()),
            "Mon 18 May 06:12 → Tue 19 May 00:30 · 18:18 h · 3 transfers"
        );
        assert_eq!(transfers(0), "direct");
        assert_eq!(duration(SignedDuration::from_mins(-5)), "0:00 h");
    }

    #[test]
    fn a_line_of_digits_gets_the_word_of_its_mode() {
        let name = |mode, line| line_name(&leg(mode, line, "A", "B"));
        assert_eq!(name("TRAM", Some("11")), "Tram 11");
        assert_eq!(name("BUS", Some("312")), "Bus 312");
        assert_eq!(name("SUBURBAN", Some("S3")), "S3");
        assert_eq!(name("HIGHSPEED_RAIL", Some("ICE 699")), "ICE 699");
        assert_eq!(name("REGIONAL_RAIL", Some("5")), "5");
        assert_eq!(name("FERRY", None), "Ferry");
        assert_eq!(name("REGIONAL_RAIL", None), "regional rail");
    }

    #[test]
    fn every_mode_with_a_word_prefixes_a_line_of_digits() {
        let name = |mode, line| line_name(&leg(mode, line, "A", "B"));
        assert_eq!(name("COACH", Some("7")), "Coach 7");
        assert_eq!(name("SUBWAY", Some("2")), "U 2");
        assert_eq!(name("SUBURBAN", Some("8")), "S 8");
        assert_eq!(name("FERRY", Some("3")), "Ferry 3");
        assert_eq!(name("FUNICULAR", Some("1")), "Funicular 1");
        assert_eq!(name("AERIAL_LIFT", Some("4")), "Lift 4");
    }

    #[test]
    fn a_leg_row_names_the_places_of_the_search_and_a_walk_shows_its_minutes() {
        let walk = leg("WALK", None, "START", "Ashford Hbf");
        let row = leg_row(&walk, "Home", "Ridge start", &berlin());
        assert_eq!(
            row,
            LegRow {
                time: "06:12".to_owned(),
                line: "walk 4 min".to_owned(),
                stops: "Home → Ashford Hbf".to_owned(),
                platform: String::new(),
            }
        );
        let tram = leg("TRAM", Some("4"), "Ashford Hbf", "END");
        let row = leg_row(&tram, "Home", "Ridge start", &berlin());
        assert_eq!(row.line, "Tram 4");
        assert_eq!(row.stops, "Ashford Hbf → Ridge start");
        assert_eq!(row.platform, "pl. 4");
    }

    #[test]
    fn a_choice_shows_its_times_its_lines_and_its_day_when_it_differs() {
        let trip = itinerary(
            vec![
                leg("WALK", None, "START", "Ashford Hbf"),
                leg("REGIONAL_RAIL", Some("RE 9"), "Ashford Hbf", "Fernhill"),
                leg("BUS", Some("312"), "Fernhill", "END"),
            ],
            "2026-05-18T06:42:00Z",
            1,
        );
        let zone = berlin();
        assert_eq!(
            choice_label(&trip, civil_date(2026, 5, 18), &zone),
            "06:12–08:42  RE 9 · Bus 312"
        );
        assert_eq!(
            choice_label(&trip, civil_date(2026, 5, 19), &zone),
            "Mon 18 May 06:12–08:42  RE 9 · Bus 312"
        );
        assert_eq!(choice_detail(&trip), "2:30 h · 1 transfer");
        let walk = itinerary(
            vec![leg("WALK", None, "START", "END")],
            "2026-05-18T05:00:00Z",
            0,
        );
        assert_eq!(
            choice_label(&walk, civil_date(2026, 5, 18), &zone),
            "06:12–07:00  walk"
        );
    }
}
