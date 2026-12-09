//! The texts of the Transport tab: the two rows of an entry, the summary and the legs of a
//! trip, and the rows of the results. The times show in the zone of the system.

use jiff::{SignedDuration, Timestamp, civil::Date, tz::TimeZone};

use crate::{
    model::{Itinerary, Leg, Transport, TransportKind, Trip},
    transit::{Query, booking},
};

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
    tuilibr::time::clock(&at.to_zoned_datetime(zone.clone()), false)
}

/// `Mon 18 May` in `zone`.
pub(crate) fn day(at: Timestamp, zone: &TimeZone) -> String {
    tuilibr::time::bar_date(&at.to_zoned_datetime(zone.clone()))
}

/// The date of `at` in `zone`.
pub(crate) fn date(at: Timestamp, zone: &TimeZone) -> Date {
    at.to_zoned_datetime(zone.clone()).date()
}

/// `2:30 h`.
pub(crate) fn duration(time: SignedDuration) -> String {
    crate::tracks::hours(u32::try_from(time.as_secs().max(0)).unwrap_or(u32::MAX))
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
    tuilibr::time::bar_time(&at.to_zoned_datetime(zone.clone()))
}

/// The places of one way: `Ashford → Fernhill`.
pub(crate) fn way_places(trip: &Trip) -> String {
    format!("{} → {}", trip.origin, trip.destination)
}

/// Row 1 of an entry: `A → B` for one way, `A ⇄ B` there and back, and `A → B · C → A`
/// back from another place.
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
        "{} {} → {arrival_text} · {} · {}{}",
        day(departure, zone),
        clock(departure, zone),
        duration(itinerary.duration()),
        transfers(itinerary.transfers),
        ticket(itinerary)
    )
}

/// ` · DT` when the Deutschlandticket covers the trip (`booking::deutschlandticket`).
fn ticket(itinerary: &Itinerary) -> &'static str {
    if booking::deutschlandticket(itinerary) {
        " · DT"
    } else {
        ""
    }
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
        stops: if booking::abroad(leg) {
            format!("{} → {} · abroad", name(&leg.from.name), name(&leg.to.name))
        } else {
            format!("{} → {}", name(&leg.from.name), name(&leg.to.name))
        },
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

/// `earlier` for a result that departs before the departure of `query`, `later` for one that
/// arrives after its arrival. The search adds them as the fallbacks of the others.
pub(crate) fn edge(itinerary: &Itinerary, query: &Query) -> Option<&'static str> {
    if query.arrive_by {
        (itinerary.arrival > query.time).then_some("later")
    } else {
        (itinerary.departure < query.time).then_some("earlier")
    }
}

/// The detail of a choice: `2:30 h · 1 transfer`, and ` · DT` when the Deutschlandticket covers
/// it.
pub(crate) fn choice_detail(itinerary: &Itinerary) -> String {
    format!(
        "{} · {}{}",
        duration(itinerary.duration()),
        transfers(itinerary.transfers),
        ticket(itinerary)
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
mod tests;
