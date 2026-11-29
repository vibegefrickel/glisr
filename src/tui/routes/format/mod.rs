//! The texts of the Routes tab: the dates of an adventure, its days, its facets, the second row
//! of its entry and the departures of its trips.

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

/// The nights from the dates: `day trip` without an end date or with the same day,
/// `overnighter` for one night, `multi-day` for more. `None` without a start date.
pub(crate) fn nights(start: Option<Date>, end: Option<Date>) -> Option<&'static str> {
    let start = start?;
    let nights = end
        .and_then(|end| start.until(end).ok())
        .map_or(0, |span| span.get_days());
    Some(match nights {
        ..=0 => "day trip",
        1 => "overnighter",
        _ => "multi-day",
    })
}

/// The season of the start date: `winter` from December to February, `summer` from June to
/// August. `None` for the other months and without a start date.
pub(crate) fn season(start: Option<Date>) -> Option<&'static str> {
    match start?.month() {
        12 | 1 | 2 => Some("winter"),
        6..=8 => Some("summer"),
        _ => None,
    }
}

/// The facets of the trip in one line: `hike · overnighter · winter · solo`.
pub(crate) fn facets(adventure: &Adventure) -> String {
    let party = if adventure.group { "group" } else { "solo" };
    std::iter::once(adventure.activity.key())
        .chain(nights(adventure.start_date, adventure.end_date))
        .chain(season(adventure.start_date))
        .chain([party])
        .collect::<Vec<_>>()
        .join(" · ")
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
mod tests;
