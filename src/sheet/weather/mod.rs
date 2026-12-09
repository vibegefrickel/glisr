//! The A4 sheet of the forecast of a place, pure: one page with the 12 days from today in 3 rows
//! of 4 days. Each day shows its date, its icon and its WMO text, the minimum and the maximum,
//! the rain, the wind, the sun times, and the hourly temperature curve with the rain bars below
//! it, as the bands of the Weather tab draw them. All days share one temperature scale and one
//! rain scale, so the curves and the bars compare (`docs/SHEET-PLAN.md`, decision 15).

use std::io::Cursor;

use anyhow::{Result, bail};
use image::{DynamicImage, ImageFormat};
use jiff::{Timestamp, tz::TimeZone};
use tuilibr::{
    icons::{Look, Weight},
    pictures::shape::copies::Bitmap,
    terminal::Palette,
};

use super::{
    content::PAGE_MM,
    layout::{Area, BLACK, Canvas, GREY, MARGIN_MM, Mark, Page, ROW_PT},
    sections::MAP_WIDTH_MM,
};
use crate::{
    chart::{braille::Range, rain},
    meteo::{codes::condition, pictures::picture},
    model::{Day, Forecast, Place},
    sky::sun_times,
    tui::weather::format,
};

/// The days of the sheet, and their columns and rows on the page.
pub(crate) const DAYS: usize = 12;
const COLUMNS: usize = 4;

/// The gaps between two columns and between two rows of days.
const COLUMN_GAP_MM: f64 = 5.0;
const ROW_GAP_MM: f64 = 6.0;

/// The height of the head: the name and the line under it.
const HEAD_MM: f64 = 14.0;

/// The font sizes: the name in the head, the facts of a day, the labels of a chart.
const NAME_PT: f64 = 14.0;
const FACT_PT: f64 = 7.0;
const SMALL_PT: f64 = 5.5;

/// The line of a fact, the side of the icon, and the top of the chart below the facts.
const FACT_MM: f64 = 3.1;
const ICON_MM: f64 = 10.0;
const CHART_TOP_MM: f64 = 20.0;

/// The height of the rain bars and of the hour labels under them.
const RAIN_MM: f64 = 12.0;
const HOURS_MM: f64 = 3.0;

/// The millimetres of one label step of the temperature scale at least.
const LABEL_MM: f64 = 5.0;

/// The steps of the temperature labels in °C, the smallest first.
const STEPS: [f64; 5] = [1.0, 2.0, 5.0, 10.0, 20.0];

/// The rain that fills the bars at least, so a drizzle keeps low bars.
const RAIN_LEAST_MM: f64 = 1.0;

/// The colours of the curve, of the rain bars and of the rules of a chart.
const CURVE: [u8; 3] = [0xc0, 0x39, 0x2b];
const RAIN: [u8; 3] = [0x2f, 0x6f, 0xc0];
const RULE: [u8; 3] = [0xcc, 0xcc, 0xcc];

/// The width of the curve and of a rule.
const CURVE_WIDTH_MM: f64 = 0.35;
const RULE_WIDTH_MM: f64 = 0.1;

/// The colour of the icons.
const INK: ratatui::style::Color = ratatui::style::Color::Rgb(0x33, 0x33, 0x33);

/// The pixels of the side of an icon picture.
const ICON_PIXELS: u32 = 128;

/// The scales that every day of the sheet shares.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Scale {
    temperature: Range,
    /// The temperature between two labels.
    step: f64,
    /// The hourly rain that fills the bars.
    rain: f64,
}

/// The page of the forecast of `place` from the day of `now` on, for a font with `advance`. The
/// icon of a day is the picture with the index of its weather code (`icons`).
pub(crate) fn page(
    place: &Place,
    forecast: Option<&Forecast>,
    now: Timestamp,
    advance: f64,
) -> Result<Page> {
    let title = place.title();
    let Some(forecast) = forecast else {
        bail!("No forecast for {title}: r fetches it.");
    };
    let start = format::today_index(forecast, now);
    let days = &forecast.days[start..forecast.days.len().min(start + DAYS)];
    if days.is_empty() {
        bail!("The forecast of {title} ends before today: r fetches it again.");
    }
    let zone = format::zone(forecast);
    let mut canvas = Canvas::new(advance);
    head(&mut canvas, place, forecast, &zone);
    let scale = scale(days);
    for (index, day) in days.iter().enumerate() {
        let (column, row) = (index % COLUMNS, index / COLUMNS);
        let left = MARGIN_MM + column as f64 * (cell_width() + COLUMN_GAP_MM);
        let top = MARGIN_MM + HEAD_MM + row as f64 * (cell_height() + ROW_GAP_MM);
        let cell = Area {
            left,
            top,
            width: cell_width(),
            height: cell_height(),
        };
        draw_day(&mut canvas, cell, (place, &zone), day, scale);
    }
    Ok(canvas.page())
}

/// The width of the box of one day.
fn cell_width() -> f64 {
    (MAP_WIDTH_MM - COLUMN_GAP_MM * (COLUMNS - 1) as f64) / COLUMNS as f64
}

/// The height of the box of one day.
fn cell_height() -> f64 {
    let rows = DAYS.div_ceil(COLUMNS) as f64;
    (PAGE_MM - HEAD_MM - ROW_GAP_MM * (rows - 1.0)) / rows
}

/// The height of the temperature curve of a day.
fn curve_height() -> f64 {
    cell_height() - CHART_TOP_MM - RAIN_MM - HOURS_MM - 1.0
}

/// The name of the place, and its country, coordinates, elevation and the time of the forecast.
fn head(canvas: &mut Canvas, place: &Place, forecast: &Forecast, zone: &TimeZone) {
    let name = canvas.fit(&place.title(), MAP_WIDTH_MM, NAME_PT);
    canvas.text((MARGIN_MM, MARGIN_MM + 5.0), (NAME_PT, true, BLACK), &name);
    let fetched = forecast.fetched_at.to_zoned_datetime(zone.clone());
    let facts = [
        place.country.clone(),
        Some(place.coordinates()),
        Some(format!("{} m", forecast.elevation.round())),
        Some(format!(
            "forecast of {} {}",
            format::date(fetched.date()),
            format::clock(forecast.fetched_at, zone)
        )),
    ];
    let line = facts.into_iter().flatten().collect::<Vec<_>>().join(" · ");
    let line = canvas.fit(&line, MAP_WIDTH_MM, ROW_PT);
    canvas.text((MARGIN_MM, MARGIN_MM + 10.0), (ROW_PT, false, GREY), &line);
}

/// The temperature range of every hour, maximum and minimum of `days`, 1 °C wider on each side
/// and rounded out to the label step, and the most hourly rain.
fn scale(days: &[Day]) -> Scale {
    let values = days.iter().flat_map(|day| {
        day.hours
            .iter()
            .map(|hour| hour.temperature)
            .chain([day.temperature_max, day.temperature_min])
    });
    let (lowest, highest) = values.fold((f64::INFINITY, f64::NEG_INFINITY), |range, value| {
        (range.0.min(value), range.1.max(value))
    });
    let rows = tuilibr::cells::trunc_to_usize(curve_height() / LABEL_MM);
    let range = Range {
        lowest: lowest - 1.0,
        highest: highest + 1.0,
    };
    let (temperature, step) = range.rounded_by(rows, &STEPS);
    let most = days
        .iter()
        .flat_map(|day| &day.hours)
        .map(|hour| hour.precipitation)
        .fold(RAIN_LEAST_MM, f64::max);
    Scale {
        temperature,
        step: step.unwrap_or(STEPS[STEPS.len() - 1]),
        rain: rain::rounded_top(most, 3),
    }
}

/// One day in `cell`: the heading, the icon with the facts, and the chart.
fn draw_day(
    canvas: &mut Canvas,
    cell: Area,
    (place, zone): (&Place, &TimeZone),
    day: &Day,
    scale: Scale,
) {
    let right = cell.left + cell.width;
    let heading = (ROW_PT, true, BLACK);
    canvas.text(
        (cell.left, cell.top + 3.0),
        heading,
        &format::date(day.date),
    );
    let temperatures = format!(
        "{} / {}",
        format::temperature(day.temperature_min),
        format::temperature(day.temperature_max)
    );
    canvas.right((right, cell.top + 3.0), heading, &temperatures);
    canvas.marks.push(Mark::Picture {
        index: usize::from(day.weather_code),
        area: Area {
            left: cell.left,
            top: cell.top + 5.0,
            width: ICON_MM,
            height: ICON_MM,
        },
    });
    let left = cell.left + ICON_MM + 1.0;
    let facts = [
        condition(day.weather_code).text.to_owned(),
        format!("rain {}", format::header_rain(day)),
        wind(day),
        sun(day, (place.latitude, place.longitude), zone),
    ];
    for (line, fact) in facts.iter().enumerate() {
        let y = cell.top + 7.5 + line as f64 * FACT_MM;
        let style = (FACT_PT, false, if line == 0 { BLACK } else { GREY });
        let fact = canvas.fit(fact, right - left, FACT_PT);
        canvas.text((left, y), style, &fact);
    }
    chart(canvas, cell, day, scale);
}

/// The wind and the gusts of a day: `wind 15–40 km/h`, without the gusts when they are no higher.
fn wind(day: &Day) -> String {
    let speed = day.wind_speed_max.round();
    match day.wind_gusts_max.map(f64::round) {
        Some(gusts) if gusts > speed => format!("wind {speed}–{gusts} km/h"),
        _ => format!("wind {speed} km/h"),
    }
}

/// The sunrise and the sunset of a day at the place: `sun 07:34–16:17`, or the polar day or night.
fn sun(day: &Day, (latitude, longitude): (f64, f64), zone: &TimeZone) -> String {
    let times = sun_times(day.date, latitude, longitude);
    // The nearest minute, as the sun row of the Weather tab.
    let clock = |seconds: i64| {
        Timestamp::from_second(seconds + 30)
            .map_or_else(|_| "--:--".to_owned(), |at| format::clock(at, zone))
    };
    match (times.sunrise, times.sunset, times.polar) {
        (Some(rise), Some(set), _) => format!("sun {}–{}", clock(rise), clock(set)),
        (_, _, Some(crate::sky::Polar::Day)) => "polar day".to_owned(),
        _ => "polar night".to_owned(),
    }
}

/// The hourly temperature curve over the rules of the scale, the rain bars under it, and the
/// hours 6, 12 and 18 under the bars. The scale labels stand in the gutter left of the chart.
fn chart(canvas: &mut Canvas, cell: Area, day: &Day, scale: Scale) {
    let gutter = canvas.width(4, SMALL_PT);
    let left = cell.left + gutter;
    let width = cell.width - gutter;
    let right = cell.left + cell.width;
    let top = cell.top + CHART_TOP_MM;
    let bottom = top + curve_height();
    let Range { lowest, highest } = scale.temperature;
    let span = (highest - lowest).max(f64::EPSILON);
    let y_of = |celsius: f64| bottom - (celsius - lowest) / span * curve_height();
    let label = (SMALL_PT, false, GREY);
    let mut value = lowest;
    while value <= highest + 1e-9 {
        let y = y_of(value);
        canvas.line(vec![(left, y), (right, y)], RULE_WIDTH_MM, RULE);
        canvas.right((left - 0.5, y + 0.7), label, &format::temperature(value));
        value += scale.step;
    }
    let slot = width / day.hours.len().max(1) as f64;
    let x_of = |index: usize| left + (index as f64 + 0.5) * slot;
    let curve = day
        .hours
        .iter()
        .enumerate()
        .map(|(index, hour)| (x_of(index), y_of(hour.temperature)))
        .collect::<Vec<_>>();
    if curve.len() > 1 {
        canvas.line(curve, CURVE_WIDTH_MM, CURVE);
    }
    let rain_bottom = bottom + 1.0 + RAIN_MM;
    canvas.line(
        vec![(left, rain_bottom), (right, rain_bottom)],
        RULE_WIDTH_MM,
        RULE,
    );
    canvas.right(
        (left - 0.5, bottom + 1.0 + 2.0),
        label,
        &format!("{}mm", scale.rain),
    );
    for (index, hour) in day.hours.iter().enumerate() {
        let height = hour.precipitation.min(scale.rain) / scale.rain * RAIN_MM;
        if height > 0.0 {
            canvas.marks.push(Mark::Rectangle {
                area: Area {
                    left: x_of(index) - slot * 0.35,
                    top: rain_bottom - height,
                    width: slot * 0.7,
                    height,
                },
                fill: Some(RAIN),
                border: 0.0,
            });
        }
        if [6, 12, 18].contains(&hour.time.hour()) {
            let y = rain_bottom + HOURS_MM - 0.5;
            canvas.centre((x_of(index), y), label, &hour.time.hour().to_string());
        }
    }
}

/// The PNG of the icon of each weather code that `page` shows, at the index of the code, in the
/// ink of the icons.
pub(crate) fn icons(page: &Page) -> Vec<Option<Vec<u8>>> {
    let mut icons = Vec::new();
    for mark in &page.marks {
        let &Mark::Picture { index, .. } = mark else {
            continue;
        };
        if icons.len() <= index {
            icons.resize(index + 1, None);
        }
        if icons[index].is_none() {
            icons[index] = u8::try_from(index).ok().and_then(icon);
        }
    }
    icons
}

/// The PNG of the day icon of `code`. The icon takes the ink of the paper, not the tint of the
/// Weather tab, because a white or a yellow icon does not show on paper.
fn icon(code: u8) -> Option<Vec<u8>> {
    let (icon, _tint) = picture(code, true);
    let look = Look::plain(Weight::Duotone, INK);
    let size = (ICON_PIXELS, ICON_PIXELS);
    let Bitmap::Rgba(pixels) = tuilibr::icons::render(icon, look, &Palette::default(), size)?
    else {
        return None;
    };
    let mut png = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(pixels)
        .write_to(&mut png, ImageFormat::Png)
        .ok()?;
    Some(png.into_inner())
}

#[cfg(test)]
mod tests;
