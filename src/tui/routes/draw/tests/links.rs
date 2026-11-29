//! The packing list in the header, and the picker of `p` over the details.

use super::{drawn, screen};
use crate::{
    model::{Grams, ListId},
    tui::{
        links::PackingList,
        routes::{app::tests::app, keys::Action},
    },
};

#[test]
fn the_header_shows_the_packing_list_with_its_base_weight() {
    let mut app = app();
    app.lists = vec![PackingList {
        id: ListId(1),
        name: "Summer Hike".to_owned(),
        base: Grams::new(5310),
        template: true,
    }];
    let text = screen(&drawn(&mut app, 140, 40));
    assert!(!text.contains("gear:"), "{text}");
    app.adventures[2].list_id = Some(ListId(1));
    let text = screen(&drawn(&mut app, 140, 40));
    assert!(
        text.contains("14 Jun 2026 · Example Village · gear: Summer Hike 5310 g"),
        "{text}"
    );
    // A list that the Gear tab does not know shows nothing.
    app.adventures[2].list_id = Some(ListId(9));
    let text = screen(&drawn(&mut app, 140, 40));
    assert!(!text.contains("gear:"), "{text}");
}

#[test]
fn the_picker_of_p_shows_over_the_details_in_the_mode_pick() {
    let mut app = app();
    app.lists = vec![PackingList {
        id: ListId(1),
        name: "Summer Hike".to_owned(),
        base: Grams::new(5310),
        template: true,
    }];
    app.apply(Action::PackingList);
    let text = screen(&drawn(&mut app, 140, 40));
    assert!(text.contains("Packing list"), "{text}");
    assert!(text.contains("Summer Hike"), "{text}");
    assert!(text.contains("5310 g"), "{text}");
    assert!(text.contains("PICK"), "{text}");
    assert!(text.contains("enter take · esc cancel"), "{text}");
}

#[test]
fn the_picker_of_ob_shows_the_hits_of_the_place_search_over_the_details() {
    let mut app = app();
    let hit = crate::geo::search::Hit {
        name: "Talheim".to_owned(),
        region: Some("Saxony".to_owned()),
        country: Some("Germany".to_owned()),
        country_code: Some("DE".to_owned()),
        latitude: 51.34,
        longitude: 12.37,
        timezone: None,
    };
    app.search_place("Talheim".to_owned());
    assert!(app.places_found("Talheim", Ok(vec![hit])));
    let text = screen(&drawn(&mut app, 140, 40));
    assert!(text.contains("brouter-web at"), "{text}");
    assert!(text.contains("Talheim, Saxony, Germany"), "{text}");
    assert!(text.contains("51.3400"), "{text}");
    assert!(text.contains("PICK"), "{text}");
}
