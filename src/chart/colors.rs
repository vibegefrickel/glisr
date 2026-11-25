//! The colors of the charts as xterm 256-color indexes: the gradient of the temperature curve,
//! the blue ramp of the rain bars, the white of snow, the light blue of the rain scale and the
//! dark blue of 0 °C. The gradient and the ramp come from the script of v2.wttr.in.
//!
//! This table is a deliberate exception to the palette rule of glisr and its sibling projects,
//! which use only the 16 slots of the terminal palette. The maintainer decided on it, so that the
//! curve shows the temperature in color as v2.wttr.in does. Every 256-color index of glisr lives
//! in this file.
//!
//! The maintainer made a second exception: the line of the current time in the band of today is
//! `Color::Red` in bold, as the now line of agendr, and not `frame::accent()`. Its style lives in
//! `now_style` of `src/tui/weather/draw/bands/mod.rs`.

/// The steps of the temperature gradient: the lowest temperature of a step in °C and its index.
/// Blue below -10 °C, through cyan and green, to yellow at 20 °C, orange at 25 °C and red at
/// 30 °C and more.
pub(crate) const TEMPERATURE_STEPS: [(f64, u8); 13] = [
    (f64::NEG_INFINITY, 21),
    (-10.0, 27),
    (-5.0, 33),
    (0.0, 39),
    (4.0, 44),
    (8.0, 49),
    (12.0, 47),
    (16.0, 118),
    (20.0, 226),
    (23.0, 220),
    (25.0, 214),
    (28.0, 208),
    (30.0, 196),
];

/// The steps of the rain bars, as v2.wttr.in colors them: the least rain probability of a step in
/// % and its index. The pure blue ramp of the xterm cube runs from #00005f for an unlikely rain
/// to #0000ff for a rain of 80 % and more. The height of a bar is the amount of rain.
pub(crate) const RAIN_STEPS: [(f64, u8); 5] = [
    (f64::NEG_INFINITY, 17),
    (20.0, 18),
    (40.0, 19),
    (60.0, 20),
    (80.0, 21),
];

/// The light blue of the rain scale labels in the gutter, #5fafff. The blues of the rain ramp
/// are too dark to read on a dark background.
pub(crate) const RAIN_LABEL: u8 = 75;

/// The dark blue of the line at 0 °C in the curve and of the frost glyph in the gutter. It stays
/// apart from the rain ramp.
pub(crate) const FREEZING: u8 = 25;

/// The white of a rain bar with snowfall, #eeeeee. It stands apart from the blue ramp.
pub(crate) const SNOW: u8 = 255;

/// The index of the temperature `celsius` in the gradient.
pub(crate) fn temperature(celsius: f64) -> u8 {
    step_of(&TEMPERATURE_STEPS, celsius)
}

/// The index of the rain probability `percent`. An hour without a probability takes 0 %.
pub(crate) fn rain(percent: f64) -> u8 {
    step_of(&RAIN_STEPS, percent)
}

/// The index of a rain bar: the white of snow when its hours have snowfall, else the blue of
/// the rain probability `percent`.
pub(crate) fn bar(percent: f64, snowfall: f64) -> u8 {
    if snowfall > 0.0 { SNOW } else { rain(percent) }
}

/// The index of the last step that starts at `value` or below it.
fn step_of(steps: &[(f64, u8)], value: f64) -> u8 {
    steps
        .iter()
        .rev()
        .find(|(lowest, _)| *lowest <= value)
        .map_or(steps[0].1, |&(_, index)| index)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_temperature_step_starts_at_its_bound() {
        for pair in TEMPERATURE_STEPS.windows(2) {
            let (lowest, index) = pair[1];
            assert_eq!(temperature(lowest), index, "{lowest} °C");
            assert_eq!(temperature(lowest - 0.1), pair[0].1, "below {lowest} °C");
        }
    }

    #[test]
    fn the_gradient_runs_from_blue_to_red() {
        assert_eq!(temperature(-40.0), 21, "blue below -10 °C");
        assert_eq!(temperature(f64::NEG_INFINITY), 21);
        assert_eq!(temperature(20.5), 226, "yellow at 20 °C");
        assert_eq!(temperature(25.0), 214, "orange at 25 °C");
        assert_eq!(temperature(30.0), 196, "red at 30 °C");
        assert_eq!(temperature(45.0), 196, "red above 30 °C");
        assert_eq!(temperature(f64::NAN), 21, "no value takes the first step");
    }

    #[test]
    fn the_steps_rise_and_every_index_is_a_color_of_the_256_cube() {
        for steps in [&TEMPERATURE_STEPS[..], &RAIN_STEPS[..]] {
            assert!(steps.windows(2).all(|pair| pair[0].0 < pair[1].0));
            assert!(steps.iter().all(|&(_, index)| index >= 16));
            let mut indexes: Vec<u8> = steps.iter().map(|&(_, index)| index).collect();
            indexes.dedup();
            assert_eq!(indexes.len(), steps.len(), "two neighbours share a color");
        }
        assert_eq!(TEMPERATURE_STEPS.len(), 13);
        let ramp: Vec<u8> = RAIN_STEPS.iter().map(|&(_, index)| index).collect();
        assert!(!ramp.contains(&FREEZING), "0 °C stays apart from the rain");
        assert!(
            !ramp.contains(&RAIN_LABEL),
            "the scale is lighter than the bars"
        );
    }

    #[test]
    fn the_rain_probability_runs_up_the_blue_ramp_of_v2_wttr_in() {
        assert_eq!(rain(0.0), 17);
        assert_eq!(rain(19.0), 17);
        assert_eq!(rain(20.0), 18);
        assert_eq!(rain(40.0), 19);
        assert_eq!(rain(60.0), 20);
        assert_eq!(rain(79.0), 20);
        assert_eq!(rain(80.0), 21);
        assert_eq!(rain(100.0), 21);
        for pair in RAIN_STEPS.windows(2) {
            assert_eq!(rain(pair[1].0 - 0.01), pair[0].1);
        }
    }

    #[test]
    fn a_bar_with_snowfall_is_white_and_not_blue() {
        assert_eq!(bar(90.0, 0.2), SNOW);
        assert_eq!(bar(0.0, 0.01), 255);
        assert_eq!(bar(90.0, 0.0), rain(90.0));
        assert!(!RAIN_STEPS.iter().any(|&(_, index)| index == SNOW));
    }
}
