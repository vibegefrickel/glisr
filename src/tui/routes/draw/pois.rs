//! The boxes of the POIs, one per group: one line per POI of the group on the track on top,
//! with the km, the category, the name and the distance from the track. A POI without a name
//! shows only its category. The state of the fetch follows: a running fetch, an error or a note.
//! A box shows no opening hours, because the name needs the room of the narrow grid column.

use ratatui::{
    style::{Color, Style},
    text::{Line, Span},
};

use crate::{
    model::{Adventure, AdventureId, Poi, PoiGroup, TrackKind},
    pois::facts,
    tui::{
        frame::{self, display_width, truncate_width},
        routes::{app::App, draw::poi_color},
    },
};

/// The colour of a POI group in the terminal: the marks on the braille map and the category
/// word in the box.
pub(super) const fn group_color(group: PoiGroup) -> Color {
    poi_color(group)
}

/// The lines of the POIs of `group`, one per row of `App::poi_rows`, and the lines of the state
/// of the fetch after them. Each box of POIs names the state of the fetch.
pub(super) fn poi_lines(
    app: &App,
    adventure: &Adventure,
    group: PoiGroup,
    (width, text_lines): (usize, impl Fn(&str, usize) -> Vec<Line<'static>>),
) -> Vec<Line<'static>> {
    let Some((kind, _)) = app.shown_pois(adventure) else {
        let text = "No track, so no POIs.";
        return vec![Line::from(Span::styled(text, frame::note()))];
    };
    let pois = app.listed_pois(adventure, group);
    let key = (adventure.id, kind);
    let mut state = fetch_state(app, key);
    if pois.is_empty() && state.is_empty() {
        state.push(if app.pois.asked.contains(&key) {
            "None along the track.".to_owned()
        } else {
            NOT_FETCHED.to_owned()
        });
    }
    let focused = app.focus_of(adventure.id);
    let all: Vec<&Poi> = app
        .shown_pois(adventure)
        .map_or_else(Vec::new, |(_, pois)| pois.iter().collect());
    let numbers = facts::numbers(&all, facts::row_m(adventure.activity));
    let mut lines: Vec<Line<'static>> = app
        .poi_rows(adventure, group)
        .iter()
        .map(|row| {
            let shown = row
                .iter()
                .any(|poi| focused.is_some_and(|focus| focus.is(poi)));
            let number = row
                .first()
                .and_then(|poi| numbers.get(&poi.key()))
                .copied()
                .unwrap_or_default();
            poi_line(row, number, shown, width)
        })
        .collect();
    lines.extend(
        state
            .iter()
            .flat_map(|text| text_lines(text, width))
            .map(|line| line.style(frame::note())),
    );
    lines
}

/// The note of POIs that the track did not ask for yet.
const NOT_FETCHED: &str = "Not fetched yet. r fetches them.";

/// The state of the fetch of the POIs of the track `key`: a running fetch, an error or a note.
fn fetch_state(app: &App, key: (AdventureId, TrackKind)) -> Vec<String> {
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
    state
}

/// The lines of the box `Water gaps`: the stretch to the first water point, each stretch of
/// `facts::gap_min_m` or more without one along the track on top, and the stretch after the last
/// water point, the longest in bold, then the state of the fetch of the POIs.
pub(super) fn water_gap_lines(
    app: &App,
    adventure: &Adventure,
    (width, text_lines): (usize, impl Fn(&str, usize) -> Vec<Line<'static>>),
) -> Vec<Line<'static>> {
    let Some((kind, _)) = app.shown_pois(adventure) else {
        let text = "No track, so no water gaps.";
        return vec![Line::from(Span::styled(text, frame::note()))];
    };
    let key = (adventure.id, kind);
    let mut state = fetch_state(app, key);
    let stored = adventure
        .track(kind)
        .is_some_and(|track| !track.pois.is_empty());
    // While a fetch runs, the gaps wait for its POIs. A fetch that failed or stopped early gives
    // no gap, because its empty list reads as a track without water.
    let fetched = app.pois.asked.contains(&key)
        && app.pois.error_of(key).is_none()
        && app.pois.note_of(key).is_none();
    let asked = (stored || fetched) && app.pois.loading != Some(key);
    let length = adventure
        .track(kind)
        .map_or(0, |track| track.stats.distance_m);
    let min_m = facts::gap_min_m(adventure.activity);
    let gaps = if asked {
        facts::water_gaps(&app.listed_pois(adventure, PoiGroup::Water), length, min_m)
    } else {
        if state.is_empty() {
            state.push(NOT_FETCHED.to_owned());
        }
        Vec::new()
    };
    let short = |gap: &facts::Gap| gap.to_m - gap.from_m < min_m;
    if asked && gaps.iter().all(short) && state.is_empty() {
        let text = format!("No stretch of {} km or more without water.", min_m / 1000);
        state.push(text);
    }
    let longest = gaps.iter().map(|gap| gap.to_m - gap.from_m).max();
    let mut lines: Vec<Line<'static>> = gaps
        .iter()
        .map(
            |&facts::Gap {
                 from_m: from,
                 to_m: to,
                 first,
                 last,
             }| {
                let text = format!(
                    "km {:.1}–{:.1}  {:.1} km",
                    f64::from(from) / 1000.0,
                    f64::from(to) / 1000.0,
                    f64::from(to - from) / 1000.0
                );
                let style = if Some(to - from) == longest {
                    frame::heading()
                } else {
                    Style::new()
                };
                let mut spans = vec![Span::styled(text, style)];
                if first {
                    spans.push(Span::styled("  first water", frame::note()));
                } else if last {
                    spans.push(Span::styled("  last water", frame::note()));
                }
                Line::from(spans)
            },
        )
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

/// One row in `width` cells: its `number` along the track (`facts::numbers`), the km of its
/// first POI, the category, the name and the distance from the track of the nearest POI. A row
/// of several POIs shows their count and their names. The category takes the colour of its
/// group. A row with the POI in the centre of the map gets a `◆`.
fn poi_line(row: &[&Poi], number: usize, focused: bool, width: usize) -> Line<'static> {
    let Some(first) = row.first() else {
        return Line::default();
    };
    let at = format!(
        "{}{number:>3} {:>6}  ",
        if focused { "◆ " } else { "" },
        km(first.at_m)
    );
    let category = format!("{:<8}", first.category.short());
    let left = format!("{at}{category}  ");
    let off = row.iter().map(|poi| poi.off_m).min().unwrap_or_default();
    let right = format!(" {:>6}", format!("{off}m"));
    let room = width.saturating_sub(display_width(&left) + display_width(&right));
    let names: Vec<&str> = row.iter().filter_map(|poi| poi.name.as_deref()).collect();
    let text = if row.len() > 1 {
        format!("{}× {}", row.len(), names.join(", "))
    } else {
        names.concat()
    };
    let name = truncate_width(text.trim_end(), room);
    let fill = " ".repeat(room.saturating_sub(display_width(&name)));
    let color = group_color(first.category.group());
    Line::from(vec![
        Span::raw(at),
        Span::styled(category, Style::new().fg(color)),
        Span::raw("  "),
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
            tags: std::collections::BTreeMap::new(),
        };
        let drawn = poi_line(&[&poi], 12, false, 40);
        let line = text(&drawn);
        assert_eq!(line, " 12   39km  market    Invented M…   400m");
        let category = &drawn.spans[1];
        assert_eq!(category.content, "market  ");
        assert_eq!(category.style.fg, Some(group_color(PoiGroup::Food)));
        assert_eq!(display_width(&line), 40);
        let short = Poi {
            name: Some("Shop".to_owned()),
            opening_hours: Some("Mo-Fr 07:00-18:00;\n  Sa 07:00-12:00".to_owned()),
            tags: std::collections::BTreeMap::new(),
            ..poi
        };
        let line = text(&poi_line(&[&short], 12, true, 70));
        assert!(line.starts_with("◆  12   39km  market    Shop "), "{line}");
        assert!(line.ends_with(" 400m"), "{line}");
        assert!(!line.contains("Mo-Fr"), "{line}");
    }

    #[test]
    fn the_category_word_takes_the_colour_of_its_group() {
        let cases = [
            (PoiCategory::Spring, "spring  ", PoiGroup::Water),
            (PoiCategory::Cafe, "cafe    ", PoiGroup::Food),
            (PoiCategory::OldTree, "tree    ", PoiGroup::Sights),
            (PoiCategory::Shelter, "shelter ", PoiGroup::StayAndGo),
        ];
        for (category, word, group) in cases {
            let poi = Poi {
                osm_id: "node/1".to_owned(),
                category,
                name: Some("Invented".to_owned()),
                at: Coordinate {
                    latitude: 50.9,
                    longitude: 10.3,
                },
                at_m: 900,
                off_m: 40,
                opening_hours: None,
                tags: std::collections::BTreeMap::new(),
            };
            let line = poi_line(&[&poi], 12, false, 40);
            assert_eq!(line.spans[1].content, word);
            assert_eq!(line.spans[1].style.fg, Some(group_color(group)));
        }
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
