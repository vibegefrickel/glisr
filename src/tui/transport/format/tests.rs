//! The rows of an entry, the summary and the legs of a trip, and the rows of the results.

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

/// A way from `origin` to `destination` with one train between the two stops.
fn way(origin: &str, destination: &str, stops: (&str, &str), departure: &str) -> Trip {
    let mut ride = leg("REGIONAL_RAIL", Some("RE 9"), stops.0, stops.1);
    ride.departure = at(departure);
    ride.arrival = at(departure) + SignedDuration::from_mins(150);
    Trip {
        neighbours: crate::model::Neighbours::default(),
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
    // RE 9 and Bus 312 are local and regional rides, so the Deutschlandticket covers them.
    assert_eq!(choice_detail(&trip), "2:30 h · 1 transfer · DT");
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
