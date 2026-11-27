//! Render tests of the whole screen on a `TestBackend`: the shared helpers. Each topic has its
//! own file.

use jiff::{Timestamp, tz::TimeZone};
use ratatui::{Terminal, backend::TestBackend, buffer::Cell};
use tuilibr::terminal::start::Start;

use super::*;
use crate::tui::weather::{
    app::tests::{app_with_forecasts, now},
    frame::{Layout as FrameLayout, buffer},
    keys::Action,
};

mod glyphs;
mod header;
mod pictures;
mod places;
mod screen;
mod status;
mod weather;

/// The sizes of the draw tests: the default terminal, a large one, and a narrow one that
/// stacks the panes.
const SIZES: [(u16, u16); 4] = [(80, 26), (120, 40), (120, 51), (50, 30)];
const LAYOUTS: [FrameLayout; 2] = [FrameLayout::Maximal, FrameLayout::Minimal];

/// 15:04 in Berlin on 2026-11-19, 4 minutes after the fetch of the test forecasts.
fn clock() -> Clock {
    Clock {
        now: now(),
        zone: TimeZone::get("Europe/Berlin").unwrap(),
    }
}

fn drawn(app: &mut App, width: u16, height: u16) -> Terminal<TestBackend> {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    redraw(&mut terminal, app);
    terminal
}

fn redraw(terminal: &mut Terminal<TestBackend>, app: &mut App) {
    let mut pictures = PictureCache::new(Start::without_kitty(), true);
    terminal
        .draw(|frame| draw(frame, app, &mut pictures, &clock(), &mut TabBar::default()))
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

/// An app with forecasts in `layout`.
fn app_in(layout: FrameLayout) -> App {
    let mut app = app_with_forecasts();
    app.panes = frame::Panes::new(layout, true);
    app
}

/// Prints the screen, so a failed test shows what it saw.
fn shown(terminal: &Terminal<TestBackend>) -> String {
    format!("\n{}", screen(terminal))
}

#[test]
fn the_system_clock_reads_the_time_of_the_computer() {
    let before = Timestamp::now();
    let clock = Clock::system();
    assert!(clock.now >= before);
    assert_eq!(clock.zone, TimeZone::system());
}

#[test]
fn ctrl_b_gives_the_weather_the_whole_width_without_a_box() {
    let mut app = app_in(FrameLayout::Maximal);
    let boxed = drawn(&mut app, 100, 30);
    assert!(row_of(&boxed, 0).contains("Places"), "{}", shown(&boxed));
    app.apply(Action::ToggleList);
    let terminal = drawn(&mut app, 100, 30);
    let screen = screen(&terminal);
    assert!(!screen.contains("Places"), "{}", shown(&terminal));
    assert!(!screen.contains('╭'), "the minimal layout has no box");
    assert_eq!(app.mouse.layout.places, Rect::default());
    assert_eq!(app.mouse.layout.weather.x, 0);
}
