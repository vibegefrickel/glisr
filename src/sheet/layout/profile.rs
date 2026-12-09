//! The elevation profile of one section, as wide as the map above it: the curve in black, an
//! elevation scale at round steps with light grey grid lines and their labels inside the left
//! edge, a km scale below, and the water rows as short blue ticks in a band under the curve.

use super::{BLACK, Canvas, GREY, MARGIN_MM, Mark, SMALL_PT, Sheet};
use crate::{
    chart::profile,
    model::PoiGroup,
    sheet::sections::{MAP_WIDTH_MM, Section},
    tracks,
};

/// The points of the profile line.
const POINTS: usize = 400;

/// The height of the curve, the band of the water ticks below it, and the baseline of the km
/// scale, from the top of the profile. `content::PROFILE_MM` holds them.
const CURVE_MM: f64 = 42.5;
const BAND_MM: (f64, f64) = (CURVE_MM + 1.0, CURVE_MM + 3.5);
const KM_BASELINE_MM: f64 = CURVE_MM + 6.3;

/// The baseline of the top elevation label below its line: the cap height of 5.5 pt and a gap.
const TOP_LABEL_MM: f64 = 2.0;

/// The line widths of the curve, the grid and a tick.
const CURVE_LINE_MM: f64 = 0.35;
const GRID_LINE_MM: f64 = 0.15;
const TICK_LINE_MM: f64 = 0.4;

/// The light grey of the grid and the blue of the water.
const GRID: [u8; 3] = [0xcc, 0xcc, 0xcc];
const WATER: [u8; 3] = [0x0a, 0x6b, 0xb3];

/// The km steps of the scale. The elevation steps are those of the profile of the Routes tab.
const KM_STEPS: [f64; 7] = [0.5, 1.0, 2.0, 5.0, 10.0, 20.0, 50.0];

/// Draws the profile of `section` from `top`. A section without two elevations says so.
pub(super) fn draw(
    canvas: &mut Canvas,
    sheet: &Sheet<'_>,
    (section, last): (Section, bool),
    top: f64,
) {
    let part = profile::cut(sheet.series, (section.from_m, section.to_m));
    let Some(values) = profile::sample(part, POINTS).filter(|_| part.len() > 1) else {
        let text = "No elevations on this part.";
        canvas.text((MARGIN_MM, top + 3.0), (SMALL_PT, false, GREY), text);
        return;
    };
    let (low, high) = part
        .iter()
        .fold((f64::MAX, f64::MIN), |(low, high), &(_, value)| {
            (low.min(value), high.max(value))
        });
    let step = nice(high - low, &profile::ELEVATION_STEPS, 4.0);
    let (bottom, ceiling) = ((low / step).floor() * step, (high / step).ceil() * step);
    let span = (ceiling - bottom).max(1.0);
    let left = MARGIN_MM;
    let width = MAP_WIDTH_MM;
    let y = |value: f64| top + CURVE_MM - (value - bottom) / span * CURVE_MM;
    let length = (section.to_m - section.from_m).max(1.0);
    let x = |metres: f64| left + (metres - section.from_m) / length * width;
    let mut level = bottom;
    while level <= ceiling + 0.5 {
        canvas.line(
            vec![(left, y(level)), (left + width, y(level))],
            GRID_LINE_MM,
            GRID,
        );
        let label = format!("{level:.0}");
        // Inside the map width, because a printer cannot print near the edge of the paper. The
        // top label goes below its line, so it does not touch the caption of the map above.
        let baseline = if level + 0.5 >= ceiling {
            y(level) + TOP_LABEL_MM
        } else {
            y(level) - 0.6
        };
        canvas.text((left + 0.5, baseline), (SMALL_PT, false, BLACK), &label);
        level += step;
    }
    let km_step = nice(length / 1000.0, &KM_STEPS, 8.0) * 1000.0;
    let mut mark = (section.from_m / km_step).ceil() * km_step;
    while mark <= section.to_m {
        let label = tracks::km_number(tuilibr::cells::round_to_u32(mark));
        canvas.centre(
            (x(mark), top + KM_BASELINE_MM),
            (SMALL_PT, false, BLACK),
            &label,
        );
        mark += km_step;
    }
    // The curve covers the metres of its elevations, not the whole section: a part without an
    // elevation at the start of the section leaves the curve there empty, as the km scale says.
    let (start_x, end_x) = (x(part[0].0), x(part[part.len() - 1].0));
    let step_x = (end_x - start_x) / (values.len() - 1).max(1) as f64;
    let points = values
        .iter()
        .enumerate()
        .map(|(index, &value)| (start_x + index as f64 * step_x, y(value)))
        .collect();
    canvas.line(points, CURVE_LINE_MM, BLACK);
    for row in &sheet.content.rows {
        let at = f64::from(row.at_m());
        if row.group() == Some(PoiGroup::Water) && section.holds(at, last) {
            canvas.marks.push(Mark::Line {
                points: vec![(x(at), top + BAND_MM.0), (x(at), top + BAND_MM.1)],
                width: TICK_LINE_MM,
                color: WATER,
            });
        }
    }
}

/// The smallest step of `steps` that cuts `span` into at most `most` parts.
fn nice(span: f64, steps: &[f64], most: f64) -> f64 {
    steps
        .iter()
        .copied()
        .find(|&step| span / step <= most)
        .unwrap_or_else(|| steps.last().copied().unwrap_or(1.0))
}
