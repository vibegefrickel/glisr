//! The protected areas on the screen. The tests cover the stats of the header, the section
//! below the map, the state of a fetch and the colours of the sections on the braille map. The
//! section shows the "no night" mark and the note of the BfN.

use super::*;
use crate::{
    map::render::{AREA_COLOR, NO_NIGHT_COLOR},
    model::{AdventureId, AreaClass, AreaSection, AreaSource},
};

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
fn with_areas() -> App {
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

fn rgb([red, green, blue]: [u8; 3]) -> Color {
    Color::Rgb(red, green, blue)
}

#[test]
fn the_header_counts_the_areas_and_the_section_lists_them_with_the_mark() {
    let mut app = with_areas();
    app.pane = Pane::Details;
    app.detail_follow = true;
    let text = screen(&drawn(&mut app, 120, 60));
    assert!(text.contains("· 2 areas, 6.1 km"), "{text}");
    assert!(text.contains("Protected areas"), "{text}");
    assert!(
        text.contains("km  41.2– 44.0  NSG   Invented Moor  no night"),
        "{text}"
    );
    assert!(
        text.contains("km  50.0– 53.3  NR    Invented Marsh"),
        "{text}"
    );
    assert!(!text.contains("Invented Marsh  no night"), "{text}");
    assert!(text.contains("2 areas, 6.1 km inside"), "{text}");
    assert!(
        text.contains("© Bundesamt für Naturschutz (BfN) 2025: not suitable for planning"),
        "{text}"
    );
}

#[test]
fn the_section_names_the_state_of_the_fetch() {
    let mut app = on_ridge();
    let id = app.selected().unwrap().id;
    let key = (id, TrackKind::Tracked);
    let text = screen(&drawn(&mut app, 120, 60));
    assert!(text.contains("Not fetched yet. r fetches them."), "{text}");
    app.areas.start(key, std::time::Instant::now());
    let text = screen(&drawn(&mut app, 120, 60));
    assert!(text.contains("Fetching the protected areas…"), "{text}");
    app.areas.ended(key, Some("no network".to_owned()));
    let text = screen(&drawn(&mut app, 120, 60));
    assert!(
        text.contains("The areas do not load: no network. r fetches them again."),
        "{text}"
    );
    app.areas.ended(key, None);
    let text = screen(&drawn(&mut app, 120, 60));
    assert!(text.contains("None along the track."), "{text}");
    app.view = View::Tracked;
    app.select(0);
    app.view = View::Tracked;
    let text = screen(&drawn(&mut app, 120, 60));
    assert!(text.contains("No track, so no areas."), "{text}");
}

#[test]
fn the_braille_map_shows_the_sections_in_their_colours_until_g_a() {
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
            tracked: Some(crate::tui::routes::app::tests::shape(10, 0.0)),
            ..Shapes::default()
        },
    );
    let colors = dot_colors(&drawn(&mut app, 120, 60));
    assert!(colors.contains(&rgb(NO_NIGHT_COLOR)), "{colors:?}");
    assert!(colors.contains(&rgb(AREA_COLOR)), "{colors:?}");
    app.apply(Action::ToggleAreas);
    let colors = dot_colors(&drawn(&mut app, 120, 60));
    assert!(!colors.contains(&rgb(NO_NIGHT_COLOR)), "{colors:?}");
}

#[test]
fn a_running_fetch_an_error_and_a_note_show_above_the_stored_areas() {
    let mut app = with_areas();
    let key = (app.selected().unwrap().id, TrackKind::Tracked);
    app.areas.start(key, std::time::Instant::now());
    let text = screen(&drawn(&mut app, 120, 60));
    assert!(text.contains("Fetching the protected areas…"), "{text}");
    assert!(text.contains("Invented Moor"), "{text}");
    app.areas.ended(key, Some("no network".to_owned()));
    let text = screen(&drawn(&mut app, 120, 60));
    assert!(
        text.contains("The areas do not load: no network."),
        "{text}"
    );
    assert!(text.contains("Invented Moor"), "{text}");
    app.areas.ended(key, None);
    app.areas.noted(
        key,
        Some("The BfN layer Naturparke does not answer.".to_owned()),
    );
    let text = screen(&drawn(&mut app, 120, 60));
    assert!(
        text.contains("The BfN layer Naturparke does not answer. r fetches the areas again."),
        "{text}"
    );
    app.areas.noted((key.0, TrackKind::Planned), None);
    assert!(app.areas.note_of(key).is_some());
    app.areas.noted(key, None);
    assert_eq!(app.areas.note_of(key), None);
}

#[test]
fn areas_of_osm_alone_show_without_the_note_of_the_bfn() {
    let mut app = with_areas();
    let id = app.selected().unwrap().id;
    for adventure in &mut app.adventures {
        if adventure.id == id {
            for track in &mut adventure.tracks {
                track.areas.retain(|area| area.source == AreaSource::Osm);
            }
        }
    }
    let text = screen(&drawn(&mut app, 120, 60));
    assert!(text.contains("Invented Marsh"), "{text}");
    assert!(!text.contains("Invented Moor"), "{text}");
    assert!(text.contains("1 area, 3.3 km inside"), "{text}");
    assert!(!text.contains("not suitable for planning"), "{text}");
}

#[test]
fn a_view_without_its_track_draws_the_other_track_and_no_sections() {
    let mut app = app();
    let valley = AdventureId(3);
    app.shapes.insert(
        valley,
        Shapes {
            planned: Some(crate::tui::routes::app::tests::shape(10, 50.0)),
            ..Default::default()
        },
    );
    let index = app
        .order
        .iter()
        .position(|&entry| app.adventures[entry].id == valley)
        .unwrap();
    app.select(index);
    app.view = View::Tracked;
    let terminal = drawn(&mut app, 120, 60);
    let text = screen(&terminal);
    assert!(
        text.contains("No tracked track. Tab shows the other track."),
        "{text}"
    );
    assert!(text.contains("No track, so no areas."), "{text}");
    assert!(!dot_colors(&terminal).is_empty(), "{text}");
}

#[test]
fn the_sections_of_a_track_without_a_shape_leave_no_dots() {
    let mut app = with_areas();
    let id = app.selected().unwrap().id;
    // Only the planned track has a shape. The areas belong to the tracked track.
    app.store_shapes(
        id,
        Shapes {
            planned: Some(crate::tui::routes::app::tests::shape(10, 0.0)),
            ..Shapes::default()
        },
    );
    let terminal = drawn(&mut app, 120, 60);
    let text = screen(&terminal);
    assert!(text.contains("Invented Moor"), "{text}");
    let colors = dot_colors(&terminal);
    assert!(!colors.is_empty(), "{text}");
    assert!(!colors.contains(&rgb(NO_NIGHT_COLOR)), "{colors:?}");
    assert!(!colors.contains(&rgb(AREA_COLOR)), "{colors:?}");
}
