//! The elevation profile of one section: the curve, an elevation scale on the left at round
//! steps, a km scale below, and the water points as short ticks in a band under the curve.

use super::{Content, escape};
use crate::{chart::profile, model::PoiGroup, sheet::sections::Section, tracks};

/// The points of the profile line.
const POINTS: usize = 400;

/// The height of the curve in the viewBox, and the band of the water ticks below it.
const CURVE: f64 = 170.0;
const BAND: (f64, f64) = (182.0, 200.0);

/// The elevation steps of the scale in metres, and the km steps.
const ELEVATION_STEPS: [f64; 7] = [10.0, 20.0, 50.0, 100.0, 200.0, 500.0, 1000.0];
const KM_STEPS: [f64; 7] = [0.5, 1.0, 2.0, 5.0, 10.0, 20.0, 50.0];

/// The profile of `section` of `series`, with the water of `content`. Nothing without two
/// elevations on the section.
pub(super) fn svg(
    series: &[(f64, f64)],
    content: &Content<'_>,
    section: Section,
    last: bool,
) -> String {
    let part = profile::cut(series, (section.from_m, section.to_m));
    let Some(values) = profile::sample(part, POINTS).filter(|_| part.len() > 1) else {
        return "<div class=\"profile\"><span class=\"dim\">No elevations on this part.</span></div>"
            .to_owned();
    };
    let (low, high) = part
        .iter()
        .fold((f64::MAX, f64::MIN), |(low, high), &(_, value)| {
            (low.min(value), high.max(value))
        });
    let step = nice(high - low, &ELEVATION_STEPS, 4.0);
    let (bottom, top) = ((low / step).floor() * step, (high / step).ceil() * step);
    let span = (top - bottom).max(1.0);
    let y = |value: f64| CURVE - (value - bottom) / span * CURVE;
    let width = (section.to_m - section.from_m).max(1.0);
    let x = |metres: f64| (metres - section.from_m) / width * 1000.0;
    let step_x = 1000.0 / (values.len() - 1).max(1) as f64;
    let points: Vec<String> = values
        .iter()
        .enumerate()
        .map(|(index, &value)| format!("{:.1},{:.1}", index as f64 * step_x, y(value)))
        .collect();
    let mut grid = Vec::new();
    let mut labels = Vec::new();
    let mut level = bottom;
    while level <= top + 0.5 {
        grid.push(format!(
            "<line x1=\"0\" y1=\"{0:.1}\" x2=\"1000\" y2=\"{0:.1}\" stroke=\"#ccc\" \
             stroke-width=\"0.5\" vector-effect=\"non-scaling-stroke\"/>",
            y(level)
        ));
        labels.push(format!(
            "<span class=\"y\" style=\"top:{:.2}%\">{level:.0}</span>",
            y(level) / BAND.1 * 100.0
        ));
        level += step;
    }
    let km_step = nice(width / 1000.0, &KM_STEPS, 8.0) * 1000.0;
    let mut mark = (section.from_m / km_step).ceil() * km_step;
    while mark <= section.to_m {
        labels.push(format!(
            "<span class=\"x\" style=\"left:{:.2}%\">{}</span>",
            x(mark) / 10.0,
            escape(&tracks::km_number(tuilibr::cells::round_to_u32(mark)))
        ));
        mark += km_step;
    }
    let ticks: Vec<String> = content
        .rows
        .iter()
        .filter(|row| {
            row.group() == Some(PoiGroup::Water) && section.holds(f64::from(row.at_m()), last)
        })
        .map(|row| {
            format!(
                "<line x1=\"{0:.1}\" y1=\"{1}\" x2=\"{0:.1}\" y2=\"{2}\" stroke=\"#0a6bb3\" \
                 stroke-width=\"1.5\" vector-effect=\"non-scaling-stroke\"/>",
                x(f64::from(row.at_m())),
                BAND.0,
                BAND.1
            )
        })
        .collect();
    format!(
        "<div class=\"profile\"><svg viewBox=\"0 0 1000 {}\" preserveAspectRatio=\"none\">{}\
         <polyline fill=\"none\" stroke=\"#000\" stroke-width=\"1.5\" \
         vector-effect=\"non-scaling-stroke\" points=\"{}\"/>{}</svg>{}</div>",
        BAND.1,
        grid.concat(),
        points.join(" "),
        ticks.concat(),
        labels.concat()
    )
}

/// The smallest step of `steps` that cuts `span` into at most `most` parts.
fn nice(span: f64, steps: &[f64], most: f64) -> f64 {
    steps
        .iter()
        .copied()
        .find(|&step| span / step <= most)
        .unwrap_or_else(|| steps.last().copied().unwrap_or(1.0))
}
