//! Render tests of the whole screen on a `TestBackend`: the shared helpers. Each topic has its
//! own file.

use jiff::{Timestamp, tz::TimeZone};
use ratatui::{Terminal, backend::TestBackend, buffer::Cell};
use tuilibr::terminal::start::Start;

use super::*;
use crate::{
    model::ListId,
    tui::gear::{
        app::tests::{app, app_on},
        frame::{Layout as FrameLayout, buffer},
        keys::Action,
    },
};

mod closet;
mod details;
mod dialogs;
mod entries;
mod glyphs;
mod list;
mod list_header;
mod lists;
mod pictures;
mod screen;

/// The sizes of the draw tests: the default terminal, a large one, and a narrow one.
const SIZES: [(u16, u16); 3] = [(80, 26), (120, 40), (60, 30)];
const LAYOUTS: [FrameLayout; 2] = [FrameLayout::Maximal, FrameLayout::Minimal];

/// 15:04 in Berlin on 2026-11-19.
fn clock() -> Clock {
    Clock {
        now: "2026-11-19T14:04:00Z".parse().unwrap(),
        zone: TimeZone::get("Europe/Berlin").unwrap(),
    }
}

fn drawn(app: &mut App, width: u16, height: u16) -> Terminal<TestBackend> {
    drawn_with_start(app, width, height, Start::without_kitty(), true).0
}

/// A draw on `start` with the config switch `pictures_on`. The cache keeps the placements.
fn drawn_with_start(
    app: &mut App,
    width: u16,
    height: u16,
    start: Start,
    pictures_on: bool,
) -> (Terminal<TestBackend>, PictureCache) {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    let mut pictures = PictureCache::new(start, pictures_on);
    redraw(&mut terminal, app, &mut pictures);
    (terminal, pictures)
}

/// Starts the next picture frame, draws the text and then records the placements.
fn redraw(terminal: &mut Terminal<TestBackend>, app: &mut App, pictures: &mut PictureCache) {
    pictures.flush(&mut Vec::new()).unwrap();
    terminal
        .draw(|frame| draw(frame, app, pictures, &clock(), &mut TabBar::default()))
        .unwrap();
}

fn screen(terminal: &Terminal<TestBackend>) -> String {
    buffer::text(terminal.backend().buffer())
}

fn row_of(terminal: &Terminal<TestBackend>, row: u16) -> String {
    buffer::row(terminal.backend().buffer(), row)
}

fn cell(terminal: &Terminal<TestBackend>, x: u16, y: u16) -> Cell {
    terminal.backend().buffer()[(x, y)].clone()
}

/// The position of the first cell of `needle`.
fn find(terminal: &Terminal<TestBackend>, needle: &str) -> (u16, u16) {
    buffer::find(terminal.backend().buffer(), needle)
        .unwrap_or_else(|| panic!("{needle:?} is missing{}", shown(terminal)))
}

/// Prints the screen, so a failed test shows what it saw.
fn shown(terminal: &Terminal<TestBackend>) -> String {
    format!("\n{}", screen(terminal))
}

/// The app with `selection` and the focus in the right pane.
fn content_app(selection: Selection) -> App {
    let mut app = app_on(selection);
    app.pane = Pane::Content;
    app
}

fn ridge() -> App {
    content_app(Selection::List(ListId(1)))
}

/// The top left cell of the right pane, outside the padding.
fn content_origin(app: &App) -> (u16, u16) {
    let content = app.mouse.layout.content;
    (content.x, content.y)
}

#[test]
fn the_system_clock_reads_the_time_of_the_computer() {
    let before = Timestamp::now();
    let clock = Clock::system();
    assert!(clock.now >= before);
    assert_eq!(clock.zone, TimeZone::system());
}

/// The text of row `y` inside the right pane.
fn content_row(terminal: &Terminal<TestBackend>, app: &App, y: u16) -> String {
    let content = app.mouse.layout.content;
    (content.x..content.right())
        .map(|x| cell(terminal, x, y).symbol().to_owned())
        .collect()
}

#[test]
fn ctrl_b_gives_the_right_pane_the_whole_width_without_a_box() {
    let mut app = app();
    let boxed = drawn(&mut app, 100, 30);
    assert!(row_of(&boxed, 0).contains("Lists"), "{}", shown(&boxed));
    app.apply(Action::ToggleList);
    let terminal = drawn(&mut app, 100, 30);
    assert!(
        !row_of(&terminal, 0).contains("Lists"),
        "{}",
        shown(&terminal)
    );
    assert!(
        !screen(&terminal).contains('╭'),
        "the minimal layout has no box"
    );
    assert_eq!(app.mouse.layout.lists, Rect::default());
    assert_eq!(app.mouse.layout.content.x, 0);
}
