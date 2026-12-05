//! The list, the header of an adventure in parts and the short header of a low pane.

use super::*;

#[test]
fn the_list_shows_both_groups_with_their_counts_and_a_joined_rule() {
    let mut app = on_ridge();
    let terminal = drawn(&mut app, 100, 34);
    let rows = rows(&terminal);
    assert!(rows[0].starts_with("╭─ Adventures ─"), "{}", rows[0]);
    assert!(rows[0].contains("╭─ Details ─"), "{}", rows[0]);
    assert!(
        rows[1].starts_with("│Planned                         2 │"),
        "{}",
        rows[1]
    );
    assert!(
        rows[2].starts_with("│\u{f0d7f}  Valley Walk "),
        "{}",
        rows[2]
    );
    assert!(
        rows[3].starts_with("│   14 Jun 2026 · 24.5 km · ↑640 m "),
        "{}",
        rows[3]
    );
    assert!(rows[5].starts_with("│   no date "), "{}", rows[5]);
    assert!(rows[6].starts_with("├──"), "{}", rows[6]);
    assert!(rows[7].starts_with("│Done "), "{}", rows[7]);
    assert!(
        rows[9].starts_with("│   62.1 km · ↑640 m · 3 days "),
        "{}",
        rows[9]
    );
    assert!(rows[11].starts_with("│   1 day "), "{}", rows[11]);
    assert_eq!(app.mouse.layout.entries.len(), 4);
}

#[test]
fn the_header_holds_the_adventure_its_facets_and_its_tracks_and_the_map_follows() {
    let mut app = on_ridge();
    app.transports = vec![crate::tui::transport::app::tests::ridge_transport(false)];
    let terminal = drawn(&mut app, 100, 34);
    let rows = rows(&terminal);
    assert!(
        rows[1].contains("│    Ridge Trail · 18–20 May 2026 · Example Village "),
        "{}",
        rows[1]
    );
    // The status shows nowhere: the list groups the adventures by it.
    assert!(!rows[1].contains("done"), "{}", rows[1]);
    // Without pictures, the glyph of the activity stands on the second row of the header.
    // The facets, then the time of the transport there.
    assert!(
        rows[2].contains("│ \u{f0d7f}  hike · multi-day · solo · transport "),
        "{}",
        rows[2]
    );
    assert!(
        rows[3].contains("│    ━ planned  60.0 km · ↑640 m ↓610 m "),
        "{}",
        rows[3]
    );
    assert!(
        rows[4].contains("│    ━ tracked  62.1 km · ↑640 m ↓610 m · 5:00 h, moving"),
        "{}",
        rows[4]
    );
    assert!(!rows[2].contains("Tab"), "{}", rows[2]);
    assert!(rows[5].ends_with("┤"), "{}", rows[5]);
    // The box of the map follows the rule of the header, without a second rule.
    assert!(rows[6].contains("│╭─ Map ─"), "{}", rows[6]);
    assert!(!rows[6].ends_with("┤"), "{}", rows[6]);
    // The header shows no trips: `gt` opens them.
    assert!(!rows.iter().any(|row| row.contains(" out ")), "{rows:#?}");
}

#[test]
fn the_header_of_a_trip_in_parts_names_each_part_and_their_kind() {
    let mut app = on_ridge();
    let index = app.order[app.cursor];
    let day = |day| jiff::civil::date(2026, 5, day);
    let ridge = &mut app.adventures[index];
    ridge.parts = vec![(day(2), day(3)), (day(16), day(17))];
    (ridge.start_date, ridge.end_date) = (Some(day(2)), Some(day(17)));
    let terminal = drawn(&mut app, 100, 34);
    let rows = rows(&terminal);
    assert!(
        rows[1].contains("Ridge Trail · 2–3 May, 16–17 May 2026 · "),
        "{}",
        rows[1]
    );
    assert!(
        rows[2].contains("hike · overnighter ×2 · solo"),
        "{}",
        rows[2]
    );
}

#[test]
fn a_low_pane_gets_the_short_header_and_the_facets_and_tracks_in_the_column() {
    let mut app = on_ridge();
    // The pane has 7 rows, one row fewer than the full header needs.
    let rows = rows(&drawn(&mut app, 100, 11));
    assert!(
        rows[1].contains("│ Ridge Trail · 18–20 May 2026 · Example Village "),
        "{rows:#?}"
    );
    assert!(!rows[1].contains("done"), "{}", rows[1]);
    assert!(rows[2].ends_with("┤"), "{}", rows[2]);
    assert!(rows[3].contains("│ hike · multi-day · solo "), "{rows:#?}");
    assert!(rows[4].contains("│ ━ planned  60.0 km"), "{rows:#?}");
    assert!(rows[5].contains("│ ━ tracked  62.1 km"), "{rows:#?}");
    assert!(!rows[3].contains("Tab"), "{rows:#?}");
}
