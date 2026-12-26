//! Reads PGN, the text format chess sites export games in. Comments (such as clock
//! times), variations and annotations are skipped.
//!
//! [`parse`] only splits the text into games; [`PgnGame::replay`] checks the moves.
//! So one bad game does not spoil the file, and a file with thousands loads quickly.
//!
//! ```
//! let games = chess_core::pgn::parse("[White \"Ann\"]\n\n1. e4 {[%clk 0:10:00]} e5 1-0").unwrap();
//! assert_eq!(games[0].tag("White"), Some("Ann"));
//! assert_eq!(games[0].replay().unwrap().moves.len(), 2);
//! ```

use crate::error::FenError;
use crate::mv::Move;
use crate::piece::PieceKind;
use crate::position::Position;
use std::fmt;

/// One game as written in the file; the moves are not checked yet.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PgnGame {
    tags: Vec<(String, String)>,
    sans: Vec<String>,
    /// `"1-0"`, `"0-1"`, `"1/2-1/2"`, or `"*"` if unknown.
    pub result: String,
}

/// A game played through: one more position than moves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replay {
    /// The position before each move, then the final one.
    pub positions: Vec<Position>,
    /// The moves.
    pub moves: Vec<Move>,
}

/// Why a file or game cannot be used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PgnError {
    /// A `{` without `}`, on this line of the text (from 1).
    UnclosedComment(usize),
    /// Another kind of chess, e.g. Chess960.
    Variant(String),
    /// An invalid start position.
    BadFen(FenError),
    /// A move that is not legal in the position reached, with its number, e.g. `"12..."`.
    BadMove {
        /// The move number.
        number: String,
        /// The move as written.
        san: String,
    },
}

impl fmt::Display for PgnError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PgnError::UnclosedComment(line) => write!(f, "line {line}: a comment never ends"),
            PgnError::Variant(v) => write!(f, "this is not normal chess but {v}"),
            PgnError::BadFen(e) => write!(f, "the start position is invalid: {e}"),
            PgnError::BadMove { number, san } => write!(f, "{number} {san} is not a legal move"),
        }
    }
}

impl std::error::Error for PgnError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            PgnError::BadFen(e) => Some(e),
            _ => None,
        }
    }
}

/// Splits PGN text into games.
///
/// # Errors
/// [`PgnError::UnclosedComment`], as nobody can tell where such a game ends.
pub fn parse(text: &str) -> Result<Vec<PgnGame>, PgnError> {
    let mut games = Vec::new();
    let mut game = PgnGame::default();
    let mut depth = 0usize; // inside this many variations
    let mut rest = text.trim_start_matches('\u{feff}');
    let line_of = |rest: &str| text[..text.len() - rest.len()].matches('\n').count() + 1;
    let mut line_start = true;
    while let Some(c) = rest.chars().next() {
        let end_of_line = rest.find('\n').unwrap_or(rest.len());
        let was_line_start = std::mem::replace(&mut line_start, c == '\n');
        rest = match c {
            '%' if was_line_start => &rest[end_of_line..],
            ';' => &rest[end_of_line..],
            '{' => match rest.find('}') {
                Some(end) => &rest[end + 1..],
                None => return Err(PgnError::UnclosedComment(line_of(rest))),
            },
            '(' => {
                depth += 1;
                &rest[1..]
            }
            ')' => {
                depth = depth.saturating_sub(1);
                &rest[1..]
            }
            '[' if was_line_start => {
                // Tags after moves: the last game had no result at its end.
                if !game.sans.is_empty() {
                    finish(&mut game, &mut games, "*");
                }
                depth = 0;
                game.tags.extend(parse_tag(&rest[..end_of_line]));
                &rest[end_of_line..]
            }
            _ if c.is_whitespace() || "[]}".contains(c) => &rest[c.len_utf8()..],
            _ => {
                let end = rest
                    .find(|c: char| c.is_whitespace() || "{}();[]".contains(c))
                    .unwrap_or(rest.len());
                let (word, tail) = rest.split_at(end);
                if depth == 0 {
                    if matches!(word, "1-0" | "0-1" | "1/2-1/2" | "*") {
                        finish(&mut game, &mut games, word);
                    } else {
                        game.sans.extend(san_in(word));
                    }
                }
                tail
            }
        };
    }
    if game != PgnGame::default() {
        finish(&mut game, &mut games, "*");
    }
    Ok(games)
}

fn finish(game: &mut PgnGame, games: &mut Vec<PgnGame>, result: &str) {
    let mut done = std::mem::take(game);
    done.result = result.to_string();
    games.push(done);
}

/// `[Name "value"]`, where `\"` and `\\` stand for a quote and a backslash.
fn parse_tag(line: &str) -> Option<(String, String)> {
    let (name, value) = line.strip_prefix('[')?.split_once('"')?;
    let mut text = String::new();
    let mut chars = value.chars();
    loop {
        match chars.next()? {
            '"' => return Some((name.trim().to_string(), text)),
            '\\' => text.push(chars.next()?),
            c => text.push(c),
        }
    }
}

/// The move in a word such as `12.Nf3`; `None` for a bare number or annotation.
fn san_in(word: &str) -> Option<String> {
    let after_number = word.trim_start_matches(|c: char| c.is_ascii_digit());
    let word = if after_number.is_empty() || after_number.starts_with('.') {
        after_number.trim_start_matches('.')
    } else {
        word // "0-0" also starts with a digit
    };
    if word.is_empty() || word.starts_with(['$', '!', '?']) || word == "e.p." {
        return None;
    }
    Some(if word.starts_with("0-0") {
        word.replace('0', "O")
    } else {
        word.to_string()
    })
}

impl PgnGame {
    /// Whether any moves are written down.
    #[must_use]
    pub fn has_moves(&self) -> bool {
        !self.sans.is_empty()
    }

    /// The value of a tag such as `"White"`.
    #[must_use]
    pub fn tag(&self, name: &str) -> Option<&str> {
        let found = self.tags.iter().find(|(n, _)| n == name);
        found.map(|(_, value)| value.as_str())
    }

    /// Plays the game through.
    ///
    /// # Errors
    /// [`PgnError`] for the first thing that is wrong.
    pub fn replay(&self) -> Result<Replay, PgnError> {
        let variant = self.tag("Variant").unwrap_or("Standard");
        let normal = ["standard", "chess", "from position"];
        if !normal.contains(&variant.to_lowercase().as_str()) {
            return Err(PgnError::Variant(variant.to_string()));
        }
        let mut position = match self.tag("FEN") {
            Some(fen) => Position::try_from(fen).map_err(PgnError::BadFen)?,
            None => Position::startpos(),
        };
        let mut positions = vec![position.clone()];
        let mut moves = Vec::with_capacity(self.sans.len());
        for san in &self.sans {
            let bad_move = || PgnError::BadMove {
                number: position.move_number(),
                san: san.clone(),
            };
            let mv = position
                .parse_san(san)
                .ok()
                .or_else(|| parse_loosely(&position, san))
                .ok_or_else(bad_move)?;
            let mut next = position.clone();
            next.make_move(mv).map_err(|_| bad_move())?;
            position = next;
            positions.push(position.clone());
            moves.push(mv);
        }
        Ok(Replay { positions, moves })
    }
}

impl Position {
    /// The number of the move to be played now: `"12."` for White, `"12..."` for Black.
    #[must_use]
    pub fn move_number(&self) -> String {
        let dots = match self.side_to_move() {
            crate::Color::White => ".",
            crate::Color::Black => "...",
        };
        format!("{}{dots}", self.fullmove_number())
    }
}

/// Understands notation that is not quite standard, such as `Ngf3` where `Nf3` is
/// enough, `ed5` or `e8Q`, if only one legal move fits.
fn parse_loosely(position: &Position, san: &str) -> Option<Move> {
    let plain: Vec<char> = san.chars().filter(|c| !"x+#=!?-:".contains(*c)).collect();
    let (kind, rest) = match plain.split_first()? {
        (c, rest) if "KQRBN".contains(*c) => (PieceKind::try_from(*c).ok()?, rest),
        _ => (PieceKind::Pawn, &plain[..]),
    };
    let (promotion, rest) = match rest.split_last()? {
        (c, rest) if "QRBN".contains(*c) => (Some(PieceKind::try_from(*c).ok()?), rest),
        _ => (None, rest),
    };
    let (origin, to) = rest.split_at(rest.len().checked_sub(2)?);
    let to: String = to.iter().collect();
    let mut fitting = position.legal_moves().into_iter().filter(|mv| {
        let from = mv.from.to_string();
        mv.to.to_string() == to
            && mv.promotion == promotion
            && position.piece_at(mv.from).is_some_and(|p| p.kind == kind)
            && origin.iter().all(|c| from.contains(*c))
    });
    let mv = fitting.next()?;
    fitting.next().is_none().then_some(mv)
}
