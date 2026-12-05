//! The POIs on the screen: the box `Along the track` with the named POIs and their opening
//! hours, the state of a fetch, the marks on the braille map and the map after Enter.

use super::*;
use crate::{
    model::{AdventureId, Coordinate, Poi, PoiCategory, PoiGroup},
    tui::routes::app::tests::inside,
    tui::routes::draw::pois::group_color,
};

fn poi(osm_id: &str, category: PoiCategory, at_m: u32, offset: f64) -> Poi {
    Poi {
        osm_id: osm_id.to_owned(),
        category,
        name: None,
        at: Coordinate {
            latitude: 50.0 + offset,
            longitude: 10.0 + offset,
        },
        at_m,
        off_m: 80,
        opening_hours: None,
    }
}

/// The ridge with a tap and a bakery along its tracked track.
pub(super) fn with_pois() -> App {
    let mut app = on_ridge();
    let tracked = app.adventures[0]
        .tracks
        .iter_mut()
        .find(|track| track.kind == TrackKind::Tracked)
        .unwrap();
    tracked.pois = vec![
        poi("node/1", PoiCategory::WaterTap, 12_400, 0.02),
        Poi {
            name: Some("Invented Bakery".to_owned()),
            opening_hours: Some("Mo-Sa 06:00-12:00".to_owned()),
            off_m: 400,
            ..poi("node/2", PoiCategory::Bakery, 38_900, 0.06)
        },
    ];
    app
}

/// The cell of `symbol` on the screen: the column and the row.
fn find(terminal: &Terminal<TestBackend>, symbol: char) -> Option<(usize, usize)> {
    rows(terminal).iter().enumerate().find_map(|(row, text)| {
        text.chars()
            .position(|character| character == symbol)
            .map(|column| (column, row))
    })
}

#[test]
fn the_box_lists_only_the_named_pois_without_their_opening_hours() {
    let mut app = with_pois();
    let text = screen(&drawn(&mut app, 120, 100));
    assert!(text.contains("Along the track"), "{text}");
    // The tap has no name, so it does not show.
    assert!(!text.contains("12km"), "{text}");
    let bakery = text.lines().find(|line| line.contains("39km")).unwrap();
    assert!(bakery.contains("bakery    Invented Bakery"), "{bakery}");
    assert!(bakery.contains(" 400m"), "{bakery}");
    assert!(
        !bakery.contains("Mo-Sa") && !bakery.contains(" off"),
        "{bakery}"
    );
}

#[test]
fn the_section_names_the_state_of_the_fetch() {
    let mut app = on_ridge();
    let key = (AdventureId(1), TrackKind::Tracked);
    let text = screen(&drawn(&mut app, 120, 100));
    assert!(text.contains("Not fetched yet. r fetches them."), "{text}");
    app.pois.start(key, std::time::Instant::now());
    let text = screen(&drawn(&mut app, 120, 100));
    assert!(text.contains("Fetching the POIs…"), "{text}");
    app.pois.ended(key, None);
    let text = screen(&drawn(&mut app, 120, 100));
    assert!(text.contains("None along the track."), "{text}");
    let mut app = with_pois();
    app.pois.ended(key, Some("no network".to_owned()));
    app.pois
        .noted(key, Some("Overpass stopped early.".to_owned()));
    let text = screen(&drawn(&mut app, 120, 90));
    assert!(
        text.contains("The POIs do not load: no network. r fetches them again."),
        "{text}"
    );
    assert!(
        text.contains("Overpass stopped early. r fetches the POIs again."),
        "{text}"
    );
    assert!(text.contains("Invented Bakery"), "the stored POIs stay");
    // "Lake Loop" has no track, so it has no POIs.
    app.select(1);
    let text = screen(&drawn(&mut app, 120, 100));
    assert!(text.contains("No track, so no POIs."), "{text}");
}

#[test]
fn the_braille_map_marks_the_pois_and_enter_puts_one_in_the_centre() {
    let mut app = with_pois();
    let terminal = drawn(&mut app, 120, 100);
    let marks = rows(&terminal).join("").matches('•').count();
    assert_eq!(marks, 2);
    // The tap is water and the bakery is food: each mark has the colour of its group.
    let colors: Vec<_> = terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .filter(|cell| cell.symbol() == "•")
        .filter_map(|cell| cell.style().fg)
        .collect();
    for group in [PoiGroup::Water, PoiGroup::Food] {
        assert!(colors.contains(&group_color(group)), "{colors:?}");
    }
    inside(&mut app, DetailBox::Pois);
    app.apply(Action::Enter);
    let terminal = drawn(&mut app, 120, 100);
    let (column, row) = find(&terminal, '◆').unwrap();
    let text = screen(&terminal);
    assert!(text.contains("◆   39km"), "{text}");
    let rows = rows(&terminal);
    // The selection wins over the colour of the group on the row of the inner cursor.
    let (cursor_row, line) = rows
        .iter()
        .enumerate()
        .find(|(_, line)| line.contains("◆   39km"))
        .unwrap();
    let start = line.split("bakery").next().unwrap().chars().count();
    let cell = (
        u16::try_from(start).unwrap(),
        u16::try_from(cursor_row).unwrap(),
    );
    let style = terminal.backend().buffer()[cell].style();
    assert_eq!(style.fg, Some(Color::Black));
    // The map fills the frame of its box: the ◆ sits in its middle.
    let (top, bottom) = box_rows(&rows, "Map").unwrap();
    let middle = usize::midpoint(top, bottom);
    assert!(row.abs_diff(middle) <= 1, "row {row}, middle {middle}");
    assert!(column > 60, "{column}");
    app.apply(Action::Back);
    app.apply(Action::Back);
    let terminal = drawn(&mut app, 120, 100);
    assert_eq!(find(&terminal, '◆'), None);
}

#[test]
fn a_poi_beyond_the_box_after_enter_has_no_mark() {
    let mut app = with_pois();
    let tracked = app.adventures[0]
        .tracks
        .iter_mut()
        .find(|track| track.kind == TrackKind::Tracked)
        .unwrap();
    tracked.pois.insert(
        1,
        Poi {
            at: Coordinate {
                latitude: 49.98,
                longitude: 10.06,
            },
            ..poi("node/3", PoiCategory::WaterTap, 20_000, 0.0)
        },
    );
    tracked.pois[0].name = Some("Invented Tap".to_owned());
    inside(&mut app, DetailBox::Pois);
    app.apply(Action::Enter);
    let terminal = drawn(&mut app, 120, 100);
    let text = screen(&terminal);
    assert!(text.contains("◆   12km"), "{text}");
    // The bakery lies 4 km north-east of the tap and the third POI 4 km south-east, beyond the
    // box of 1500 m.
    assert_eq!(rows(&terminal).join("").matches('•').count(), 0);
}
