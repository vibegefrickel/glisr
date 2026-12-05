//! The box `Along the track`: one line per POI with a name of the track on top, with the
//! km, the category, the name and the distance from the track. A POI without a name does not
//! show. The state of the fetch follows: a running fetch, an error or a note. The box shows no
//! opening hours, because the name needs the room of the narrow grid column.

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

/// The lines of the POIs, one per POI in the order of `App::named_pois`, and the lines of the
/// state of the fetch after them.
pub(super) fn poi_lines(
    app: &App,
    adventure: &Adventure,
    width: usize,
    text_lines: impl Fn(&str, usize) -> Vec<Line<'static>>,
) -> Vec<Line<'static>> {
    let Some((kind, _)) = app.shown_pois(adventure) else {
        let text = "No track, so no POIs.";
        return vec![Line::from(Span::styled(text, frame::note()))];
    };
    let pois = app.named_pois(adventure);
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
    lines.extend(
        state
            .iter()
            .flat_map(|text| text_lines(text, width))
            .map(|line| line.style(frame::note())),
    );
    lines
}

/// The km of a POI along the track, with the unit at the number: one decimal below 10 km
/// (`0.9km`), whole km from there (`11km`).
fn km(metres: u32) -> String {
    let km = f64::from(metres) / 1000.0;
    if metres < 9_950 {
        format!("{km:.1}km")
    } else {
        format!("{km:.0}km")
    }
}

/// One POI in `width` cells: the name gets the room that the other parts leave. The POI in the
/// centre of the map gets a `◆`.
fn poi_line(poi: &Poi, focused: bool, width: usize) -> Line<'static> {
    let left = format!(
        "{}{:>6}  {:<8}  ",
        if focused { "◆ " } else { "" },
        km(poi.at_m),
        poi.category.short()
    );
    let off = format!("{}m", poi.off_m);
    let right = format!(" {off:>6}");
    let room = width.saturating_sub(display_width(&left) + display_width(&right));
    let name = truncate_width(poi.name.as_deref().unwrap_or_default(), room);
    let fill = " ".repeat(room.saturating_sub(display_width(&name)));
    Line::from(vec![
        Span::raw(left),
        Span::raw(name),
        Span::raw(fill),
        Span::styled(right, frame::note()),
    ])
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
    fn a_poi_line_cuts_the_name_and_keeps_the_distance_without_the_opening_hours() {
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
        let line = text(&poi_line(&poi, false, 40));
        assert_eq!(line, "  39km  market    Invented Marke…   400m");
        assert_eq!(display_width(&line), 40);
        let short = Poi {
            name: Some("Shop".to_owned()),
            opening_hours: Some("Mo-Fr 07:00-18:00;\n  Sa 07:00-12:00".to_owned()),
            ..poi
        };
        let line = text(&poi_line(&short, true, 70));
        assert!(line.starts_with("◆   39km  market    Shop "), "{line}");
        assert!(line.ends_with(" 400m"), "{line}");
        assert!(!line.contains("Mo-Fr"), "{line}");
    }

    #[test]
    fn the_km_have_one_decimal_below_10_km_and_none_from_there() {
        assert_eq!(km(0), "0.0km");
        assert_eq!(km(940), "0.9km");
        assert_eq!(km(9_940), "9.9km");
        assert_eq!(km(9_960), "10km");
        assert_eq!(km(11_400), "11km");
        assert_eq!(km(169_300), "169km");
    }
}
