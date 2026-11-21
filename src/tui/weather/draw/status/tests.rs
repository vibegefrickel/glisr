//! The message row and the mode block while a dialog of the place edits is open.

use jiff::tz::TimeZone;
use ratatui::{Terminal, backend::TestBackend};
use tuilibr::terminal::start::Start;

use crate::{
    tui::pictures::PictureCache,
    tui::weather::{
        app::{
            App, Overlay,
            tests::{app_with_forecasts, now},
        },
        draw::{Clock, draw},
        keys::Action,
    },
};

fn rows(app: &mut App) -> Vec<String> {
    let clock = Clock {
        now: now(),
        zone: TimeZone::get("Europe/Berlin").unwrap(),
    };
    let mut terminal = Terminal::new(TestBackend::new(80, 26)).unwrap();
    let mut pictures = PictureCache::new(Start::without_kitty(), true);
    terminal
        .draw(|frame| {
            draw(
                frame,
                app,
                &mut pictures,
                &clock,
                &mut crate::tui::tabs::TabBar::default(),
            );
        })
        .unwrap();
    let buffer = terminal.backend().buffer();
    (0..26)
        .map(|y| (0..80).map(|x| buffer[(x, y)].symbol()).collect())
        .collect()
}

#[test]
fn the_add_dialog_shows_its_mode_and_its_prompt() {
    let mut app = app_with_forecasts();
    app.apply(Action::Add);
    for character in "Tal".chars() {
        app.input.insert(character);
    }
    let rows = rows(&mut app);
    assert!(rows[24].starts_with(" ADD "), "{}", rows[24]);
    assert!(rows[25].contains("add: Tal"), "{}", rows[25]);
}

#[test]
fn the_rename_dialog_starts_with_the_name() {
    let mut app = app_with_forecasts();
    app.apply(Action::Rename);
    let rows = rows(&mut app);
    assert!(rows[24].contains("RENAME"), "{}", rows[24]);
    assert!(rows[25].contains("rename: Leipzig"), "{}", rows[25]);
}

#[test]
fn the_question_names_the_place_and_the_answers() {
    let mut app = app_with_forecasts();
    app.apply(Action::Remove);
    assert_eq!(app.overlay, Some(Overlay::Confirm));
    let rows = rows(&mut app);
    assert!(rows[24].contains("CONFIRM"), "{}", rows[24]);
    assert!(rows[25].contains("remove Leipzig, Saxony"), "{}", rows[25]);
    assert!(rows[25].contains("y remove"), "{}", rows[25]);
    assert!(rows[25].contains("esc keep"), "{}", rows[25]);
}
