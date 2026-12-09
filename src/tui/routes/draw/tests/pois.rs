//! The POIs on the screen: the boxes of the POI groups without the opening hours, the state of a
//! fetch, the marks on the braille map and the map after Enter.

use super::*;
use crate::{
    model::{AdventureId, Coordinate, Poi, PoiCategory},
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
        tags: std::collections::BTreeMap::new(),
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
            tags: std::collections::BTreeMap::new(),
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
fn the_box_lists_the_pois_without_their_opening_hours() {
    let mut app = with_pois();
    let text = screen(&drawn(&mut app, 120, 100));
    // Each group has a box: the tap is water, the bakery food.
    assert!(
        text.contains("╭─ Water ") && text.contains("╭─ Food "),
        "{text}"
    );
    // The tap has no name, so it shows its category only.
    let tap = text.lines().find(|line| line.contains("12km")).unwrap();
    assert!(tap.contains("12km  tap  "), "{tap}");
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
    let text = screen(&drawn(&mut app, 120, 120));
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
    let marks = rows(&terminal).join("").matches('●').count();
    assert_eq!(marks, 2);
    // The tap is water and the bakery is food: each mark has the colour of its group.
    let colors: Vec<_> = terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .filter(|cell| cell.symbol() == "●")
        .filter_map(|cell| cell.style().fg)
        .collect();
    for group in [PoiGroup::Water, PoiGroup::Food] {
        assert!(colors.contains(&group_color(group)), "{colors:?}");
    }
    inside(&mut app, DetailBox::Pois(PoiGroup::Food));
    app.apply(Action::Enter);
    let terminal = drawn(&mut app, 120, 100);
    let (column, row) = find(&terminal, '◆').unwrap();
    // The map takes the keys and fills the frame of its box: the ◆ sits in its middle.
    let rows = rows(&terminal);
    let (top, bottom) = box_rows(&rows, "Map").unwrap();
    let middle = usize::midpoint(top, bottom);
    assert!(row.abs_diff(middle) <= 1, "row {row}, middle {middle}");
    assert!(column > 60, "{column}");
    // Esc closes the popup, and the map keeps the keys.
    app.apply(Action::Back);
    let terminal = drawn(&mut app, 120, 100);
    assert_eq!(find(&terminal, '◆'), None);
    assert_eq!(app.inside_box(), Some(DetailBox::Map));
    inside(&mut app, DetailBox::Pois(PoiGroup::Food));
    let terminal = drawn(&mut app, 120, 100);
    let rows = super::rows(&terminal);
    // The selection wins over the colour of the group on the row of the inner cursor.
    let (cursor_row, line) = rows
        .iter()
        .enumerate()
        .find(|(_, line)| line.contains("39km") && line.contains("bakery"))
        .unwrap();
    let start = line.split("bakery").next().unwrap().chars().count();
    let cell = (
        u16::try_from(start).unwrap(),
        u16::try_from(cursor_row).unwrap(),
    );
    let style = terminal.backend().buffer()[cell].style();
    assert_eq!(style.fg, Some(Color::Black));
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
    inside(&mut app, DetailBox::Pois(PoiGroup::Water));
    app.apply(Action::Enter);
    let terminal = drawn(&mut app, 120, 100);
    assert!(find(&terminal, '◆').is_some(), "{}", screen(&terminal));
    // The bakery lies 4 km north-east of the tap and the third POI 4 km south-east, beyond the
    // box of 1500 m.
    assert_eq!(rows(&terminal).join("").matches('●').count(), 0);
}

#[test]
fn enter_opens_the_popup_of_the_poi_next_to_the_centre_and_esc_closes_it() {
    let mut app = with_pois();
    inside(&mut app, DetailBox::Pois(PoiGroup::Food));
    app.apply(Action::Enter);
    let terminal = drawn(&mut app, 120, 100);
    let rows = rows(&terminal);
    let title = rows
        .iter()
        .position(|row| row.contains("╭ Invented Bakery "))
        .unwrap_or_else(|| panic!("{rows:#?}"));
    let popup = rows[title..title + 4].join("\n");
    assert!(popup.contains("bakery · km 38.9 · 400 m off"), "{popup}");
    assert!(popup.contains("open      Mo-Sa 06:00-12:00"), "{popup}");
    // The pointer sits right of the POI in the centre.
    assert!(rows.iter().any(|row| row.contains("◆◀")), "{rows:#?}");
    // The ground of the popup is not the default, so it covers the picture under the cells.
    let (column, row) = find(&terminal, '◀').unwrap();
    let ground = terminal.backend().buffer()[(
        u16::try_from(column + 3).unwrap(),
        u16::try_from(row).unwrap(),
    )]
        .style()
        .bg;
    assert_eq!(ground, Some(Color::Black));
    // The keys of the popup stand in the message row, and `ow` only for a POI with a website.
    let keys = "oo osm · og google maps · h j k l pan · esc close";
    assert!(rows.last().unwrap().contains(keys), "{rows:#?}");
    app.adventures[0].tracks[1].pois[1]
        .tags
        .insert("website".to_owned(), "https://bakery.example".to_owned());
    let rows = super::rows(&drawn(&mut app, 120, 100));
    let keys = "oo osm · ow website · og google maps";
    assert!(rows.last().unwrap().contains(keys), "{rows:#?}");
    let website = rows.iter().find(|row| row.contains("bakery.example"));
    assert!(
        website.is_some_and(|row| row.contains("│ website ")),
        "{rows:#?}"
    );
    assert!(
        rows.iter().any(|row| row.contains("│ track at  ")),
        "{rows:#?}"
    );
    // Enter on the tap in the box of the water: a POI without a name takes its category as the
    // title.
    inside(&mut app, DetailBox::Pois(PoiGroup::Water));
    app.apply(Action::Enter);
    let text = screen(&drawn(&mut app, 120, 100));
    assert!(text.contains("╭ tap "), "{text}");
    app.apply(Action::Back);
    let text = screen(&drawn(&mut app, 120, 100));
    assert!(!text.contains("╭ tap ") && !text.contains('◀'), "{text}");
}

#[test]
fn the_water_gaps_run_between_the_water_points_and_name_the_fetch() {
    let mut app = with_pois();
    let text = screen(&drawn(&mut app, 120, 120));
    assert!(text.contains("╭─ Water gaps "), "{text}");
    // The tap at 12.4 km is the only water point of the 62.1 km, and the bakery is no water.
    assert!(text.contains("km 0.0–12.4  12.4 km  first water"), "{text}");
    assert!(text.contains("km 12.4–62.1  49.7 km"), "{text}");
    let mut app = on_ridge();
    let text = screen(&drawn(&mut app, 120, 120));
    let gaps = text
        .lines()
        .skip_while(|line| !line.contains("╭─ Water gaps "))
        .nth(1)
        .unwrap_or_default();
    assert!(gaps.contains("Not fetched yet. r fetches them."), "{text}");
    // A failed fetch gives no gap over the whole track, only its error.
    let key = (AdventureId(1), TrackKind::Tracked);
    app.pois.start(key, std::time::Instant::now());
    app.pois.ended(key, Some("HTTP status 502".to_owned()));
    let text = screen(&drawn(&mut app, 120, 120));
    assert!(!text.contains("km 0.0–62.1"), "{text}");
    assert!(text.contains("HTTP status 502"), "{text}");
}

#[test]
fn the_restaurants_of_a_town_share_one_row() {
    let mut app = with_pois();
    let tracked = app.adventures[0]
        .tracks
        .iter_mut()
        .find(|track| track.kind == TrackKind::Tracked)
        .unwrap();
    for (osm_id, at_m, name) in [("node/5", 20_000, "Linde"), ("node/6", 20_200, "Post")] {
        tracked.pois.push(Poi {
            name: Some(name.to_owned()),
            ..poi(osm_id, PoiCategory::Restaurant, at_m, 0.03)
        });
    }
    let text = screen(&drawn(&mut app, 120, 120));
    let row = text.lines().find(|line| line.contains("20km")).unwrap();
    assert!(row.contains("dining"), "{row}");
    assert!(row.contains("2× Linde, Post"), "{row}");
    assert_eq!(text.matches("Linde").count(), 1, "{text}");
}
