//! Drawing Learn mode: the lesson's board and what the trainer says.

use super::{SquareLook, draw_squares};
use crate::app::App;
use chess_trainer::trainer::Trainer;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color as Tui, Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::{Block, Paragraph, Wrap};

/// Draws the lesson's board.
pub fn draw_board(frame: &mut Frame, area: Rect, app: &App, lesson: &Trainer, size: (u16, u16)) {
    let squares = lesson.squares();
    draw_squares(frame, area, " Learn ", app, size, |sq| {
        let view = squares.iter().find(|v| v.square == sq);
        view.map_or_else(SquareLook::default, |v| SquareLook {
            piece: v.piece,
            selected: v.selected,
            check: v.check,
            target: v.target,
            last_move: v.last_move,
        })
    });
}

/// Draws the opening, the explanation and the moves.
pub fn draw_side(frame: &mut Frame, area: Rect, lesson: &Trainer) {
    let [about, says, moves] = Layout::vertical([
        Constraint::Length(6),
        Constraint::Min(8),
        Constraint::Length(8),
    ])
    .areas(area);
    let bold = Style::new().add_modifier(Modifier::BOLD);
    let gray = Style::new().fg(Tui::Gray);
    let (titles, lines) = (lesson.opening_titles(), lesson.line_titles());
    let title = |titles: &[String], i: usize| titles.get(i).cloned().unwrap_or_default();
    // While practising, the name of the line would give the answer away.
    let line = match lesson.practising() {
        true => "Practising: find the moves".to_string(),
        false => title(&lines, lesson.line_index()),
    };
    let due = match lesson.due_count() {
        0 => "Nothing due today".to_string(),
        n => format!("Due today: {n} (press d)"),
    };
    let text = vec![
        Line::styled(title(&titles, lesson.opening_index()), bold),
        Line::from(line),
        Line::styled(lesson.progress(), gray),
        Line::styled(due, gray),
    ];
    frame.render_widget(
        Paragraph::new(text).block(Block::bordered().title(" Opening ")),
        about,
    );
    frame.render_widget(
        Paragraph::new(lesson.message())
            .block(Block::bordered().title(" Coach "))
            .wrap(Wrap { trim: true }),
        says,
    );
    let rows = lesson.move_list();
    let skip = rows
        .len()
        .saturating_sub(usize::from(moves.height.saturating_sub(2)));
    let rows: Vec<Line> = rows.into_iter().skip(skip).map(Line::from).collect();
    frame.render_widget(
        Paragraph::new(rows).block(Block::bordered().title(" Moves ")),
        moves,
    );
}
