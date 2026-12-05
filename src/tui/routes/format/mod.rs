//! The texts of the Routes tab: the dates of an adventure, its days, its facets and the second
//! row of its entry.

use jiff::civil::Date;

use crate::{
    areas::sections,
    model::{Adventure, AreaSection, DateRange, Stats, Status, TrackKind},
    tracks::summary,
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

/// The dates of each range of the adventure, joined by `, `. When all ranges share one year,
/// only the last range writes it: `2–3 May, 16–17 May 2026`.
pub(crate) fn adventure_dates(adventure: &Adventure) -> String {
    let ranges = adventure.ranges();
    if ranges.len() < 2 {
        return dates(adventure.start_date, adventure.end_date);
    }
    let year = ranges[0].0.year();
    let one_year = ranges
        .iter()
        .all(|(start, end)| start.year() == year && end.year() == year);
    let suffix = format!(" {year}");
    let last = ranges.len() - 1;
    ranges
        .iter()
        .enumerate()
        .map(|(index, &(start, end))| {
            let text = dates(Some(start), Some(end));
            match text.strip_suffix(&suffix) {
                Some(short) if one_year && index < last => short.to_owned(),
                _ => text,
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// The days from the start date to the end date, both included: `1 day`, `3 days`. A trip in
/// parts counts the days of each part. `None` without both dates.
pub(crate) fn days(adventure: &Adventure) -> Option<String> {
    let count = if adventure.parts.is_empty() {
        span_days((adventure.start_date?, adventure.end_date?))?
    } else {
        adventure
            .parts
            .iter()
            .map(|&range| span_days(range))
            .sum::<Option<i32>>()?
    };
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

/// The days of one range, both ends included.
fn span_days((start, end): DateRange) -> Option<i32> {
    Some(start.until(end).ok()?.get_days().max(0) + 1)
}

/// The nights of each part: one kind with the count when all parts share it, `overnighter ×2`,
/// else the count of the parts, `2 parts`. A trip in one range gives its `nights`.
fn trip_kind(adventure: &Adventure) -> Option<String> {
    let Some((first, rest)) = adventure.parts.split_first() else {
        return nights(adventure.start_date, adventure.end_date).map(str::to_owned);
    };
    let kind = |&(start, end): &DateRange| nights(Some(start), Some(end));
    let count = adventure.parts.len();
    Some(if rest.iter().all(|part| kind(part) == kind(first)) {
        format!("{} ×{count}", kind(first)?)
    } else {
        format!("{count} parts")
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
    std::iter::once(adventure.activity.key().to_owned())
        .chain(trip_kind(adventure))
        .chain(season(adventure.start_date).map(str::to_owned))
        .chain([party.to_owned()])
        .collect::<Vec<_>>()
        .join(" · ")
}

/// The second row of an entry. A done adventure shows the distance, the ascent and the days of
/// its tracked track, a planned adventure its date and the distance of its planned track.
pub(crate) fn second_row(adventure: &Adventure) -> String {
    let (kind, first) = match adventure.status {
        Status::Done => (TrackKind::Tracked, None),
        Status::Planned => (TrackKind::Planned, Some(adventure_dates(adventure))),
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
/// moving 33:05 h`. The heights stay out, because the profile shows them, and the areas stay
/// out, because their box shows them.
pub(crate) fn track_row(kind: TrackKind, adventure: &Adventure) -> Option<String> {
    let track = adventure.track(kind)?;
    let stats = Stats {
        lowest_m: None,
        highest_m: None,
        ..track.stats
    };
    Some(format!("{:<7}  {}", kind.key(), summary(&stats)))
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
