//! The elevation profile of a track, pure: the elevation at equal steps of the distance, for the
//! braille curve.

use super::braille::Range;

/// The elevation at `count` equal steps from the first to the last distance of `series`, with
/// linear steps between the points. `series` holds the distance along the track and the
/// elevation of each point, the distance rising. `None` without two points or without a
/// distance.
pub(crate) fn sample(series: &[(f64, f64)], count: usize) -> Option<Vec<f64>> {
    let (&(first, _), &(last, _)) = (series.first()?, series.last()?);
    let length = last - first;
    if series.len() < 2 || length <= 0.0 || count == 0 {
        return None;
    }
    let mut next = 0;
    let values = (0..count)
        .map(|step| {
            let at = if count == 1 {
                first
            } else {
                first + length * step as f64 / (count - 1) as f64
            };
            while next + 1 < series.len() && series[next + 1].0 < at {
                next += 1;
            }
            let (before, after) = (series[next], series[(next + 1).min(series.len() - 1)]);
            let span = after.0 - before.0;
            if span <= 0.0 {
                before.1
            } else {
                before.1 + (after.1 - before.1) * ((at - before.0) / span).clamp(0.0, 1.0)
            }
        })
        .collect();
    Some(values)
}

/// The lowest and the highest elevation of `values`, for the scale of the curve.
pub(crate) fn range(values: &[f64]) -> Option<Range> {
    let lowest = values.iter().copied().reduce(f64::min)?;
    let highest = values.iter().copied().reduce(f64::max)?;
    Some(Range { lowest, highest })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_samples_step_evenly_over_the_distance() {
        let series = [(0.0, 100.0), (1000.0, 200.0), (3000.0, 0.0)];
        let values = sample(&series, 4).unwrap();
        assert_eq!(values, [100.0, 200.0, 100.0, 0.0]);
    }

    #[test]
    fn the_samples_stay_within_the_values() {
        let series: Vec<(f64, f64)> = (0..=100)
            .map(|metre| (f64::from(metre), f64::from(metre % 10)))
            .collect();
        let values = sample(&series, 11).unwrap();
        assert!(
            values.iter().all(|&value| (0.0..=9.0).contains(&value)),
            "{values:?}"
        );
    }

    #[test]
    fn too_little_data_gives_no_profile() {
        assert_eq!(sample(&[], 10), None);
        assert_eq!(sample(&[(0.0, 100.0)], 10), None);
        assert_eq!(sample(&[(5.0, 100.0), (5.0, 120.0)], 10), None);
        assert_eq!(sample(&[(0.0, 100.0), (10.0, 120.0)], 0), None);
        assert_eq!(sample(&[(0.0, 100.0), (10.0, 120.0)], 1), Some(vec![100.0]));
    }

    #[test]
    fn the_range_spans_the_values() {
        assert_eq!(
            range(&[300.0, 120.0, 770.0]),
            Some(Range {
                lowest: 120.0,
                highest: 770.0
            })
        );
        assert_eq!(range(&[]), None);
    }

    #[test]
    fn two_points_at_one_distance_give_the_first_value() {
        let series = [(0.0, 5.0), (0.0, 6.0), (10.0, 7.0)];
        let values = sample(&series, 3).unwrap();
        assert_eq!(values[0], 5.0);
    }
}
