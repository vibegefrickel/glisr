//! The Routes tab and the Transport tab before their milestones: two empty panes, the status bar
//! and the message row.

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Margin, Rect},
    style::Color,
    widgets::Paragraph,
};
use tuilibr::time;

use crate::tui::{
    clock::Clock,
    frame::{self, BarView, ModeView, OmniboxView, Tone},
    tabs::TabBar,
};

/// The keys of an empty tab, in the message row.
const HINT: &str = "H L tabs · q quit";

/// One frame of an empty tab. The draw stores the areas of the tabs in `bar`.
pub(crate) fn draw(frame: &mut Frame<'_>, panes: frame::Panes, bar: &mut TabBar, clock: &Clock) {
    let [main, bar_area, message] = Layout::vertical([
        Constraint::Min(0),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(frame.area());
    let name = bar.current.name();
    let content = draw_panes(frame, panes, main, name);
    let note = format!("The {name} tab comes in a later release.");
    frame.render_widget(
        Paragraph::new(note).style(frame::note()),
        content.inner(Margin::new(1, 1)),
    );
    let view = BarView {
        mode: ModeView {
            name: "NORMAL".to_owned(),
            short_name: "N".to_owned(),
            color: Color::Red,
        },
        left: bar.spans(),
        middle: Vec::new(),
        right: Vec::new(),
        time: time::bar_time(&clock.now.to_zoned_datetime(clock.zone.clone())),
        icons: Vec::new(),
    };
    let areas = frame::draw_bar(frame, view, bar_area, bar.current.index());
    bar.take_areas(areas);
    let inset = Rect {
        x: message.x + 1,
        width: message.width.saturating_sub(1),
        ..message
    };
    let hint = OmniboxView::Status {
        text: HINT,
        tone: Tone::Note,
        keep_end: false,
    };
    frame::draw_omnibox(frame, inset, &hint);
}

/// The frame of the two panes in the layout of the config. Returns the area of the right pane.
fn draw_panes(frame: &mut Frame<'_>, panes: frame::Panes, area: Rect, name: &str) -> Rect {
    let buffer = frame.buffer_mut();
    if panes.layout() == frame::Layout::Minimal {
        let (_list, split, content) = frame::split(area, true);
        frame::divider(buffer, split);
        return content;
    }
    let (list_box, content_box) = frame::split_boxed(area, true);
    frame::pane_box(buffer, list_box, name, true);
    frame::pane_box(buffer, content_box, "Details", false)
}

#[cfg(test)]
mod tests {
    use jiff::{Timestamp, tz::TimeZone};
    use ratatui::{Terminal, backend::TestBackend};

    use super::*;
    use crate::tui::tabs::Tab;

    fn screen(layout: frame::Layout, tab: Tab) -> (String, TabBar) {
        let mut terminal = Terminal::new(TestBackend::new(80, 12)).unwrap();
        let clock = Clock {
            now: Timestamp::UNIX_EPOCH,
            zone: TimeZone::UTC,
        };
        let mut bar = TabBar::new(tab);
        terminal
            .draw(|frame| draw(frame, frame::Panes::new(layout, true), &mut bar, &clock))
            .unwrap();
        (frame::buffer::joined(terminal.backend().buffer()), bar)
    }

    #[test]
    fn an_empty_tab_names_itself_and_shows_the_tabs_and_the_keys() {
        let (text, bar) = screen(frame::Layout::Maximal, Tab::Routes);
        assert!(
            text.contains("The Routes tab comes in a later release."),
            "{text}"
        );
        assert!(text.contains("Weather  Routes  Transport  Gear"), "{text}");
        assert!(text.contains(HINT), "{text}");
        assert_eq!(bar.areas.len(), 4);
        assert!(bar.areas.iter().all(|area| area.y == 10));
    }

    #[test]
    fn the_minimal_layout_has_no_boxes() {
        let (text, _bar) = screen(frame::Layout::Minimal, Tab::Transport);
        assert!(text.contains("The Transport tab comes"), "{text}");
        assert!(!text.contains("Details"), "{text}");
    }
}
