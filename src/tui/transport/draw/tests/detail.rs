//! The right pane of the Transport tab: the boxes of the ways, the legs and the results.

use super::*;

#[test]
fn the_right_pane_shows_the_kind_the_facts_and_one_box_per_way() {
    let mut app = app();
    app.select_transport(TransportId(1));
    let text = screen(&mut app, 30);
    assert!(text.contains("there and back · \"Ridge Trail\""), "{text}");
    assert!(
        text.contains("there Mon 18 May 06:12 · 1:46 h · direct"),
        "{text}"
    );
    assert!(
        text.contains("back Wed 20 May 15:00 · 1:48 h · direct"),
        "{text}"
    );
    assert!(text.contains(" Way there "), "{text}");
    assert!(text.contains(" Way back "), "{text}");
    assert!(
        text.contains("15:00  RE 9  Fernhill → Ashford Hbf"),
        "{text}"
    );
    assert!(text.contains("x remove · A unlink · g r routes"), "{text}");
    app.apply(Action::Right);
    let text = screen(&mut app, 30);
    assert!(text.contains("j k way · o d bahn.de"), "{text}");
    app.select_transport(TransportId(3));
    let text = screen(&mut app, 30);
    assert!(text.contains("one way · no adventure"), "{text}");
    assert!(text.contains("R searches the way back"), "{text}");
    assert!(!text.contains(" Way back "), "{text}");
    assert!(text.contains("R way back · x remove · A link"), "{text}");
    app.select_transport(TransportId(5));
    app.apply(Action::Left);
    let text = screen(&mut app, 30);
    assert!(text.contains("R way back · x remove · A unlink"), "{text}");
}

#[test]
fn a_saved_way_shows_a_box_for_the_connection_before_and_after_it() {
    let mut app = app();
    let there = &mut app
        .transports
        .iter_mut()
        .find(|transport| transport.id == TransportId(1))
        .unwrap()
        .there;
    there.neighbours.earlier = Some(crate::tui::transport::app::tests::itinerary(
        "2026-05-18T05:12:00Z",
        "2026-05-18T07:00:00Z",
    ));
    there.neighbours.later = Some(crate::tui::transport::app::tests::itinerary(
        "2026-05-18T07:12:00Z",
        "2026-05-18T09:00:00Z",
    ));
    app.select_transport(TransportId(1));
    let mut pictures = PictureCache::new(Start::without_kitty(), true);
    let rows = frame::buffer::rows(drawn(&mut app, &mut pictures, 140, 50).backend().buffer());
    let text = rows.join("\n");
    let at = |title: &str| rows.iter().position(|row| row.contains(title)).unwrap();
    // The border follows each title, so a title does not match a longer one.
    assert!(at(" Way there · earlier ─") < at(" Way there ─"), "{text}");
    assert!(at(" Way there ─") < at(" Way there · later ─"), "{text}");
    assert!(at(" Way there · later ─") < at(" Way back ─"), "{text}");
    assert!(text.contains("05:12  RE 9"), "{text}");
}

#[test]
fn a_transport_back_from_another_place_shows_both_boxes_with_one_free_row_between() {
    let mut app = bare_app();
    let mut traverse = ridge_transport(true);
    let back = traverse.back.as_mut().unwrap();
    "Glenwood".clone_into(&mut back.origin);
    "Glenwood Bf".clone_into(&mut back.itinerary.legs[0].from.name);
    app.set_transports(vec![traverse]);
    app.select_transport(TransportId(1));
    let text = screen(&mut app, 30);
    assert!(
        text.contains("Ashford → Example Village · Glenwood → Ashford"),
        "{text}"
    );
    assert!(text.contains("back from another place"), "{text}");
    assert!(!text.contains("on the track"), "{text}");
    // Each box takes the rows of its one leg: the border, the summary and the leg.
    let mut pictures = PictureCache::new(Start::without_kitty(), true);
    let rows = frame::buffer::rows(drawn(&mut app, &mut pictures, 140, 30).backend().buffer());
    let there = rows
        .iter()
        .position(|row| row.contains(" Way there "))
        .unwrap();
    assert!(rows[there + 3].contains('└'), "{text}");
    assert!(!rows[there + 4].contains(['┌', '└']), "{text}");
    assert!(rows[there + 5].contains(" Way back "), "{text}");
    app.apply(Action::Right);
    let text = screen(&mut app, 30);
    assert!(text.contains("j k way · o d bahn.de"), "{text}");
}

#[test]
fn a_transport_without_legs_says_so() {
    let mut app = bare_app();
    let mut broken = transport(1, "2026-05-18T06:12:00Z", None);
    broken.there.itinerary.legs.clear();
    app.set_transports(vec![broken]);
    app.select_transport(TransportId(1));
    let text = screen(&mut app, 30);
    assert!(
        text.contains("The legs of this trip did not load."),
        "{text}"
    );
}

#[test]
fn the_results_show_one_row_each_and_the_legs_of_the_result_under_the_cursor() {
    let mut app = app();
    let mut walk = found("2026-05-18T07:12:00Z", "2026-05-18T09:00:00Z");
    let mut leg = walk.itinerary.legs[0].clone();
    leg.mode = "WALK".to_owned();
    leg.line = None;
    leg.from.name = "Fernhill".to_owned();
    leg.to.name = "END".to_owned();
    walk.itinerary.legs[0].from.platform = Some("12".to_owned());
    walk.itinerary.legs.push(leg);
    app.found(
        crate::transit::Search {
            way: Some(crate::model::Way::There(crate::model::AdventureId(1))),
            ..list_search()
        },
        Ok(vec![found("2026-05-18T06:12:00Z", "2026-05-18T08:00:00Z"), walk].into()),
    );
    app.apply(Action::Down);
    let text = screen(&mut app, 30);
    assert!(text.contains("Ashford → Example Village"), "{text}");
    assert!(text.contains("Mon 18 May · 2 results"), "{text}");
    assert!(text.contains("the way there of \"Ridge Trail\""), "{text}");
    assert!(
        text.contains("a saves the result under the cursor"),
        "{text}"
    );
    assert!(text.contains("06:12–08:00  RE 9"), "{text}");
    assert!(text.contains("07:12–09:00  RE 9"), "{text}");
    // The search asks for 07:00, so the 06:12 connection is the earlier one.
    assert!(text.contains("earlier · 1:48 h · direct"), "{text}");
    assert!(!text.contains("earlier · 1:48 h · direct · walk"), "{text}");
    assert!(text.contains("Legs of the result"), "{text}");
    assert!(text.contains("pl. 12"), "{text}");
    assert!(text.contains("walk 108 min"), "{text}");
    assert!(text.contains("Fernhill → Example Village"), "{text}");
    assert!(text.contains("j k result · a enter save"), "{text}");
    assert_eq!(app.layout.results.len(), 2);
}

#[test]
fn the_right_pane_keeps_a_free_cell_at_its_border_and_a_free_row_above_the_legs() {
    let mut app = app();
    app.found(
        list_search(),
        Ok(vec![found("2026-05-18T06:12:00Z", "2026-05-18T08:00:00Z")].into()),
    );
    let mut pictures = PictureCache::new(Start::without_kitty(), true);
    // A low pane gets the header of one row.
    let terminal = drawn(&mut app, &mut pictures, 120, 9);
    let text = frame::buffer::joined(terminal.backend().buffer());
    assert!(
        text.contains("Ashford → Example Village · Mon 18 May · 1 result · a saves"),
        "{text}"
    );
    let terminal = drawn(&mut app, &mut pictures, 120, 24);
    let rows = frame::buffer::rows(terminal.backend().buffer());
    let result = rows
        .iter()
        .position(|row| row.contains("06:12–08:00"))
        .unwrap();
    assert!(
        rows[result].ends_with("1:48 h · direct · DT │"),
        "{rows:#?}"
    );
    // The rule under the header joins the box of the pane.
    assert!(rows[result - 1].ends_with("─┤"), "{rows:#?}");
    assert!(rows[result - 1].contains("├─"), "{rows:#?}");
    // The right pane starts at the second corner of the top row.
    let column = rows[0]
        .chars()
        .skip(1)
        .position(|cell| cell == '╭')
        .unwrap()
        + 1;
    let free: String = rows[result + 1].chars().skip(column + 1).collect();
    assert!(free.trim_end_matches('│').trim().is_empty(), "{rows:#?}");
    assert!(
        rows[result + 2].contains("┌ Legs of the result"),
        "{rows:#?}"
    );
    assert!(rows[result + 2].ends_with("┐ │"), "{rows:#?}");
    assert!(
        rows[result + 3].contains("││ Mon 18 May 06:12"),
        "{rows:#?}"
    );
}
