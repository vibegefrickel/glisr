//! The four tabs of glisr and their group at the left of the status bar, as the network tabs of
//! schnattr. `H` and `L` change the tab, and a click on a tab selects it.

use ratatui::{
    layout::Rect,
    style::{Modifier, Style},
    text::Span,
};

use crate::tui::frame;

/// One tab of the status bar, in the order of the bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Tab {
    /// The forecasts of the places. glisr starts here.
    #[default]
    Weather,
    /// The adventures with their tracks.
    Routes,
    /// The trips by train and tram to the start and back.
    Transport,
    /// The closet and the packing lists.
    Gear,
}

impl Tab {
    /// Every tab, in the order of the bar.
    pub(crate) const ALL: [Self; 4] = [Self::Weather, Self::Routes, Self::Transport, Self::Gear];

    /// The Nerd Font glyph on the bar. The code points come from `glyphnames.json` of Nerd Fonts
    /// 3.5.1.
    pub(crate) const fn glyph(self) -> char {
        match self {
            Self::Weather => '\u{F0595}',   // md-weather_partly_cloudy
            Self::Routes => '\u{F0D7F}',    // md-hiking
            Self::Transport => '\u{F052C}', // md-train
            Self::Gear => '\u{F0E10}',      // md-bag_personal
        }
    }

    /// The place of the tab on the bar, from 0.
    pub(crate) const fn index(self) -> usize {
        match self {
            Self::Weather => 0,
            Self::Routes => 1,
            Self::Transport => 2,
            Self::Gear => 3,
        }
    }

    /// `L`: the tab to the right. After the last tab, the first tab follows.
    pub(crate) const fn next(self) -> Self {
        Self::ALL[(self.index() + 1) % Self::ALL.len()]
    }

    /// `H`: the tab to the left. Before the first tab, the last tab follows.
    pub(crate) const fn previous(self) -> Self {
        Self::ALL[(self.index() + Self::ALL.len() - 1) % Self::ALL.len()]
    }
}

/// The tab group of one draw: the current tab goes in, the areas of the tabs come out, for the
/// mouse.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct TabBar {
    pub(crate) current: Tab,
    /// The area of each tab of `Tab::ALL`, from the last draw. A tab that does not fit has an
    /// empty area.
    pub(crate) areas: Vec<Rect>,
}

impl TabBar {
    /// The bar before a draw, without areas.
    pub(crate) const fn new(current: Tab) -> Self {
        Self {
            current,
            areas: Vec::new(),
        }
    }

    /// The tabs as the first parts of the left group of the bar, one glyph each, as the network
    /// tabs of schnattr. The glyph takes a slot of 2 cells, so each tab takes 4 cells. The
    /// current tab is bold on the ground of a selected row in an unfocused list.
    pub(crate) fn spans(&self) -> Vec<Span<'static>> {
        Tab::ALL
            .into_iter()
            .map(|tab| {
                let style = if tab == self.current {
                    frame::unfocused_selection().add_modifier(Modifier::BOLD)
                } else {
                    Style::new()
                };
                Span::styled(format!(" {}  ", tab.glyph()), style)
            })
            .collect()
    }

    /// Keeps the areas of the tabs from the areas of the whole left group of the bar.
    pub(crate) fn take_areas(&mut self, mut left: Vec<Rect>) {
        left.truncate(Tab::ALL.len());
        self.areas = left;
    }

    /// The tab under the cell at `column`, `row`.
    pub(crate) fn tab_at(&self, column: u16, row: u16) -> Option<Tab> {
        let position = ratatui::layout::Position::new(column, row);
        self.areas
            .iter()
            .zip(Tab::ALL)
            .find(|(area, _)| area.contains(position))
            .map(|(_, tab)| tab)
    }
}

/// The text of the whole tab group, for the tests that read the bar.
#[cfg(test)]
pub(crate) fn group_text() -> String {
    TabBar::default()
        .spans()
        .iter()
        .map(|span| span.content.as_ref())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_and_previous_go_round() {
        assert_eq!(Tab::Weather.next(), Tab::Routes);
        assert_eq!(Tab::Gear.next(), Tab::Weather);
        assert_eq!(Tab::Weather.previous(), Tab::Gear);
        assert_eq!(Tab::Transport.previous(), Tab::Routes);
        for tab in Tab::ALL {
            assert_eq!(Tab::ALL[tab.index()], tab);
            assert_eq!(tab.next().previous(), tab);
        }
    }

    #[test]
    fn glisr_starts_on_the_weather_tab() {
        assert_eq!(Tab::default(), Tab::Weather);
    }

    #[test]
    fn the_spans_show_the_glyph_of_every_tab_and_mark_the_current_one() {
        let bar = TabBar::new(Tab::Gear);
        let spans = bar.spans();
        let glyphs: Vec<_> = spans.iter().map(|span| span.content.trim()).collect();
        assert_eq!(glyphs, ["\u{F0595}", "\u{F0D7F}", "\u{F052C}", "\u{F0E10}"]);
        for span in &spans {
            assert_eq!(span.width(), 4, "{span:?}");
        }
        assert!(spans[3].style.add_modifier.contains(Modifier::BOLD));
        assert!(!spans[0].style.add_modifier.contains(Modifier::BOLD));
    }

    #[test]
    fn a_click_finds_the_tab_under_it() {
        let mut bar = TabBar::new(Tab::Weather);
        bar.take_areas(vec![
            Rect::new(2, 9, 9, 1),
            Rect::new(11, 9, 8, 1),
            Rect::new(19, 9, 11, 1),
            Rect::new(30, 9, 6, 1),
            Rect::new(36, 9, 5, 1),
        ]);
        assert_eq!(bar.areas.len(), 4);
        assert_eq!(bar.tab_at(2, 9), Some(Tab::Weather));
        assert_eq!(bar.tab_at(31, 9), Some(Tab::Gear));
        assert_eq!(bar.tab_at(37, 9), None);
        assert_eq!(bar.tab_at(2, 8), None);
    }
}
