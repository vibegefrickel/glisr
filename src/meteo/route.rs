//! The daily forecast at the start of the track of an adventure, for the Routes tab. It asks
//! the forecast of one place at the start point and keeps no cache file. For a past trip, the
//! same request gives the weather that was, up to `PAST_DAYS` days back.

use anyhow::anyhow;
use jiff::{ToSpan, civil::Date};

use crate::{
    http,
    meteo::{forecast, update::TIMEOUT},
    model::{Adventure, Coordinate, Forecast, Place},
};

/// Open-Meteo forecasts 16 days: today and the 15 days after it.
pub(crate) const DAYS: i64 = 16;

/// The days before today with the weather that was. The forecast API of Open-Meteo accepts 92
/// days, but it sends `null` for the weather code on the oldest 21 of them.
pub(crate) const PAST_DAYS: i64 = 70;

/// What the forecast of an adventure depends on: its days and the start of its track. A result
/// with another stamp belongs to an adventure that changed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Stamp {
    pub(crate) start: Date,
    pub(crate) end: Date,
    pub(crate) point: Coordinate,
}

impl Stamp {
    /// The stamp of `adventure` on `today`: `None` without a start date or without a track. The
    /// planned track comes before the tracked track.
    pub(crate) fn of(adventure: &Adventure, today: Date) -> Option<Self> {
        let (start, end) = days(adventure, today)?;
        let track = adventure.plan_track()?;
        Some(Self {
            start,
            end,
            point: track.stats.start,
        })
    }

    /// `true` for a day of the adventure.
    pub(crate) fn contains(self, date: Date) -> bool {
        (self.start..=self.end).contains(&date)
    }
}

/// The first and the last day of the range of `adventure` on `today` (`Adventure::range_on`).
/// Without an end date, or with an end before the start, the range lasts one day.
pub(crate) fn days(adventure: &Adventure, today: Date) -> Option<(Date, Date)> {
    let (start, end) = adventure.range_on(today)?;
    Some((start, end.max(start)))
}

/// `true` when the days from `start` to `end` overlap the days of Open-Meteo around `today`: the
/// `PAST_DAYS` before it, today and the 15 days after it, and one day more on each side.
/// Open-Meteo counts the days in the zone of the place, and its today can be the day before or
/// after the today of the Mac. `Stamp::contains` drops the days outside the trip.
pub(crate) fn in_range(start: Date, end: Date, today: Date) -> bool {
    let first = today.saturating_sub((PAST_DAYS + 1).days());
    let last = today.saturating_add(DAYS.days());
    start <= last && end >= first
}

/// The days before today that the fetch for a trip from `start` asks: 0 for a trip from today
/// on, at most `PAST_DAYS`.
pub(crate) fn past_days(start: Date, today: Date) -> i64 {
    let before = today
        .since(start)
        .map_or(0, |span| i64::from(span.get_days()));
    before.clamp(0, PAST_DAYS)
}

/// The forecast of the 16 days at `point`, and of the `past_days` before today. A point without
/// a usable hour is an error with the reason of the drop.
pub(crate) async fn fetch(
    site: &str,
    point: Coordinate,
    past_days: i64,
) -> anyhow::Result<Forecast> {
    let client = http::http_client(TIMEOUT)?;
    let place = Place::at(point.latitude, point.longitude);
    let mut fetched = forecast::fetch(&client, site, &[place], DAYS, past_days).await?;
    if let Some((_, forecast)) = fetched.forecasts.pop() {
        return Ok(forecast);
    }
    let reason = fetched.dropped.pop().map_or_else(
        || "Open-Meteo sent no forecast".to_owned(),
        |dropped| dropped.reason,
    );
    Err(anyhow!(reason))
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;
    use crate::{
        http::server::{Reply, Server},
        model::{AdventureId, MapLayer, Stats, Status, Track, TrackKind},
    };

    const LEIPZIG: &str = include_str!("fixtures/leipzig.json");
    const POINT: Coordinate = Coordinate {
        latitude: 51.34,
        longitude: 12.37,
    };

    fn date(month: i8, day: i8) -> Date {
        Date::new(2026, month, day).unwrap()
    }

    fn track(kind: TrackKind, latitude: f64) -> Track {
        let point = Coordinate {
            latitude,
            longitude: 10.0,
        };
        Track {
            kind,
            file_names: vec!["ridge.gpx".to_owned()],
            stats: Stats {
                distance_m: 1000,
                ascent_m: 0,
                descent_m: 0,
                lowest_m: None,
                highest_m: None,
                total_s: None,
                moving_s: None,
                start: point,
                end: point,
                south_west: point,
                north_east: point,
            },
            areas: Vec::new(),
            area_marks: Vec::new(),
            pois: Vec::new(),
        }
    }

    fn adventure(start: Option<Date>, end: Option<Date>, tracks: Vec<Track>) -> Adventure {
        Adventure {
            id: AdventureId(1),
            name: "Ridge Trail".to_owned(),
            status: Status::Planned,
            start_date: start,
            end_date: end,
            parts: Vec::new(),
            region: None,
            notes: String::new(),
            post_notes: String::new(),
            links: Vec::new(),
            outdooractive_url: None,
            tracks,
            map_layer: MapLayer::default(),
            list_id: None,
            activity: crate::model::Activity::default(),
            group: false,
        }
    }

    #[test]
    fn the_stamp_takes_the_start_of_the_planned_track_first() {
        let both = vec![
            track(TrackKind::Tracked, 47.0),
            track(TrackKind::Planned, 48.0),
        ];
        let stamp = Stamp::of(&adventure(Some(date(12, 5)), None, both), date(12, 5)).unwrap();
        assert!((stamp.point.latitude - 48.0).abs() < f64::EPSILON);
        assert_eq!((stamp.start, stamp.end), (date(12, 5), date(12, 5)));
        let tracked = vec![track(TrackKind::Tracked, 47.0)];
        let stamp = Stamp::of(&adventure(Some(date(12, 5)), None, tracked), date(12, 5)).unwrap();
        assert!((stamp.point.latitude - 47.0).abs() < f64::EPSILON);
    }

    #[test]
    fn an_adventure_without_a_start_date_or_a_track_has_no_stamp() {
        let tracks = vec![track(TrackKind::Planned, 48.0)];
        assert_eq!(
            Stamp::of(&adventure(None, Some(date(12, 5)), tracks), date(12, 5)),
            None
        );
        assert_eq!(
            Stamp::of(&adventure(Some(date(12, 5)), None, Vec::new()), date(12, 5)),
            None
        );
    }

    #[test]
    fn an_end_before_the_start_gives_one_day() {
        let reversed = adventure(Some(date(12, 5)), Some(date(12, 1)), Vec::new());
        assert_eq!(
            days(&reversed, date(12, 5)),
            Some((date(12, 5), date(12, 5)))
        );
        let stamp = Stamp {
            start: date(12, 5),
            end: date(12, 7),
            point: POINT,
        };
        assert!(stamp.contains(date(12, 7)));
        assert!(!stamp.contains(date(12, 8)));
    }

    #[test]
    fn the_range_is_the_70_days_before_today_today_and_the_fifteen_days_after_it_plus_one() {
        let today = date(12, 5);
        assert!(in_range(date(12, 1), date(12, 5), today));
        assert!(in_range(date(12, 20), date(12, 24), today));
        assert!(in_range(date(12, 1), date(12, 2), today));
        assert!(in_range(date(9, 20), date(9, 26), today));
        // One day of slack on each side, for a place in another zone.
        assert!(in_range(date(9, 20), date(9, 25), today));
        assert!(in_range(date(12, 21), date(12, 24), today));
        assert!(!in_range(date(9, 20), date(9, 24), today));
        assert!(!in_range(date(12, 22), date(12, 24), today));
    }

    #[test]
    fn a_past_trip_asks_the_days_since_its_start_at_most_70() {
        let today = date(12, 5);
        assert_eq!(past_days(date(12, 1), today), 4);
        assert_eq!(past_days(date(12, 5), today), 0);
        assert_eq!(past_days(date(12, 20), today), 0);
        assert_eq!(past_days(date(9, 26), today), 70);
        assert_eq!(past_days(date(8, 1), today), PAST_DAYS);
    }

    #[test]
    fn a_trip_in_parts_takes_the_first_part_that_ends_today_or_later_else_the_last_part() {
        let first = (date(11, 7), date(11, 8));
        let second = (date(12, 5), date(12, 6));
        let parts = Adventure {
            parts: vec![first, second],
            ..adventure(
                Some(first.0),
                Some(second.1),
                vec![track(TrackKind::Planned, 48.0)],
            )
        };
        assert_eq!(days(&parts, date(11, 1)), Some(first));
        assert_eq!(days(&parts, date(11, 8)), Some(first));
        assert_eq!(days(&parts, date(11, 9)), Some(second));
        assert_eq!(days(&parts, date(12, 20)), Some(second));
        let stamp = Stamp::of(&parts, date(11, 20)).unwrap();
        assert_eq!((stamp.start, stamp.end), second);
        assert_eq!(parts.ranges(), vec![first, second]);
        let open = adventure(Some(date(12, 5)), None, Vec::new());
        assert_eq!(open.ranges(), vec![(date(12, 5), date(12, 5))]);
        assert_eq!(
            adventure(None, None, Vec::new()).range_on(date(12, 5)),
            None
        );
    }

    #[tokio::test]
    async fn fetch_asks_for_sixteen_days_at_the_point() {
        let server = Server::start(vec![("/v1/forecast", Reply::ok(LEIPZIG))]).await;
        let forecast = fetch(server.base(), POINT, 0).await.unwrap();
        assert_eq!(forecast.days.len(), 12);
        let request = &server.requests()[0];
        assert!(request.contains("forecast_days=16"), "{request}");
        assert!(request.contains("latitude=51.34"), "{request}");
        assert!(!request.contains("past_days"), "{request}");
        fetch(server.base(), POINT, 4).await.unwrap();
        let request = &server.requests()[1];
        assert!(request.contains("past_days=4"), "{request}");
    }

    #[tokio::test]
    async fn a_point_without_a_usable_hour_is_an_error_with_the_reason() {
        let mut value: Value = serde_json::from_str(LEIPZIG).unwrap();
        let rows = value["hourly"]["time"].as_array().map_or(0, Vec::len);
        for row in 0..rows {
            value["hourly"]["temperature_2m"][row] = Value::Null;
        }
        let server = Server::start(vec![("/v1/forecast", Reply::ok(value.to_string()))]).await;
        let error = fetch(server.base(), POINT, 0).await.unwrap_err();
        assert!(
            error.to_string().starts_with("no day with a usable hour"),
            "{error}"
        );
    }

    #[tokio::test]
    async fn a_failed_request_is_an_error() {
        let server = Server::start(vec![("/v1/forecast", Reply::status(500))]).await;
        let error = fetch(server.base(), POINT, 0).await.unwrap_err();
        assert!(format!("{error:#}").contains("500"), "{error:#}");
    }
}
