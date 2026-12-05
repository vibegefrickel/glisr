//! The box of `:help`: the commands of the current tab with one line each, as in schnattr. `?`
//! stays the help of the keys. Any key or click closes the box.

use ratatui::{
    Frame,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};
use tuilibr::cells::to_u16;

use crate::tui::{
    command::Command,
    frame::{self, CommandSpec, DIALOG_FRAME_COLUMNS, DIALOG_FRAME_ROWS},
};

/// The column of the names, with the `:` and one blank.
const NAME_WIDTH: usize = 12;
/// The column of the descriptions. The longest line fits it.
const TEXT_WIDTH: usize = 40;
/// The lines after the commands.
const NOTES: [&str; 3] = [
    ":delete asks first, :delete! does not.",
    "tab completes a name, esc closes the line.",
    "? shows the keys.",
];

/// The lines of the box: each command of the tab, a blank line, then the notes.
pub(crate) fn lines(commands: &[CommandSpec<'static, Command>]) -> Vec<Line<'static>> {
    let bold = Style::new().add_modifier(Modifier::BOLD);
    commands
        .iter()
        .map(|command| {
            Line::from(vec![
                Span::styled(
                    format!("{:<NAME_WIDTH$}", format!(":{}", command.name)),
                    bold,
                ),
                Span::raw(command.about),
            ])
        })
        .chain(std::iter::once(Line::default()))
        .chain(NOTES.into_iter().map(Line::raw))
        .collect()
}

/// The box in the middle of the screen, over the panes.
pub(crate) fn draw(frame: &mut Frame<'_>, commands: &[CommandSpec<'static, Command>]) {
    let lines = lines(commands);
    let width = to_u16(NAME_WIDTH + TEXT_WIDTH).saturating_add(DIALOG_FRAME_COLUMNS);
    let height = to_u16(lines.len()).saturating_add(DIALOG_FRAME_ROWS);
    let inner = frame::dialog_box(
        frame,
        frame.area(),
        "glisr commands",
        (width, height),
        Some("any key closes"),
    );
    frame.render_widget(Paragraph::new(lines), inner);
}
