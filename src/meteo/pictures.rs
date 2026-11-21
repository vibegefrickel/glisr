//! The Phosphor icon and the palette tint of each WMO weather code, for the day and the night.
//! `tuilibr::icons` embeds and renders the icons, so glisr needs no picture files or network.

use ratatui::style::Color;
use tuilibr::icons::Icon;

/// The icon and the tint of `code` at one time of the day. An unknown code shows a question mark.
pub(crate) const fn picture(code: u8, is_day: bool) -> (Icon, Color) {
    const CLEAR_DAY: (Icon, Color) = (Icon::Sun, Color::Yellow);
    const CLEAR_NIGHT: (Icon, Color) = (Icon::Moon, Color::Gray);
    const PARTLY_CLOUDY_DAY: (Icon, Color) = (Icon::CloudSun, Color::Yellow);
    const PARTLY_CLOUDY_NIGHT: (Icon, Color) = (Icon::CloudMoon, Color::Gray);
    const OVERCAST: (Icon, Color) = (Icon::Cloud, Color::Gray);
    const FOG: (Icon, Color) = (Icon::CloudFog, Color::Gray);
    const DRIZZLE: (Icon, Color) = (Icon::CloudRain, Color::LightBlue);
    const SLEET: (Icon, Color) = (Icon::CloudSnow, Color::Cyan);
    const RAIN: (Icon, Color) = (Icon::CloudRain, Color::Blue);
    const SNOW: (Icon, Color) = (Icon::CloudSnow, Color::LightCyan);
    const THUNDERSTORM: (Icon, Color) = (Icon::CloudLightning, Color::Yellow);
    const HAIL: (Icon, Color) = (Icon::CloudLightning, Color::LightYellow);
    const UNKNOWN: (Icon, Color) = (Icon::Question, Color::Gray);
    let (day, night) = match code {
        0 => (CLEAR_DAY, CLEAR_NIGHT),
        1 | 2 => (PARTLY_CLOUDY_DAY, PARTLY_CLOUDY_NIGHT),
        3 => (OVERCAST, OVERCAST),
        45 | 48 => (FOG, FOG),
        51 | 53 | 55 => (DRIZZLE, DRIZZLE),
        56 | 57 | 66 | 67 => (SLEET, SLEET),
        61 | 63 | 65 | 80..=82 => (RAIN, RAIN),
        71 | 73 | 75 | 77 | 85 | 86 => (SNOW, SNOW),
        95 | 97 | 98 => (THUNDERSTORM, THUNDERSTORM),
        96 | 99 => (HAIL, HAIL),
        _ => (UNKNOWN, UNKNOWN),
    };
    if is_day { day } else { night }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The icon map: each group of codes, its day and night icon, and its day and night tint.
    const TABLE: &[(&[u8], Icon, Icon, Color, Color)] = &[
        (&[0], Icon::Sun, Icon::Moon, Color::Yellow, Color::Gray),
        (
            &[1, 2],
            Icon::CloudSun,
            Icon::CloudMoon,
            Color::Yellow,
            Color::Gray,
        ),
        (&[3], Icon::Cloud, Icon::Cloud, Color::Gray, Color::Gray),
        (
            &[45, 48],
            Icon::CloudFog,
            Icon::CloudFog,
            Color::Gray,
            Color::Gray,
        ),
        (
            &[51, 53, 55],
            Icon::CloudRain,
            Icon::CloudRain,
            Color::LightBlue,
            Color::LightBlue,
        ),
        (
            &[56, 57, 66, 67],
            Icon::CloudSnow,
            Icon::CloudSnow,
            Color::Cyan,
            Color::Cyan,
        ),
        (
            &[61, 63, 65],
            Icon::CloudRain,
            Icon::CloudRain,
            Color::Blue,
            Color::Blue,
        ),
        (
            &[71, 73, 75, 77],
            Icon::CloudSnow,
            Icon::CloudSnow,
            Color::LightCyan,
            Color::LightCyan,
        ),
        (
            &[80, 81, 82],
            Icon::CloudRain,
            Icon::CloudRain,
            Color::Blue,
            Color::Blue,
        ),
        (
            &[85, 86],
            Icon::CloudSnow,
            Icon::CloudSnow,
            Color::LightCyan,
            Color::LightCyan,
        ),
        (
            &[95, 97, 98],
            Icon::CloudLightning,
            Icon::CloudLightning,
            Color::Yellow,
            Color::Yellow,
        ),
        (
            &[96, 99],
            Icon::CloudLightning,
            Icon::CloudLightning,
            Color::LightYellow,
            Color::LightYellow,
        ),
    ];

    #[test]
    fn every_code_has_the_icon_and_tint_of_the_table() {
        for &(codes, day, night, day_tint, night_tint) in TABLE {
            for &code in codes {
                assert_eq!(picture(code, true), (day, day_tint), "day, code {code}");
                assert_eq!(
                    picture(code, false),
                    (night, night_tint),
                    "night, code {code}"
                );
            }
        }
    }

    #[test]
    fn an_unknown_code_shows_a_gray_question_mark() {
        for code in [4, 10, 58, 100, 255] {
            assert_eq!(picture(code, true), (Icon::Question, Color::Gray));
            assert_eq!(picture(code, false), (Icon::Question, Color::Gray));
        }
    }
}
