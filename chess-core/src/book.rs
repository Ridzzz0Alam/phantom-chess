//! The opening book for Learn mode: named openings, each with a few lines of
//! explained moves. The text lives in `data/openings.txt` (format described there).

use crate::color::Color;
use crate::mv::Move;
use crate::position::Position;
use std::fmt;

const OPENINGS: &str = include_str!("../data/openings.txt");

/// An opening seen from the side the learner plays.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opening {
    /// Name, e.g. `"Italian Game"`.
    pub name: String,
    /// The side the learner plays.
    pub side: Color,
    /// Share of games between players under 1000 that reach it, e.g. `"4.4%"`.
    pub seen: String,
    /// The plan in a sentence or two.
    pub idea: String,
    /// The lines to learn, one per common reply by the opponent.
    pub lines: Vec<Line>,
}

/// One sequence of moves from the start position.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// What makes this line different, e.g. `"3...Bc5, the Giuoco Piano"`.
    pub title: String,
    /// How likely opponents are to choose it, relative to the opening's other lines.
    pub weight: u32,
    /// The moves, White's first.
    pub steps: Vec<Step>,
}

/// One explained move.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    /// The move itself.
    pub mv: Move,
    /// The move in standard notation, e.g. `"Nf3"`.
    pub san: String,
    /// Why it is played (may be empty for the opponent's moves).
    pub comment: String,
}

/// A mistake in the opening book text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BookError {
    /// Line number in the text, from 1.
    pub line: usize,
    /// What is wrong there.
    pub kind: BookErrorKind,
}

/// The kinds of mistake [`parse`] reports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BookErrorKind {
    /// Text before the first `[Opening]`, or moves before the first `line`.
    Misplaced,
    /// A `side` that is not `white` or `black`.
    BadSide(String),
    /// A `line` header without a number and a title.
    BadHeader(String),
    /// A move that is not legal in the position reached.
    BadMove(String),
    /// A `{` without `}`, or a comment that follows no move.
    BadComment,
}

impl fmt::Display for BookError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "opening book, line {}: ", self.line)?;
        match &self.kind {
            BookErrorKind::Misplaced => write!(f, "text outside an opening or line"),
            BookErrorKind::BadSide(s) => write!(f, "side must be white or black, not {s:?}"),
            BookErrorKind::BadHeader(s) => write!(f, "expected \"line <number> = <title>\": {s:?}"),
            BookErrorKind::BadMove(s) => write!(f, "{s:?} is not a legal move here"),
            BookErrorKind::BadComment => write!(f, "misplaced or unclosed comment"),
        }
    }
}

impl std::error::Error for BookError {}

/// The built-in openings.
///
/// # Errors
/// [`BookError`] if the built-in text is malformed (the tests rule this out).
pub fn openings() -> Result<Vec<Opening>, BookError> {
    parse(OPENINGS)
}

/// Parses opening book text.
///
/// # Errors
/// [`BookError`] with the line number of the first mistake.
pub fn parse(text: &str) -> Result<Vec<Opening>, BookError> {
    let mut book: Vec<Opening> = Vec::new();
    let mut position = Position::startpos();
    for (i, raw) in text.lines().enumerate() {
        let row = raw.trim();
        let fail = |kind| BookError { line: i + 1, kind };
        if row.is_empty() || row.starts_with('#') {
            continue;
        }
        if let Some(name) = row.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
            book.push(Opening {
                name: name.to_string(),
                side: Color::White,
                seen: String::new(),
                idea: String::new(),
                lines: Vec::new(),
            });
            continue;
        }
        let opening = book
            .last_mut()
            .ok_or_else(|| fail(BookErrorKind::Misplaced))?;
        match row.split_once(" = ") {
            Some(("side", "white")) => opening.side = Color::White,
            Some(("side", "black")) => opening.side = Color::Black,
            Some(("side", other)) => return Err(fail(BookErrorKind::BadSide(other.into()))),
            Some(("seen", seen)) => opening.seen = seen.to_string(),
            Some(("idea", idea)) => opening.idea = idea.to_string(),
            _ if row.starts_with("line ") => {
                let (weight, title) = row
                    .strip_prefix("line ")
                    .and_then(|r| r.split_once(" = "))
                    .and_then(|(n, title)| Some((n.parse().ok()?, title.to_string())))
                    .ok_or_else(|| fail(BookErrorKind::BadHeader(row.into())))?;
                opening.lines.push(Line {
                    title,
                    weight,
                    steps: Vec::new(),
                });
                position = Position::startpos();
            }
            _ => {
                let (line, earlier) = opening
                    .lines
                    .split_last_mut()
                    .ok_or_else(|| fail(BookErrorKind::Misplaced))?;
                parse_moves(row, &mut position, line, earlier).map_err(fail)?;
            }
        }
    }
    Ok(book)
}

/// Appends the moves in `row` to `line`, playing them on `position`.
fn parse_moves(
    row: &str,
    position: &mut Position,
    line: &mut Line,
    earlier: &[Line],
) -> Result<(), BookErrorKind> {
    let mut rest = row;
    while !rest.is_empty() {
        if let Some(comment) = rest.strip_prefix('{') {
            let (comment, tail) = comment.split_once('}').ok_or(BookErrorKind::BadComment)?;
            let step = line.steps.last_mut().ok_or(BookErrorKind::BadComment)?;
            step.comment = comment.trim().to_string();
            rest = tail.trim_start();
            continue;
        }
        let end = rest.find([' ', '{']).unwrap_or(rest.len());
        let (word, tail) = rest.split_at(end);
        let bad_move = || BookErrorKind::BadMove(word.to_string());
        let mv = position.parse_san(word).map_err(|_| bad_move())?;
        let san = position.to_san(mv).ok_or_else(bad_move)?;
        position.make_move(mv).map_err(|_| bad_move())?;
        let comment = inherited_comment(line, mv, earlier);
        line.steps.push(Step { mv, san, comment });
        rest = tail.trim_start();
    }
    Ok(())
}

/// The comment an earlier line gives `mv` after exactly the same moves.
fn inherited_comment(line: &Line, mv: Move, earlier: &[Line]) -> String {
    let ply = line.steps.len();
    let same_start = |other: &&Line| {
        other.steps.len() > ply
            && other.steps[ply].mv == mv
            && other
                .steps
                .iter()
                .zip(&line.steps)
                .all(|(a, b)| a.mv == b.mv)
    };
    earlier
        .iter()
        .find(same_start)
        .map(|other| other.steps[ply].comment.clone())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_moves_comments_and_inherited_comments() {
        let text = "[Test]\nside = black\nseen = 5%\nidea = Win.\n\
                    line 3 = One\ne4 {Centre.} e5\nNf3 {Attack.}\n\
                    line 1 = Two\ne4 e5 Nc3\n";
        let book = parse(text).unwrap();
        assert_eq!(book.len(), 1);
        assert_eq!((book[0].side, book[0].seen.as_str()), (Color::Black, "5%"));
        let [one, two] = &book[0].lines[..] else {
            panic!("expected two lines")
        };
        assert_eq!((one.weight, one.title.as_str()), (3, "One"));
        assert_eq!(one.steps[2].san, "Nf3");
        assert_eq!(one.steps[2].comment, "Attack.");
        assert_eq!(two.steps[0].comment, "Centre.");
        assert_eq!(two.steps[2].comment, "");
    }

    #[test]
    fn reports_mistakes_with_line_numbers() {
        let kind = |text: &str| parse(text).map_err(|e| (e.line, e.kind)).unwrap_err();
        assert_eq!(kind("e4"), (1, BookErrorKind::Misplaced));
        assert_eq!(kind("[A]\ne4"), (2, BookErrorKind::Misplaced));
        assert_eq!(
            kind("[A]\nside = red"),
            (2, BookErrorKind::BadSide("red".into()))
        );
        assert_eq!(
            kind("[A]\nline x = T"),
            (2, BookErrorKind::BadHeader("line x = T".into()))
        );
        assert_eq!(
            kind("[A]\nline 1 = T\ne4 e4"),
            (3, BookErrorKind::BadMove("e4".into()))
        );
        assert_eq!(
            kind("[A]\nline 1 = T\ne4 {oops"),
            (3, BookErrorKind::BadComment)
        );
    }
}
