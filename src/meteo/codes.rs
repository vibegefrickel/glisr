//! The WMO weather codes of Open-Meteo with a Nerd Font glyph for the day, a glyph for the night,
//! and an English text. `pictures.rs` maps the code to its Phosphor icon and palette tint.

use ratatui::style::Color;

/// The glyph of an unknown code: `weather-na`.
const UNKNOWN: char = '\u{e374}';

/// What a weather code looks like on the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Condition {
    code: u8,
    day_glyph: char,
    night_glyph: char,
    /// The English text of the code.
    pub(crate) text: &'static str,
}

impl Condition {
    /// The hourly `is_day` value selects the night glyph.
    pub(crate) const fn glyph(self, is_day: bool) -> char {
        if is_day {
            self.day_glyph
        } else {
            self.night_glyph
        }
    }

    /// The icon and tint of the place entry and of the header. `is_day` selects the night form.
    pub(crate) const fn picture(self, is_day: bool) -> (tuilibr::icons::Icon, Color) {
        crate::meteo::pictures::picture(self.code, is_day)
    }
}

/// An unknown code (a code that a later version of Open-Meteo adds) gets a fallback.
pub(crate) const fn condition(code: u8) -> Condition {
    const CLEAR: (char, char) = ('\u{e30d}', '\u{e32b}');
    const PARTLY_CLOUDY: (char, char) = ('\u{e302}', '\u{e379}');
    const OVERCAST: (char, char) = ('\u{e312}', '\u{e37e}');
    const FOG: (char, char) = ('\u{e303}', '\u{e313}');
    const DRIZZLE: (char, char) = ('\u{e31b}', '\u{e31b}');
    const SLEET: (char, char) = ('\u{e3ad}', '\u{e3ad}');
    const RAIN: (char, char) = ('\u{e318}', '\u{e318}');
    const SNOW: (char, char) = ('\u{e31a}', '\u{e31a}');
    const SHOWERS: (char, char) = ('\u{e309}', '\u{e326}');
    const SNOW_SHOWERS: (char, char) = ('\u{e30a}', '\u{e31a}');
    const THUNDERSTORM: (char, char) = ('\u{e30f}', '\u{e31d}');
    const HAIL: (char, char) = ('\u{e314}', '\u{e314}');
    let ((day_glyph, night_glyph), text) = match code {
        0 => (CLEAR, "Clear sky"),
        1 => (PARTLY_CLOUDY, "Mainly clear"),
        2 => (PARTLY_CLOUDY, "Partly cloudy"),
        3 => (OVERCAST, "Overcast"),
        45 => (FOG, "Fog"),
        48 => (FOG, "Rime fog"),
        51 => (DRIZZLE, "Light drizzle"),
        53 => (DRIZZLE, "Moderate drizzle"),
        55 => (DRIZZLE, "Dense drizzle"),
        56 => (SLEET, "Light freezing drizzle"),
        57 => (SLEET, "Dense freezing drizzle"),
        61 => (RAIN, "Slight rain"),
        63 => (RAIN, "Moderate rain"),
        65 => (RAIN, "Heavy rain"),
        66 => (SLEET, "Light freezing rain"),
        67 => (SLEET, "Heavy freezing rain"),
        71 => (SNOW, "Slight snow"),
        73 => (SNOW, "Moderate snow"),
        75 => (SNOW, "Heavy snow"),
        77 => (SNOW, "Snow grains"),
        80 => (SHOWERS, "Slight rain showers"),
        81 => (SHOWERS, "Moderate rain showers"),
        82 => (SHOWERS, "Violent rain showers"),
        85 => (SNOW_SHOWERS, "Slight snow showers"),
        86 => (SNOW_SHOWERS, "Heavy snow showers"),
        95 => (THUNDERSTORM, "Thunderstorm"),
        96 => (HAIL, "Thunderstorm with slight hail"),
        // Open-Meteo sends 95, 96 and 99. WMO has 97 and 98 too: they get the icons of 95.
        97 => (THUNDERSTORM, "Heavy thunderstorm"),
        98 => (THUNDERSTORM, "Thunderstorm with sandstorm"),
        99 => (HAIL, "Thunderstorm with heavy hail"),
        _ => ((UNKNOWN, UNKNOWN), "Unknown weather"),
    };
    Condition {
        code,
        day_glyph,
        night_glyph,
        text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tuilibr::icons::Icon;

    /// The table "Icons" of `docs/PLAN.md`: the codes, the day glyph and the night glyph.
    const TABLE: [(&[u8], u32, u32); 12] = [
        (&[0], 0xe30d, 0xe32b),
        (&[1, 2], 0xe302, 0xe379),
        (&[3], 0xe312, 0xe37e),
        (&[45, 48], 0xe303, 0xe313),
        (&[51, 53, 55], 0xe31b, 0xe31b),
        (&[56, 57, 66, 67], 0xe3ad, 0xe3ad),
        (&[61, 63, 65], 0xe318, 0xe318),
        (&[71, 73, 75, 77], 0xe31a, 0xe31a),
        (&[80, 81, 82], 0xe309, 0xe326),
        (&[85, 86], 0xe30a, 0xe31a),
        (&[95, 97, 98], 0xe30f, 0xe31d),
        (&[96, 99], 0xe314, 0xe314),
    ];

    #[test]
    fn every_glyph_has_the_code_point_of_the_table() {
        for (codes, day, night) in TABLE {
            for &code in codes {
                let condition = condition(code);
                assert_eq!(u32::from(condition.glyph(true)), day, "day, code {code}");
                assert_eq!(
                    u32::from(condition.glyph(false)),
                    night,
                    "night, code {code}"
                );
            }
        }
    }

    #[test]
    fn every_code_of_open_meteo_has_its_own_text() {
        let codes = [
            0, 1, 2, 3, 45, 48, 51, 53, 55, 56, 57, 61, 63, 65, 66, 67, 71, 73, 75, 77, 80, 81, 82,
            85, 86, 95, 96, 97, 98, 99,
        ];
        let mut texts: Vec<_> = codes.iter().map(|&code| condition(code).text).collect();
        assert!(texts.iter().all(|text| *text != "Unknown weather"));
        texts.sort_unstable();
        texts.dedup();
        assert_eq!(texts.len(), codes.len());
    }

    #[test]
    fn the_glyphs_are_private_use_characters() {
        for code in 0..=99 {
            let glyph = condition(code).glyph(true);
            assert!(('\u{e000}'..='\u{f8ff}').contains(&glyph), "code {code}");
        }
    }

    #[test]
    fn an_unknown_code_has_a_fallback() {
        for code in [4, 10, 58, 100, 255] {
            let unknown = condition(code);
            assert_eq!(unknown.text, "Unknown weather");
            assert_eq!(unknown.glyph(true), UNKNOWN);
            assert_eq!(unknown.glyph(false), UNKNOWN);
            assert_eq!(unknown.picture(true), (Icon::Question, Color::Gray));
            assert_eq!(unknown.picture(false), (Icon::Question, Color::Gray));
        }
    }

    #[test]
    fn the_texts_match_the_codes() {
        assert_eq!(condition(0).text, "Clear sky");
        assert_eq!(condition(3).text, "Overcast");
        assert_eq!(condition(95).text, "Thunderstorm");
    }

    #[test]
    fn the_condition_keeps_its_code_for_the_picture_map() {
        assert_eq!(condition(0).picture(true), (Icon::Sun, Color::Yellow));
        assert_eq!(condition(0).picture(false), (Icon::Moon, Color::Gray));
    }
}
