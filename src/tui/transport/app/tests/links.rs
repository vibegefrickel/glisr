//! `od`, `ol`, `gr` and `gp` open the sites and the other tabs, and `gt` of the Routes tab
//! opens an adventure here.

use super::*;
use crate::transit::booking;

#[test]
fn o_d_o_l_and_g_r_open_the_sites_and_the_routes_tab() {
    let mut app = on_ridge();
    assert_eq!(
        app.apply(Action::OpenBahn),
        Some(Command::Open(booking::BAHN_SEARCH.to_owned()))
    );
    store_trip(&mut app, ridge_trip(Direction::Outbound));
    let Some(Command::Open(url)) = app.apply(Action::OpenBahn) else {
        panic!("no URL");
    };
    assert!(url.contains("so=Ashford%20Hbf&zo=Fernhill"), "{url}");
    assert!(url.contains("hd=2026-05-18T06:12:00"), "{url}");
    assert_eq!(
        app.apply(Action::OpenLde),
        Some(Command::Open(booking::LDE_PLANNER.to_owned()))
    );
    assert_eq!(
        app.apply(Action::OpenRoutes),
        Some(Command::Navigate(Navigate::Routes(AdventureId(1))))
    );
}

#[test]
fn g_p_opens_the_linked_packing_list_and_a_removed_list_counts_as_no_link() {
    use crate::{
        model::{Grams, ListId},
        tui::links::PackingList,
    };
    let mut app = on_ridge();
    assert_eq!(app.apply(Action::OpenList), None);
    assert_eq!(app.status.text, "No packing list. p in Routes links one.");
    app.adventures[0].list_id = Some(ListId(7));
    app.status.clear();
    assert_eq!(app.apply(Action::OpenList), None);
    assert_eq!(app.status.text, "No packing list. p in Routes links one.");
    app.lists = vec![PackingList {
        id: ListId(7),
        name: "Ridge light".to_owned(),
        base: Grams::new(5310),
    }];
    assert_eq!(
        app.apply(Action::OpenList),
        Some(Command::Navigate(Navigate::Gear(ListId(7))))
    );
}

#[test]
fn g_t_of_the_routes_tab_selects_the_adventure_with_the_focus_on_the_list() {
    let mut app = app();
    app.pane = Pane::Trips;
    app.open_adventure(AdventureId(3));
    assert_eq!(app.selected().unwrap().id, AdventureId(3));
    assert_eq!(app.pane, Pane::Adventures);
    assert_eq!(app.status.error, None);
    // An adventure that is gone keeps the cursor and shows a message.
    app.open_adventure(AdventureId(99));
    assert_eq!(app.selected().unwrap().id, AdventureId(3));
    assert_eq!(app.status.error.as_deref(), Some("The adventure is gone."));
}
