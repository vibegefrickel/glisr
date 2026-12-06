//! The prefix keys in every tab: the hint of the next keys in the status bar, and the drop of the
//! prefix by another key, by a click and by the wheel.

use super::{transport_links::give_transport, *};
use crate::tui::{routes::app::Overlay, weather::app::tests::places};

/// The cursor of the list of the current tab.
fn cursor(session: &Session) -> usize {
    match session.bar.current {
        Tab::Weather => session.weather.app.place_cursor,
        Tab::Routes => session.routes.app.cursor,
        Tab::Transport => session.transport.app.cursor,
        Tab::Gear => session.gear.app.entry_cursor,
    }
}

/// The prefix that waits in the current tab.
fn pending(session: &Session) -> Option<&'static str> {
    match session.bar.current {
        Tab::Weather => session.weather.app.keys.pending(),
        Tab::Routes => session.routes.app.keys.pending(),
        Tab::Transport => session.transport.app.keys.pending(),
        Tab::Gear => session.gear.app.keys.pending(),
    }
}

/// A session with more than one entry in the list of each tab. The places get no forecast.
fn filled(dir: &tempfile::TempDir) -> Session {
    let (mut session, _messages) = session_with(dir, &linked_adventures());
    give_transport(dir, &[AdventureId(1), AdventureId(2)]);
    session
        .weather
        .app
        .keep_selection(|app| app.places = places());
    session
}

#[tokio::test]
async fn a_prefix_shows_its_keys_and_another_key_drops_them_in_every_tab() {
    let dir = tempfile::tempdir().unwrap();
    let mut session = filled(&dir);
    for tab in Tab::ALL {
        session.change_tab(tab);
        let start = cursor(&session);
        press(&mut session, "g");
        assert_eq!(pending(&session), Some("g"), "{tab:?}");
        let screen = drawn(&mut session);
        assert!(screen.contains("g:  g top"), "{tab:?}: {screen}");
        // `q` does not complete the prefix, so it only drops it and quits nothing.
        press(&mut session, "q");
        assert!(!drawn(&mut session).contains("g:  g top"), "{tab:?}");
        press(&mut session, "j");
        assert_eq!(cursor(&session), start + 1, "{tab:?}");
    }
}

#[tokio::test]
async fn the_hint_names_the_keys_of_each_prefix() {
    let dir = tempfile::tempdir().unwrap();
    let mut session = filled(&dir);
    for (tab, keys, hint) in [
        (Tab::Routes, "z", "z:  m map layer  a areas  l legend"),
        (Tab::Routes, "o", "o:  a outdooractive"),
        (Tab::Gear, "z", "z:  o order"),
        (Tab::Weather, "o", "o:  o browser"),
        (Tab::Transport, "o", "o:  d bahn.de  l l.de"),
    ] {
        session.change_tab(tab);
        press(&mut session, keys);
        let screen = drawn(&mut session);
        assert!(screen.contains(hint), "{tab:?} {keys}: {screen}");
        session.on_event(&key(KeyCode::Esc));
    }
}

#[tokio::test]
async fn a_click_and_the_wheel_drop_the_prefix_in_every_tab() {
    let dir = tempfile::tempdir().unwrap();
    let mut session = filled(&dir);
    for tab in Tab::ALL {
        session.change_tab(tab);
        for event in [
            mouse(MouseEventKind::ScrollDown),
            mouse(MouseEventKind::Down(MouseButton::Left)),
        ] {
            press(&mut session, "g");
            session.on_event(&event);
            assert_eq!(pending(&session), None, "{tab:?} {event:?}");
            assert!(!drawn(&mut session).contains("g:  g top"), "{tab:?}");
        }
    }
}

#[tokio::test]
async fn the_hint_shows_only_in_the_normal_mode() {
    let dir = tempfile::tempdir().unwrap();
    let mut session = filled(&dir);
    session.change_tab(Tab::Routes);
    press(&mut session, "g");
    session.routes.app.overlay = Some(Overlay::Help);
    assert!(!drawn(&mut session).contains("g:  g top"));
    session.routes.app.overlay = None;
    assert!(drawn(&mut session).contains("g:  g top"));
    // Inside a box, only the `z` keys work, so only their hint shows.
    session.on_event(&key(KeyCode::Esc));
    session.on_event(&key(KeyCode::Enter));
    press(&mut session, "i");
    assert_eq!(
        session.routes.app.inside_box(),
        Some(crate::tui::routes::app::DetailBox::Map)
    );
    for prefix in ["g", "o"] {
        press(&mut session, prefix);
        assert!(
            !drawn(&mut session).contains(&format!("{prefix}:  ")),
            "{prefix}"
        );
        session.on_event(&key(KeyCode::Esc));
        session.on_event(&key(KeyCode::Char('i')));
    }
    press(&mut session, "z");
    assert!(drawn(&mut session).contains("z:  m map layer"));
    session.on_event(&key(KeyCode::Esc));
    session.on_event(&key(KeyCode::Char('i')));
    // `g` starts no prefix inside the Map box, so `l` pans.
    press(&mut session, "g");
    assert_eq!(pending(&session), None);
    let pan = session.routes.app.map_view.pan;
    press(&mut session, "l");
    assert!(
        session.routes.app.map_view.pan != pan
            || session.routes.app.status.error.as_deref()
                == Some("The pan needs the tile map in view."),
        "{:?}",
        session.routes.app.status
    );
    // Inside the box of the POIs, `og` works, and its hint shows only `g`.
    session
        .routes
        .app
        .focus(crate::tui::routes::app::DetailBox::Pois(
            crate::model::PoiGroup::Water,
        ));
    session.routes.app.in_box = true;
    press(&mut session, "o");
    let screen = drawn(&mut session);
    assert!(screen.contains("o:  g google maps"), "{screen}");
    assert!(!screen.contains("a outdooractive"), "{screen}");
}

/// `gg` inside the POIs and the links puts the inner cursor on the first entry, as `G` puts it
/// on the last.
#[tokio::test]
async fn g_g_inside_the_pois_and_the_links_goes_to_the_first_entry() {
    let dir = tempfile::tempdir().unwrap();
    let mut session = filled(&dir);
    session.change_tab(Tab::Routes);
    session.on_event(&key(KeyCode::Enter));
    let app = &mut session.routes.app;
    app.focus(crate::tui::routes::app::DetailBox::Pois(
        crate::model::PoiGroup::Water,
    ));
    app.in_box = true;
    app.poi_cursor = 2;
    press(&mut session, "g");
    assert!(drawn(&mut session).contains("g:  g top"));
    press(&mut session, "g");
    assert_eq!(session.routes.app.poi_cursor, 0);
    let app = &mut session.routes.app;
    app.focus(crate::tui::routes::app::DetailBox::Links);
    app.in_box = true;
    app.link_cursor = 1;
    press(&mut session, "g");
    press(&mut session, "g");
    assert_eq!(session.routes.app.link_cursor, 0);
}
