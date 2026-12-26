//! Tactics puzzles: positions with one winning continuation. The text lives in
//! `data/puzzles.txt` (format described there).

use crate::error::{FenError, ParseError};
use crate::mv::Move;
use crate::position::Position;
use std::fmt;

const PUZZLES: &str = include_str!("../data/puzzles.txt");

/// The tactical ideas the puzzles are picked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Theme {
    /// A piece nobody protects.
    HangingPiece,
    /// One piece attacks two targets.
    Fork,
    /// A piece cannot move without exposing a better one behind it.
    Pin,
    /// Like a pin, but the better piece stands in front.
    Skewer,
    /// Checkmate with the next move.
    MateIn1,
    /// Checkmate in two moves.
    MateIn2,
    /// Checkmate along the back rank.
    BackRankMate,
    /// Only kings and pawns are left.
    PawnEndgame,
    /// Only kings, rooks and pawns are left.
    RookEndgame,
}

impl Theme {
    /// Every theme, in teaching order.
    pub const ALL: [Theme; 9] = [
        Theme::HangingPiece,
        Theme::MateIn1,
        Theme::Fork,
        Theme::Pin,
        Theme::Skewer,
        Theme::BackRankMate,
        Theme::MateIn2,
        Theme::PawnEndgame,
        Theme::RookEndgame,
    ];

    /// Name used in the data file (the Lichess theme key).
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Theme::HangingPiece => "hangingPiece",
            Theme::Fork => "fork",
            Theme::Pin => "pin",
            Theme::Skewer => "skewer",
            Theme::MateIn1 => "mateIn1",
            Theme::MateIn2 => "mateIn2",
            Theme::BackRankMate => "backRankMate",
            Theme::PawnEndgame => "pawnEndgame",
            Theme::RookEndgame => "rookEndgame",
        }
    }

    /// The idea in words a beginner understands.
    #[must_use]
    pub const fn explanation(self) -> &'static str {
        match self {
            Theme::HangingPiece => "a piece is not protected, so you can take it for free",
            Theme::Fork => "one piece attacks two targets at once, and only one can be saved",
            Theme::Pin => "a piece is stuck, because moving it would expose a better one behind it",
            Theme::Skewer => "attack a valuable piece; when it moves away, take the one behind it",
            Theme::MateIn1 => "one move gives checkmate",
            Theme::MateIn2 => "two moves force checkmate; start by looking at every check",
            Theme::BackRankMate => {
                "the king is trapped behind its own pawns, so a rook or queen on its last row mates"
            }
            Theme::PawnEndgame => {
                "only kings and pawns are left: use your king, and get a pawn to the last row"
            }
            Theme::RookEndgame => {
                "only rooks, kings and pawns are left: look for checks and unprotected pieces"
            }
        }
    }
}

impl fmt::Display for Theme {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Theme::HangingPiece => "Hanging piece",
            Theme::Fork => "Fork",
            Theme::Pin => "Pin",
            Theme::Skewer => "Skewer",
            Theme::MateIn1 => "Mate in 1",
            Theme::MateIn2 => "Mate in 2",
            Theme::BackRankMate => "Back-rank mate",
            Theme::PawnEndgame => "Pawn endgame",
            Theme::RookEndgame => "Rook endgame",
        })
    }
}

impl TryFrom<&str> for Theme {
    type Error = PuzzleErrorKind;

    fn try_from(key: &str) -> Result<Theme, PuzzleErrorKind> {
        Theme::ALL
            .into_iter()
            .find(|t| t.key() == key)
            .ok_or_else(|| PuzzleErrorKind::BadTheme(key.to_string()))
    }
}

/// One puzzle. The solver plays the side that is *not* to move in `start`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Puzzle {
    /// Lichess id; the puzzle is at `lichess.org/training/<id>`.
    pub id: String,
    /// Difficulty on the Lichess puzzle scale.
    pub rating: u32,
    /// The ideas it trains, at least one.
    pub themes: Vec<Theme>,
    /// FEN of the position before the opponent's mistake.
    pub start: String,
    /// The opponent's mistake, then the solution, ending with a solver's move.
    pub moves: Vec<Move>,
}

/// A mistake in the puzzle text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PuzzleError {
    /// Line number in the text, from 1.
    pub line: usize,
    /// What is wrong there.
    pub kind: PuzzleErrorKind,
}

/// The kinds of mistake [`parse`] reports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PuzzleErrorKind {
    /// Not `id;rating;themes;fen;moves`.
    BadFields,
    /// A rating that is not a number.
    BadRating(String),
    /// An unknown theme.
    BadTheme(String),
    /// An invalid start position.
    BadFen(FenError),
    /// A malformed move.
    BadMove(ParseError),
    /// A move that is not legal in the position reached.
    IllegalMove(Move),
    /// The moves do not end with a move by the solver.
    BadLength,
}

impl fmt::Display for PuzzleErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PuzzleErrorKind::BadFields => write!(f, "expected id;rating;themes;fen;moves"),
            PuzzleErrorKind::BadRating(s) => write!(f, "{s:?} is not a rating"),
            PuzzleErrorKind::BadTheme(s) => write!(f, "unknown theme {s:?}"),
            PuzzleErrorKind::BadFen(e) => e.fmt(f),
            PuzzleErrorKind::BadMove(e) => e.fmt(f),
            PuzzleErrorKind::IllegalMove(mv) => write!(f, "{mv} is not a legal move here"),
            PuzzleErrorKind::BadLength => write!(f, "the last move must be the solver's"),
        }
    }
}

impl fmt::Display for PuzzleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "puzzles, line {}: {}", self.line, self.kind)
    }
}

impl std::error::Error for PuzzleError {}

/// The built-in puzzles.
///
/// # Errors
/// [`PuzzleError`] if the built-in text is malformed (the tests rule this out).
pub fn puzzles() -> Result<Vec<Puzzle>, PuzzleError> {
    parse(PUZZLES)
}

/// Parses puzzle text, checking that every solution can be played.
///
/// # Errors
/// [`PuzzleError`] with the line number of the first mistake.
pub fn parse(text: &str) -> Result<Vec<Puzzle>, PuzzleError> {
    text.lines()
        .enumerate()
        .filter(|(_, row)| !row.is_empty() && !row.starts_with('#'))
        .map(|(i, row)| parse_row(row).map_err(|kind| PuzzleError { line: i + 1, kind }))
        .collect()
}

fn parse_row(row: &str) -> Result<Puzzle, PuzzleErrorKind> {
    let fields: Vec<&str> = row.split(';').collect();
    let [id, rating, themes, start, moves] = fields[..] else {
        return Err(PuzzleErrorKind::BadFields);
    };
    let rating = rating
        .parse()
        .map_err(|_| PuzzleErrorKind::BadRating(rating.to_string()))?;
    let themes = themes
        .split(',')
        .map(Theme::try_from)
        .collect::<Result<_, _>>()?;
    let moves: Vec<Move> = moves
        .split(' ')
        .map(|s| Move::try_from(s).map_err(PuzzleErrorKind::BadMove))
        .collect::<Result<_, _>>()?;
    if moves.len() % 2 == 1 {
        return Err(PuzzleErrorKind::BadLength);
    }
    let mut position = Position::try_from(start).map_err(PuzzleErrorKind::BadFen)?;
    for &mv in &moves {
        position
            .make_move(mv)
            .map_err(|_| PuzzleErrorKind::IllegalMove(mv))?;
    }
    Ok(Puzzle {
        id: id.to_string(),
        rating,
        themes,
        start: start.to_string(),
        moves,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const MATE: &str = "6k1/5ppp/8/8/8/8/r7/3R2K1 b - - 0 1";

    #[test]
    fn parses_a_puzzle_and_skips_comments() {
        let text = format!("# note\n\nab1;750;mateIn1,backRankMate;{MATE};a2a3 d1d8\n");
        let puzzles = parse(&text).unwrap();
        assert_eq!(puzzles.len(), 1);
        assert_eq!((puzzles[0].id.as_str(), puzzles[0].rating), ("ab1", 750));
        assert_eq!(puzzles[0].themes, [Theme::MateIn1, Theme::BackRankMate]);
        assert_eq!(puzzles[0].moves.len(), 2);
    }

    #[test]
    fn reports_mistakes_with_line_numbers() {
        let kind = |rating: &str, theme: &str, fen: &str, moves: &str| {
            let error = parse(&format!("#\nx;{rating};{theme};{fen};{moves}")).unwrap_err();
            assert_eq!(error.line, 2);
            error.kind
        };
        assert_eq!(
            kind("hard", "pin", MATE, "a2a3 d1d8"),
            PuzzleErrorKind::BadRating("hard".into())
        );
        assert_eq!(
            kind("1", "luck", MATE, "a2a3 d1d8"),
            PuzzleErrorKind::BadTheme("luck".into())
        );
        assert!(matches!(
            kind("1", "pin", "nonsense", "a2a3 d1d8"),
            PuzzleErrorKind::BadFen(_)
        ));
        assert!(matches!(
            kind("1", "pin", MATE, "a2a3 oops"),
            PuzzleErrorKind::BadMove(_)
        ));
        assert_eq!(
            kind("1", "pin", MATE, "a2a3 d1e8"),
            PuzzleErrorKind::IllegalMove("d1e8".try_into().unwrap())
        );
        assert_eq!(kind("1", "pin", MATE, "a2a3"), PuzzleErrorKind::BadLength);
        assert_eq!(
            parse("only;two").unwrap_err().kind,
            PuzzleErrorKind::BadFields
        );
    }

    #[test]
    fn theme_keys_round_trip() {
        for theme in Theme::ALL {
            assert_eq!(Theme::try_from(theme.key()), Ok(theme));
        }
    }
}
