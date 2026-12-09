//! The protected areas on the screen. The tests cover the stats of the header, the section
//! below the map, the state of a fetch and the braille map without a band along the sections.
//! The section lists the areas without a mark.

use super::*;
use crate::model::{AreaClass, AreaSection, AreaSource};

fn section(
    source: AreaSource,
    class: AreaClass,
    name: &str,
    from_m: u32,
    to_m: u32,
) -> AreaSection {
    AreaSection {
        source,
        class,
        name: name.to_owned(),
        area_id: format!("{}-{name}", class.key()),
        from_m,
        to_m,
    }
}

/// The ridge with two areas along its tracked track.
pub(super) fn with_areas() -> App {
    let mut app = on_ridge();
    let id = app.selected().unwrap().id;
    let adventure = app
        .adventures
        .iter_mut()
        .find(|adventure| adventure.id == id)
        .unwrap();
    let tracked = adventure
        .tracks
        .iter_mut()
        .find(|track| track.kind == TrackKind::Tracked)
        .unwrap();
    tracked.areas = vec![
        section(
            AreaSource::Bfn,
            AreaClass::Naturschutzgebiet,
            "Invented Moor",
            41_200,
            44_000,
        ),
        section(
            AreaSource::Osm,
            AreaClass::NatureReserve,
            "Invented Marsh",
            50_000,
            53_300,
        ),
    ];
    app
}

#[test]
fn the_header_names_no_areas_and_the_section_lists_them_with_the_mark() {
    let mut app = with_areas();
    app.pane = Pane::Details;
    app.detail_follow = true;
    let text = screen(&drawn(&mut app, 120, 140));
    assert!(!text.contains("· 2 areas"), "{text}");
    assert!(text.contains("Protected areas"), "{text}");
    assert!(text.contains("41.2—44km  NSG   Invented Moor"), "{text}");
    assert!(text.contains("50—53.3km  NR    Invented Marsh"), "{text}");
    assert!(!text.contains("night"), "{text}");
    assert!(text.contains("2 areas, 6.1 km inside"), "{text}");
    assert!(!text.contains("not suitable for planning"), "{text}");
    // The full credit of the BfN stands in the data sources of the help, not in the column.
    assert!(!text.contains("Bundesamt"), "{text}");
}

#[test]
fn the_section_names_the_state_of_the_fetch() {
    let mut app = on_ridge();
    let id = app.selected().unwrap().id;
    let key = (id, TrackKind::Tracked);
    let text = screen(&drawn(&mut app, 120, 140));
    assert!(text.contains("Not fetched yet. r fetches them."), "{text}");
    app.areas.start(key, std::time::Instant::now());
    let text = screen(&drawn(&mut app, 120, 140));
    assert!(text.contains("Fetching the protected areas…"), "{text}");
    app.areas.ended(key, Some("no network".to_owned()));
    let text = screen(&drawn(&mut app, 120, 140));
    assert!(
        text.contains("The areas do not load: no network. r fetches them again."),
        "{text}"
    );
    app.areas.ended(key, None);
    let text = screen(&drawn(&mut app, 120, 140));
    assert!(text.contains("None along the track."), "{text}");
    // "Lake Loop" has no track.
    app.select(1);
    let text = screen(&drawn(&mut app, 120, 140));
    assert!(text.contains("No track, so no areas."), "{text}");
}

#[test]
fn the_braille_map_keeps_the_colour_of_the_track_along_the_sections() {
    let mut app = with_areas();
    let id = app.selected().unwrap().id;
    // The shape spans the box of the stats: 10 points 1.3 km apart.
    for adventure in &mut app.adventures {
        for track in &mut adventure.tracks {
            for (area, from_m) in track.areas.iter_mut().zip([2000, 7000]) {
                area.from_m = from_m;
                area.to_m = from_m + 3000;
            }
        }
    }
    app.store_shapes(
        id,
        Shapes {
            tracked: Some(shape(10, 0.0)),
            ..Shapes::default()
        },
    );
    let terminal = drawn(&mut app, 120, 140);
    assert!(screen(&terminal).contains("Invented Moor"));
    let colors = dot_colors(&terminal);
    assert!(!colors.is_empty());
    assert!(
        colors
            .iter()
            .all(|&color| color == track_color(TrackKind::Tracked)),
        "{colors:?}"
    );
    assert!(!colors.contains(&AREA_COLOR), "{colors:?}");
}

#[test]
fn a_running_fetch_an_error_and_a_note_show_above_the_stored_areas() {
    let mut app = with_areas();
    let key = (app.selected().unwrap().id, TrackKind::Tracked);
    app.areas.start(key, std::time::Instant::now());
    let text = screen(&drawn(&mut app, 120, 140));
    assert!(text.contains("Fetching the protected areas…"), "{text}");
    assert!(text.contains("Invented Moor"), "{text}");
    app.areas.ended(key, Some("no network".to_owned()));
    let text = screen(&drawn(&mut app, 120, 140));
    assert!(
        text.contains("The areas do not load: no network."),
        "{text}"
    );
    assert!(text.contains("Invented Moor"), "{text}");
    app.areas.ended(key, None);
    app.areas.noted(
        key,
        Some("The BfN layer Naturschutzgebiete does not answer.".to_owned()),
    );
    let text = screen(&drawn(&mut app, 120, 140));
    assert!(
        text.contains(
            "The BfN layer Naturschutzgebiete does not answer. r fetches the areas again."
        ),
        "{text}"
    );
    app.areas.noted((key.0, TrackKind::Planned), None);
    assert!(app.areas.note_of(key).is_some());
    app.areas.noted(key, None);
    assert_eq!(app.areas.note_of(key), None);
}

#[test]
fn areas_of_osm_alone_show_without_the_areas_of_the_bfn() {
    let mut app = with_areas();
    let id = app.selected().unwrap().id;
    for adventure in &mut app.adventures {
        if adventure.id == id {
            for track in &mut adventure.tracks {
                track.areas.retain(|area| area.source == AreaSource::Osm);
            }
        }
    }
    let text = screen(&drawn(&mut app, 120, 140));
    assert!(text.contains("Invented Marsh"), "{text}");
    assert!(!text.contains("Invented Moor"), "{text}");
    assert!(text.contains("1 area, 3.3 km inside"), "{text}");
    assert!(!text.contains("Bundesamt"), "{text}");
}

#[test]
fn the_short_credit_of_the_map_ends_the_column_after_one_free_row_without_the_bfn() {
    let mut app = with_areas();
    let mut pictures = tiles::kitty();
    let spec = tiles::wanted(&mut app, &mut pictures);
    tiles::rendered(&mut app, &mut pictures, &spec);
    pictures.flush(&mut Vec::new()).unwrap();
    let text = end_screen(&mut app, &mut pictures);
    let rows: Vec<&str> = text.lines().collect();
    let credit = rows
        .iter()
        .position(|row| row.contains("© OSM contributors · ? sources"))
        .unwrap_or_else(|| panic!("{text}"));
    assert_eq!(rows[credit - 1].trim_matches(['│', ' ']), "", "{text}");
    assert!(rows[credit - 2].contains("╰─"), "{text}");
    assert!(!text.contains("Bundesamt"), "{text}");
}

#[test]
fn a_track_with_both_marks_counts_as_fetched_also_in_a_later_run() {
    let mut app = on_ridge();
    let index = app.order[app.cursor];
    let tracked = app.adventures[index]
        .tracks
        .iter_mut()
        .find(|track| track.kind == TrackKind::Tracked)
        .unwrap();
    tracked.areas.clear();
    tracked.area_marks = AreaSource::ALL.to_vec();
    let text = screen(&drawn(&mut app, 120, 120));
    let first = text
        .lines()
        .skip_while(|line| !line.contains("╭─ Protected areas "))
        .nth(1)
        .unwrap_or_default();
    assert!(first.contains("None along the track."), "{text}");
}
