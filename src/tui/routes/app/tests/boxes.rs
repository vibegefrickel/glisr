//! The boxes of the details: the focus moves in the grid and in one column, `h` to the list, `i`
//! and Esc on each box, `e` that enters no box, the pan of the map, and the inner cursor of the
//! links.

use super::*;
use crate::model::PoiGroup;
use crate::{map::tiles::MapFrame, tui::routes::app::dialog::PromptKind};

/// Ridge Trail with the focus on the map box in the details.
fn on_ridge() -> App {
    let mut app = app();
    app.select(2);
    app.follow_selection();
    app.pane = Pane::Details;
    app
}

/// Moves the focus with each action and gives the box after each move.
fn walk(app: &mut App, actions: &[Action]) -> Vec<DetailBox> {
    actions
        .iter()
        .map(|&action| {
            app.apply(action);
            app.detail_box
        })
        .collect()
}

#[test]
fn hjkl_move_the_focus_in_the_grid_of_two_columns() {
    use Action::{Down, Left, Right, Up};
    let mut app = on_ridge();
    assert_eq!(
        walk(
            &mut app,
            &[Down, Down, Right, Down, Down, Left, Down, Right]
        ),
        [
            DetailBox::Elevation,
            DetailBox::Pois(PoiGroup::Water),
            DetailBox::WaterGaps,
            DetailBox::Pois(PoiGroup::StayAndGo),
            DetailBox::Areas,
            DetailBox::Pois(PoiGroup::Sights),
            DetailBox::Transport,
            DetailBox::Forecast,
        ]
    );
    assert!(app.detail_follow, "the next draw shows the focused box");
    assert_eq!(
        walk(&mut app, &[Up, Down, Down, Down, Left, Right, Left, Up]),
        [
            DetailBox::Areas,
            DetailBox::Forecast,
            DetailBox::Links,
            DetailBox::PostNotes,
            DetailBox::Notes,
            DetailBox::PostNotes,
            DetailBox::Notes,
            DetailBox::PackingList,
        ]
    );
    app.apply(Action::Last);
    assert_eq!(app.detail_box, DetailBox::PostNotes);
    app.apply(Action::First);
    assert_eq!(app.detail_box, DetailBox::Map);
    app.apply(Up);
    assert_eq!(app.detail_box, DetailBox::Map);
    // `h` on a full-width box gives the focus to the list.
    app.apply(Left);
    assert_eq!(app.pane, Pane::Adventures);
    // `h` in the left column too.
    app.apply(Right);
    app.detail_box = DetailBox::Transport;
    app.apply(Left);
    assert_eq!(app.pane, Pane::Adventures);
    // The notes stand side by side: `h` from the notes gives the focus to the list.
    app.apply(Right);
    app.detail_box = DetailBox::Notes;
    app.apply(Left);
    assert_eq!(app.pane, Pane::Adventures);
}

#[test]
fn j_and_k_go_through_the_boxes_in_reading_order_in_one_column() {
    let mut app = on_ridge();
    app.detail_grid = false;
    let mut actions = vec![Action::Down; DetailBox::ALL.len()];
    actions.extend([Action::Up, Action::Right]);
    let mut expected = DetailBox::ALL[1..].to_vec();
    expected.extend([DetailBox::PostNotes, DetailBox::Notes, DetailBox::Notes]);
    assert_eq!(walk(&mut app, &actions), expected);
    app.apply(Action::Left);
    assert_eq!(app.pane, Pane::Adventures);
}

#[test]
fn i_or_enter_enters_a_box_with_a_mode_and_esc_leaves_it() {
    for (target, key) in [
        DetailBox::Map,
        DetailBox::Elevation,
        DetailBox::Pois(PoiGroup::Water),
        DetailBox::Areas,
        DetailBox::Links,
    ]
    .into_iter()
    .flat_map(|target| [(target, Action::EnterBox), (target, Action::Enter)])
    {
        let mut app = on_ridge();
        app.focus(target);
        assert_eq!(app.apply(key), None);
        assert_eq!(app.inside_box(), Some(target), "{target:?}");
        assert_eq!(app.mode(), Mode::Box);
        app.apply(Action::Back);
        assert_eq!(app.inside_box(), None, "{target:?}");
        assert_eq!((app.pane, app.detail_box), (Pane::Details, target));
        assert_eq!(app.mode(), Mode::Normal);
    }
}

#[test]
fn q_leaves_a_box_as_esc_does_and_never_quits_from_it() {
    let mut app = on_ridge();
    app.focus(DetailBox::Areas);
    app.apply(Action::EnterBox);
    assert_eq!(app.inside_box(), Some(DetailBox::Areas));
    assert_eq!(app.apply(Action::Quit), None, "no quit from inside a box");
    assert_eq!(app.inside_box(), None);
    assert_eq!(
        (app.pane, app.detail_box),
        (Pane::Details, DetailBox::Areas)
    );
    // Outside a box, `q` quits.
    assert_eq!(app.apply(Action::Quit), Some(Command::Quit));
}

#[test]
fn inside_the_profile_h_and_l_move_the_marker_one_km_within_the_track() {
    let mut app = on_ridge();
    app.focus(DetailBox::Elevation);
    assert_eq!(app.marker(), None, "only inside the profile");
    app.apply(Action::EnterBox);
    assert_eq!(app.marker(), Some(0));
    app.apply(Action::Left);
    assert_eq!(app.marker(), Some(0), "the marker stops at the start");
    app.apply(Action::Right);
    app.apply(Action::Right);
    assert_eq!(app.marker(), Some(2000));
    app.apply(Action::Left);
    assert_eq!(app.marker(), Some(1000));
    let length = app.selected().unwrap().tracks[1].stats.distance_m;
    for _ in 0..200 {
        app.apply(Action::Right);
    }
    assert_eq!(app.marker(), Some(length), "the marker stops at the end");
    app.apply(Action::Back);
    assert_eq!(app.marker(), None);
}

/// A box of the map that holds less than one km of the track: the marker starts inside the
/// part in view, not at the next full km after it.
#[test]
fn the_marker_starts_inside_a_short_part_in_view() {
    use crate::map::tiles::share_of;
    let mut app = on_ridge();
    let id = app.selected().unwrap().id;
    app.shapes.insert(
        id,
        Shapes {
            planned: Some(shape(10, 50.0)),
            tracked: Some(shape(9, 60.0)),
            ..Shapes::default()
        },
    );
    // A box of about 600 × 360 m around the fifth point of the track, near km 5.3.
    let fifth = Coordinate {
        latitude: 50.04,
        longitude: 10.04,
    };
    app.map_view.fit = Some(MapFrame::around(share_of(fifth), 14, 1.0, (400, 240)));
    app.map_view.steps = 2;
    let track = app.marker_shape().unwrap().clone();
    let (from, to) = app.map_view.track_span(&track).unwrap();
    assert!(to - from < 1000.0, "{from}..{to}");
    app.focus(DetailBox::Elevation);
    app.apply(Action::EnterBox);
    let marker = f64::from(app.marker().unwrap());
    assert!(
        marker >= from.floor() && marker <= to.ceil(),
        "{marker} in {from}..{to}"
    );
}

#[test]
fn the_map_centres_on_the_marker_and_the_profile_keeps_its_cut() {
    use crate::map::tiles::share_of;
    let mut app = on_ridge();
    let id = app.selected().unwrap().id;
    app.shapes.insert(
        id,
        Shapes {
            planned: Some(shape(10, 50.0)),
            tracked: Some(shape(9, 60.0)),
            ..Shapes::default()
        },
    );
    // A box of about 10 × 6 km around the start, two levels above the fit: the track of 9 km
    // to the north-east leaves it.
    let start = Coordinate {
        latitude: 50.0,
        longitude: 10.0,
    };
    app.map_view.fit = Some(MapFrame::around(share_of(start), 10, 1.0, (400, 240)));
    app.map_view.steps = 2;
    app.focus(DetailBox::Elevation);
    app.apply(Action::EnterBox);
    let track = app.marker_shape().unwrap().clone();
    let cut = app.profile_span(&track);
    assert!(cut.is_some());
    app.apply(Action::Right);
    app.apply(Action::Right);
    let point = app.marker_point().unwrap();
    assert_eq!(
        app.map_view.centre,
        Some(share_of(point)),
        "the map follows"
    );
    assert_eq!(app.profile_span(&track), cut, "the profile keeps its cut");
    assert_ne!(
        app.map_view.track_span(&track),
        cut,
        "the box of the map moved"
    );
    // Without the marker, the profile follows the box of the map again.
    app.apply(Action::Back);
    assert_eq!(app.profile_span(&track), app.map_view.track_span(&track));
}

#[test]
fn the_boxes_with_a_jump_and_the_notes_run_their_action() {
    let mut app = on_ridge();
    app.focus(DetailBox::Transport);
    assert_eq!(
        app.apply(Action::EnterBox),
        Some(Command::OpenTransport(AdventureId(1)))
    );
    app.focus(DetailBox::Forecast);
    assert_eq!(
        app.apply(Action::EnterBox),
        Some(Command::OpenWeather(AdventureId(1)))
    );
    assert_eq!(app.inside_box(), None, "a jump enters no mode");
    app.focus(DetailBox::PackingList);
    assert_eq!(app.apply(Action::EnterBox), None);
    assert!(
        app.status.text.starts_with("No templates yet."),
        "{}",
        app.status.text
    );
    app.lists = vec![PackingList {
        id: ListId(1),
        name: "Invented Kit".to_owned(),
        base: crate::model::Grams::new(4200),
        template: true,
    }];
    app.apply(Action::EnterBox);
    assert!(app.list_picker().is_some());
    for (target, note) in [
        (DetailBox::Notes, NoteKind::Before),
        (DetailBox::PostNotes, NoteKind::After),
    ] {
        for key in [Action::EnterBox, Action::Edit] {
            let mut app = on_ridge();
            app.focus(target);
            assert_eq!(app.apply(key), None, "{key:?}: Ctrl-G opens the editor");
            let Some(Overlay::Prompt(prompt)) = &app.overlay else {
                panic!("no prompt");
            };
            assert_eq!(prompt.kind, PromptKind::Notes(AdventureId(1), note));
        }
    }
}

/// Only `i` enters a box. On a box without an edit, `e` does nothing, also not the notes of
/// the adventure.
#[test]
fn e_enters_no_box_and_does_nothing_on_a_box_without_an_edit() {
    for target in [
        DetailBox::Map,
        DetailBox::Elevation,
        DetailBox::Pois(PoiGroup::Water),
        DetailBox::Transport,
        DetailBox::Areas,
        DetailBox::Forecast,
        DetailBox::Links,
        DetailBox::PackingList,
    ] {
        let mut app = on_ridge();
        app.focus(target);
        assert_eq!(app.apply(Action::Edit), None, "{target:?}");
        assert_eq!(app.inside_box(), None, "{target:?}");
        assert_eq!(app.overlay, None, "{target:?}");
        assert_eq!(app.mode(), Mode::Normal, "{target:?}");
    }
}

#[test]
fn i_in_the_list_does_nothing_and_the_import_is_the_command() {
    let mut app = on_ridge();
    app.pane = Pane::Adventures;
    assert_eq!(app.apply(Action::EnterBox), None);
    assert_eq!(
        (app.overlay.is_none(), app.file_pick.is_none()),
        (true, true)
    );
    app.apply(Action::Import);
    assert!(app.overlay.is_some(), "`:import` asks for the kind");
}

#[test]
fn the_keys_of_the_adventure_keep_working_in_normal_mode() {
    let mut app = on_ridge();
    app.focus(DetailBox::Areas);
    app.apply(Action::Dates);
    let Some(Overlay::Prompt(prompt)) = &app.overlay else {
        panic!("no prompt");
    };
    assert_eq!(prompt.kind, PromptKind::Dates(AdventureId(1)));
    app.overlay = None;
    app.apply(Action::ToggleAreas);
    assert!(!app.area_overlay);
    // Inside a box, a move that the box does not use does nothing, and `i` `e` open no draft.
    app.apply(Action::EnterBox);
    app.apply(Action::Down);
    assert_eq!(app.inside_box(), Some(DetailBox::Areas));
    for target in [
        DetailBox::Map,
        DetailBox::Pois(PoiGroup::Water),
        DetailBox::Areas,
    ] {
        app.focus(target);
        app.apply(Action::EnterBox);
        assert_eq!(app.apply(Action::Edit), None);
        assert_eq!(app.apply(Action::EnterBox), None);
        assert_eq!(
            (app.inside_box(), app.overlay.is_none()),
            (Some(target), true)
        );
    }
}

/// The map of the last draw: a box of 40 × 12 cells at zoom 8.
fn drawn() -> Drawn {
    Drawn {
        frame: MapFrame::around((0.5, 0.3), 8, 1.0, (400, 240)),
        fit_zoom: 8,
        origin: (0, 0),
        cells: (40, 12),
        visible: ratatui::layout::Rect::new(0, 0, 40, 12),
        margin: (10, 3),
    }
}

#[test]
fn hjkl_inside_the_map_pan_a_quarter_of_the_box() {
    let mut app = on_ridge();
    inside(&mut app, DetailBox::Map);
    app.apply(Action::Right);
    assert_eq!(
        app.status.error.as_deref(),
        Some("The pan needs the tile map in view.")
    );
    app.map_view.drawn = Some(drawn());
    app.apply(Action::Right);
    let (east, _) = app.map_view.centre.unwrap();
    assert!(east > 0.5, "{east}");
    app.apply(Action::Left);
    app.apply(Action::Left);
    let (west, _) = app.map_view.centre.unwrap();
    assert!(west < 0.5, "{west}");
    app.apply(Action::Down);
    let (_, south) = app.map_view.centre.unwrap();
    assert!(south > 0.3, "{south}");
    app.apply(Action::Up);
    app.apply(Action::Up);
    let (_, north) = app.map_view.centre.unwrap();
    assert!(north < 0.3, "{north}");
    assert_eq!(app.map_view.pan, (0, 0));
    app.apply(Action::ZoomIn);
    assert_eq!(app.map_view.steps, 1);
    assert_eq!(app.detail_box, DetailBox::Map, "the focus stays");
}

#[test]
fn the_link_keys_work_inside_the_links_and_the_cursor_keeps_its_link() {
    let mut app = on_ridge();
    app.adventures[0].links.push(Link {
        id: LinkId(2),
        label: "Hut".to_owned(),
        url: "https://example.org/hut".to_owned(),
        position: 1,
    });
    // On the focused box, `a` enters the box and adds a link.
    app.focus(DetailBox::Links);
    assert_eq!(app.cursor_link(), None);
    app.apply(Action::Add);
    let Some(Overlay::Prompt(prompt)) = &app.overlay else {
        panic!("no prompt");
    };
    assert_eq!(prompt.kind, PromptKind::NewLink(AdventureId(1)));
    assert_eq!(app.inside_box(), Some(DetailBox::Links));
    app.overlay = None;
    assert_eq!(app.cursor_link().unwrap().id, LinkId(1));
    app.apply(Action::Down);
    assert_eq!(app.cursor_link().unwrap().id, LinkId(2));
    assert_eq!(
        app.apply(Action::Enter),
        Some(Command::Open("https://example.org/hut".to_owned()))
    );
    assert_eq!(
        app.apply(Action::MoveUp),
        Some(Command::Edit(Edit::ReorderLink(
            AdventureId(1),
            LinkId(2),
            0
        )))
    );
    assert_eq!(app.apply(Action::MoveDown), None, "the last link stays");
    // A reload with the links in the other order keeps the cursor on its link.
    let mut adventures = app.adventures.clone();
    adventures[0].links.reverse();
    app.reloaded(adventures);
    assert_eq!(app.link_cursor, 0);
    assert_eq!(app.cursor_link().unwrap().id, LinkId(2));
    app.apply(Action::Edit);
    let Some(Overlay::Prompt(prompt)) = &app.overlay else {
        panic!("no prompt");
    };
    assert_eq!(prompt.kind, PromptKind::EditLink(AdventureId(1), LinkId(2)));
    app.overlay = None;
    app.apply(Action::Remove);
    assert!(app.in_dialog(), "x asks before it removes the link");
}

/// The boxes that a box-local key must leave alone.
const OTHER_BOXES: [DetailBox; 4] = [
    DetailBox::Elevation,
    DetailBox::Pois(PoiGroup::Water),
    DetailBox::Links,
    DetailBox::Notes,
];

#[test]
fn t_in_the_map_box_and_zt_everywhere_toggle_the_marked_routes() {
    let mut app = on_ridge();
    assert!(!app.trails, "off at the start");
    inside(&mut app, DetailBox::Map);
    assert_eq!(app.apply(Action::NextActivity), None);
    assert!(app.trails);
    assert_eq!(app.status.text, "marked routes: shown on the tile map");
    inside(&mut app, DetailBox::Notes);
    assert_eq!(app.apply(Action::NextActivity), None);
    assert!(app.trails, "`t` does nothing in another box");
    app.apply(Action::ToggleTrails);
    assert!(!app.trails);
    assert_eq!(app.inside_box(), Some(DetailBox::Notes));
}

#[test]
fn the_zoom_keys_work_only_in_the_map_box() {
    let mut app = on_ridge();
    // Without the tile map in view, `=` in the map box says so.
    app.apply(Action::ZoomIn);
    assert!(app.status.error.is_some(), "the focused map box zooms");
    inside(&mut app, DetailBox::Map);
    app.status.error = None;
    app.apply(Action::ZoomOut);
    assert!(app.status.error.is_some(), "the map box zooms inside too");
    app.status.error = None;
    for target in OTHER_BOXES {
        app.pane = Pane::Details;
        app.focus(target);
        for action in [Action::ZoomIn, Action::ZoomOut, Action::FitMap] {
            assert_eq!(app.apply(action), None);
        }
        assert_eq!(app.status.error, None, "{target:?}");
        assert_eq!(app.focused_box(), Some(target));
    }
    app.focus_adventures();
    app.apply(Action::ZoomIn);
    assert_eq!(app.status.error, None, "the list zooms nothing");
}

#[test]
fn the_link_keys_work_only_in_the_links_box() {
    let mut app = on_ridge();
    for target in [
        DetailBox::Map,
        DetailBox::Pois(PoiGroup::Water),
        DetailBox::Notes,
    ] {
        app.focus(target);
        for action in [
            Action::Add,
            Action::Remove,
            Action::MoveDown,
            Action::MoveUp,
        ] {
            assert_eq!(app.apply(action), None, "{target:?} {action:?}");
            assert_eq!(app.overlay, None, "{target:?} {action:?}");
        }
    }
    // On the focused Links box, `x` enters the box and asks for the link under the cursor.
    app.focus(DetailBox::Links);
    app.apply(Action::Remove);
    assert_eq!(app.inside_box(), Some(DetailBox::Links));
    assert!(app.in_dialog(), "x asks for the link");
    // Without a link, `x` stays out of the box, as `:delete` does, and `a` still enters.
    app.overlay = None;
    let index = app.order[app.cursor];
    app.adventures[index].links.clear();
    app.focus(DetailBox::Links);
    app.in_box = false;
    assert_eq!(app.apply(Action::Remove), None);
    assert_eq!(app.inside_box(), None);
    assert_eq!(app.delete_command(), None);
    assert_eq!(app.inside_box(), None);
    app.apply(Action::Add);
    assert_eq!(app.inside_box(), Some(DetailBox::Links));
    // In the list, `a` adds an adventure.
    app.overlay = None;
    app.focus_adventures();
    app.apply(Action::Add);
    let Some(Overlay::Prompt(prompt)) = &app.overlay else {
        panic!("no prompt");
    };
    assert_eq!(prompt.kind, PromptKind::NewAdventure);
}

#[test]
fn inside_a_box_a_key_that_the_box_does_not_use_does_nothing() {
    let mut app = on_ridge();
    app.adventures[0].links.clear();
    inside(&mut app, DetailBox::Links);
    // Without a link, `x` asks nothing, so the adventure stays.
    for action in [
        Action::Remove,
        Action::Rename,
        Action::Dates,
        Action::ToggleStatus,
        Action::Filter,
        Action::OpenList,
    ] {
        assert_eq!(app.apply(action), None, "{action:?}");
        assert_eq!(app.overlay, None, "{action:?}");
        assert_eq!(app.inside_box(), Some(DetailBox::Links), "{action:?}");
    }
    // `?` and the view keys of `z` stay.
    app.apply(Action::ToggleLegend);
    assert!(app.legend);
    app.apply(Action::Help);
    assert_eq!(app.overlay, Some(Overlay::Help));
}

#[test]
fn inside_the_map_box_m_and_a_change_the_layer_and_the_areas() {
    let mut app = on_ridge();
    let id = app.selected().unwrap().id;
    let shown = app.area_overlay;
    // Outside the map box, `m` does nothing.
    app.focus(DetailBox::Map);
    assert_eq!(app.apply(Action::MapLayer), None);
    app.focus_adventures();
    assert_eq!(app.apply(Action::MapLayer), None);
    inside(&mut app, DetailBox::Map);
    assert!(matches!(
        app.apply(Action::MapLayer),
        Some(Command::SetLayer { id: layer_id, .. }) if layer_id == id
    ));
    app.apply(Action::Add);
    assert_eq!(app.area_overlay, !shown);
    assert_eq!(app.overlay, None, "a adds no adventure inside the map");
}

#[test]
fn the_z_keys_work_in_the_list_in_a_box_and_inside_a_box() {
    let mut app = on_ridge();
    let id = app.selected().unwrap().id;
    let set_layer = |command: Option<Command>| matches!(command, Some(Command::SetLayer { id: layer_id, .. }) if layer_id == id);
    app.focus_adventures();
    assert!(set_layer(app.apply(Action::NextLayer)));
    app.pane = Pane::Details;
    app.focus(DetailBox::Notes);
    assert!(set_layer(app.apply(Action::NextLayer)));
    inside(&mut app, DetailBox::Pois(PoiGroup::Water));
    assert!(set_layer(app.apply(Action::NextLayer)));
    let shown = app.area_overlay;
    app.apply(Action::ToggleAreas);
    assert_eq!(app.area_overlay, !shown);
    assert_eq!(app.inside_box(), Some(DetailBox::Pois(PoiGroup::Water)));
}
