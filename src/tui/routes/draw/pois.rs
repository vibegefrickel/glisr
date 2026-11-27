//! The section `Along the track` below the map: one line per POI of the track of the view, with
//! the km, the category, the name, the tag `opening_hours` and the distance from the track. The
//! state of the fetch follows: a running fetch, an error or a note.
//!
//! The tag shows as OSM gives it, cut to `HOURS_WIDTH` cells. The crate `opening-hours`, which
//! can tell `open` or `closed` on a date, needs `chrono`, and `cargo deny` rejects `chrono` as
//! unmaintained (RUSTSEC-2026-0543).

use ratatui::{
    style::Color,
    text::{Line, Span},
};

use crate::{
    model::{Adventure, Poi},
    tui::{
        frame::{self, display_width, truncate_width},
        routes::app::App,
    },
};

/// The colour of the POI marks on the braille map.
pub(super) const POI_COLOR: Color = Color::Rgb(0xf5, 0x9e, 0x0b);

/// The cells of the tag `opening_hours` in a POI line. `Mo-Sa 06:00-12:00` fits.
const HOURS_WIDTH: usize = 18;

/// The lines of the POIs, one per POI in the order of `App::shown_pois`, and the lines of the
/// state of the fetch after them. The first number is the count of the POI lines.
pub(super) fn poi_lines(
    app: &App,
    adventure: &Adventure,
    width: usize,
    text_lines: impl Fn(&str, usize) -> Vec<Line<'static>>,
) -> (usize, Vec<Line<'static>>) {
    let Some((kind, pois)) = app.shown_pois(adventure) else {
        let text = "No track, so no POIs.";
        return (0, vec![Line::from(Span::styled(text, frame::note()))]);
    };
    let key = (adventure.id, kind);
    let mut state = Vec::new();
    if app.pois.loading == Some(key) {
        state.push("Fetching the POIs…".to_owned());
    }
    if let Some(error) = app.pois.error_of(key) {
        state.push(format!(
            "The POIs do not load: {error}. r fetches them again."
        ));
    }
    if let Some(text) = app.pois.note_of(key) {
        state.push(format!("{text} r fetches the POIs again."));
    }
    if pois.is_empty() && state.is_empty() {
        state.push(if app.pois.asked.contains(&key) {
            "None along the track.".to_owned()
        } else {
            "Not fetched yet. r fetches them.".to_owned()
        });
    }
    let focused = app
        .focus_of(adventure.id)
        .map(|focus| focus.osm_id.as_str());
    let mut lines: Vec<Line<'static>> = pois
        .iter()
        .map(|poi| poi_line(poi, focused == Some(poi.osm_id.as_str()), width))
        .collect();
    let count = lines.len();
    lines.extend(
        state
            .iter()
            .flat_map(|text| text_lines(text, width))
            .map(|line| line.style(frame::note())),
    );
    (count, lines)
}

/// One POI in `width` cells: the name gets the room that the other parts leave. The POI in the
/// centre of the map gets a `◆`.
fn poi_line(poi: &Poi, focused: bool, width: usize) -> Line<'static> {
    let left = format!(
        "{}km {:>5.1}  {:<8}  ",
        if focused { "◆ " } else { "" },
        f64::from(poi.at_m) / 1000.0,
        poi.category.short()
    );
    let hours = poi.opening_hours.as_deref().map_or_else(String::new, hours);
    let off = format!("{} m off", poi.off_m);
    let right = format!("  {hours:<HOURS_WIDTH$} {off:>8}");
    let room = width.saturating_sub(display_width(&left) + display_width(&right));
    let name = truncate_width(poi.name.as_deref().unwrap_or("unnamed"), room);
    let fill = " ".repeat(room.saturating_sub(display_width(&name)));
    Line::from(vec![
        Span::raw(left),
        if poi.name.is_some() {
            Span::raw(name)
        } else {
            Span::styled(name, frame::note())
        },
        Span::raw(fill),
        Span::styled(right, frame::note()),
    ])
}

/// The tag `opening_hours` on one line in `HOURS_WIDTH` cells or fewer.
fn hours(tag: &str) -> String {
    let plain = tag.split_whitespace().collect::<Vec<_>>().join(" ");
    truncate_width(&plain, HOURS_WIDTH)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Coordinate, PoiCategory};

    fn text(line: &Line<'_>) -> String {
        line.spans
            .iter()
            .map(|span| span.content.as_ref())
            .collect()
    }

    #[test]
    fn a_poi_line_cuts_the_name_and_the_opening_hours_and_keeps_the_distance() {
        let poi = Poi {
            osm_id: "node/1".to_owned(),
            category: PoiCategory::Supermarket,
            name: Some("Invented Market of the Long Valley".to_owned()),
            at: Coordinate {
                latitude: 50.9,
                longitude: 10.3,
            },
            at_m: 38_940,
            off_m: 400,
            opening_hours: None,
        };
        let line = text(&poi_line(&poi, false, 64));
        assert_eq!(
            line,
            "km  38.9  market    Invented Mark…                     400 m off"
        );
        assert_eq!(display_width(&line), 64);
        let unnamed = Poi {
            name: None,
            opening_hours: Some("Mo-Fr 07:00-18:00;\n  Sa 07:00-12:00".to_owned()),
            ..poi
        };
        let line = text(&poi_line(&unnamed, true, 70));
        assert!(line.starts_with("◆ km  38.9  market    unnamed "), "{line}");
        assert!(line.ends_with("  Mo-Fr 07:00-18:00… 400 m off"), "{line}");
    }
}
