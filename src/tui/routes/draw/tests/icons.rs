//! The icon of the activity on each entry of the list and in the header, as in the Gear tab.

use super::{tiles::kitty, *};
use crate::model::ListKind;

/// The icon and the badge of the list kind of `activity`.
fn look_of(activity: Activity) -> (tuilibr::icons::Icon, Look) {
    let kind = activity.list_kind();
    (kind_icon(kind), Look::badge(kind_color(kind)))
}

#[test]
fn each_whole_entry_and_the_header_show_the_icon_of_the_activity() {
    let mut app = on_ridge();
    let ridge = app.selected().unwrap().id;
    for adventure in &mut app.adventures {
        adventure.activity = if adventure.id == ridge {
            Activity::Fastpack
        } else if adventure.name == "Lake Loop" {
            Activity::Bike
        } else {
            Activity::Hike
        };
    }
    let mut pictures = kitty();
    drawn_with(&mut app, &mut pictures, 100, 34);
    let placed = pictures.placed();
    let icons: Vec<_> = placed.iter().map(|(key, _)| (key.icon, key.look)).collect();
    assert_eq!(icons.len(), 5, "{placed:?}");
    for activity in Activity::ALL {
        assert!(
            icons.contains(&look_of(activity)),
            "{activity:?}: {icons:?}"
        );
    }
    // The entries take an icon box of 2 rows at the left edge of the list.
    let entries: Vec<_> = placed
        .iter()
        .filter(|(_, cells)| cells.height == 2)
        .collect();
    assert_eq!(entries.len(), 4, "{placed:?}");
    assert!(entries.iter().all(|(_, cells)| cells.x == 1), "{entries:?}");
    // The header of 4 rows shows the icon of the selected adventure.
    let header: Vec<_> = placed
        .iter()
        .filter(|(_, cells)| cells.height > 2)
        .collect();
    assert_eq!(header.len(), 1, "{placed:?}");
    assert_eq!(
        (header[0].0.icon, header[0].0.look),
        look_of(Activity::Fastpack)
    );
    assert_eq!(kind_icon(ListKind::Fastpack), header[0].0.icon);
}

#[test]
fn an_entry_that_the_edge_cuts_shows_its_text_without_a_picture() {
    let mut app = app();
    app.select(0);
    let mut pictures = kitty();
    // The list shows the heading, the two rows of the first entry and the first row of the next.
    let terminal = drawn_with(&mut app, &mut pictures, 100, 8);
    let rows = rows(&terminal);
    let list: Vec<String> = rows
        .iter()
        .map(|row| row.chars().take(35).collect())
        .collect();
    let cut = list
        .iter()
        .position(|row| row.contains("Lake Loop"))
        .unwrap_or_else(|| panic!("{rows:#?}"));
    assert!(!list[cut + 1].contains("no date"), "{rows:#?}");
    let entries = pictures
        .placed()
        .into_iter()
        .filter(|(_, cells)| cells.height == 2)
        .count();
    assert_eq!(entries, 1, "{rows:#?}");
    // The text of the cut row starts where the text of a whole entry starts.
    let start = |row: &str, text: &str| row.find(text).unwrap();
    let whole = list.iter().find(|row| row.contains("Valley Walk")).unwrap();
    assert_eq!(start(&list[cut], "Lake Loop"), start(whole, "Valley Walk"));
}
