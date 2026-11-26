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
    }];
    app.apply(Action::PackingList);
    let text = screen(&drawn(&mut app, 140, 40));
    assert!(text.contains("Packing list"), "{text}");
    assert!(text.contains("Summer Hike"), "{text}");
    assert!(text.contains("5310 g"), "{text}");
    assert!(text.contains("PICK"), "{text}");
    assert!(text.contains("enter take · esc cancel"), "{text}");
}
