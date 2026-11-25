//! The parse of a text with two numbers and a comma, for example `51.3396, 12.3713`.

use anyhow::{Context, bail};

/// A pair of degrees, both in range.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Coordinates {
    pub(crate) latitude: f64,
    pub(crate) longitude: f64,
}

/// Spaces around the numbers do not matter. A text without a comma, a third number and a value
/// out of range are errors. The comma is the only separator, because a comma can also be the
/// decimal mark in some languages.
pub(crate) fn parse(text: &str) -> anyhow::Result<Coordinates> {
    let parts: Vec<&str> = text.split(',').collect();
    let [latitude, longitude] = parts.as_slice() else {
        bail!("write the coordinates as two numbers with one comma, like 51.3396, 12.3713");
    };
    let latitude = number(latitude, "latitude", 90.0)?;
    let longitude = number(longitude, "longitude", 180.0)?;
    Ok(Coordinates {
        latitude,
        longitude,
    })
}

/// `None` for a text that is not two numbers with one comma, so the caller searches the text.
/// Two numbers out of range give the range error, not a search for the numbers.
pub(crate) fn of_text(text: &str) -> Option<anyhow::Result<Coordinates>> {
    let parts: Vec<&str> = text.split(',').collect();
    let numbers = parts.len() == 2 && parts.iter().all(|part| part.trim().parse::<f64>().is_ok());
    numbers.then(|| parse(text))
}

fn number(text: &str, name: &str, limit: f64) -> anyhow::Result<f64> {
    let value: f64 = text
        .trim()
        .parse()
        .with_context(|| format!("the {name} `{}` is not a number", text.trim()))?;
    if !(-limit..=limit).contains(&value) {
        bail!("the {name} must be from -{limit} to {limit}, but it is {value}");
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair(text: &str) -> (f64, f64) {
        let coordinates = parse(text).unwrap();
        (coordinates.latitude, coordinates.longitude)
    }

    #[test]
    fn the_variants_parse() {
        assert_eq!(pair("51.3396, 12.3713"), (51.3396, 12.3713));
        assert_eq!(pair("51.3396,12.3713"), (51.3396, 12.3713));
        assert_eq!(pair("-33.85, 151.21"), (-33.85, 151.21));
        assert_eq!(pair("  1 ,  -2  "), (1.0, -2.0));
        assert_eq!(pair("+90,-180"), (90.0, -180.0));
    }

    #[test]
    fn only_two_numbers_with_one_comma_are_coordinates() {
        of_text("51.3396, 12.3713").unwrap().unwrap();
        of_text("91, 12").unwrap().unwrap_err();
        for text in ["Leipzig", "Leipzig, Saxony", "51.3, 12.3, 100", "51.3", ""] {
            assert!(of_text(text).is_none(), "{text}");
        }
    }

    #[test]
    fn a_text_without_a_comma_is_an_error() {
        for text in ["51.3396 12.3713", "51.3396", ""] {
            let error = parse(text).unwrap_err();
            assert!(format!("{error}").contains("one comma"), "{text}");
        }
    }

    #[test]
    fn a_third_number_is_an_error() {
        parse("51.3, 12.3, 100").unwrap_err();
        parse("51.3, 12.3,").unwrap_err();
    }

    #[test]
    fn a_text_that_is_no_number_names_the_part() {
        let error = parse("north, 12.3").unwrap_err();
        assert!(format!("{error:#}").contains("the latitude `north` is not a number"));
        let error = parse("51.3, ").unwrap_err();
        assert!(format!("{error:#}").contains("the longitude `` is not a number"));
        parse("nan, 1").unwrap_err();
        parse("inf, 1").unwrap_err();
    }

    #[test]
    fn a_value_out_of_range_names_the_limit() {
        for text in ["90.1, 0", "-91, 0"] {
            let error = parse(text).unwrap_err();
            assert!(format!("{error}").contains("the latitude must be from -90 to 90"));
        }
        for text in ["0, 180.1", "0, -181"] {
            let error = parse(text).unwrap_err();
            assert!(format!("{error}").contains("the longitude must be from -180 to 180"));
        }
    }
}
