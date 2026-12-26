//! Perfect play for a king and one queen, rook or pawn against a lone king.
//!
//! [`EndgameTable::build`] works backwards from every checkmate until the result of
//! each position is known ("retrograde analysis"), so [`EndgameTable::probe`] never
//! has to search.
//!
//! ```
//! use chess_core::Position;
//! use chess_core::endgame::{EndgameTable, Outcome};
//!
//! let table = EndgameTable::build();
//! // With the king in front of its pawn, White wins whoever is to move.
//! let won = Position::try_from("4k3/8/4K3/4P3/8/8/8/8 b - - 0 1").unwrap();
//! assert!(matches!(table.probe(&won), Some(Outcome::Win { .. })));
//! // Here Black is stalemated.
//! let draw = Position::try_from("4k3/4P3/4K3/8/8/8/8/8 b - - 0 1").unwrap();
//! assert_eq!(table.probe(&draw), Some(Outcome::Draw));
//! ```

use crate::color::Color;
use crate::piece::PieceKind;
use crate::position::Position;
use crate::square::Square;

/// The result of a position if both sides play perfectly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// `winner` can force checkmate in `plies` half-moves.
    Win {
        /// The side with the extra piece.
        winner: Color,
        /// Half-moves until checkmate, with the best defence.
        plies: u8,
    },
    /// Nobody can win.
    Draw,
}

/// Not won by the stronger side (or not a legal position).
const NOT_WON: u8 = u8::MAX;
const POSITIONS: usize = 2 * 64 * 64 * 64;

/// Half-moves to checkmate for every position of the three endings.
#[derive(Clone, Debug)]
pub struct EndgameTable {
    queen: Vec<u8>,
    rook: Vec<u8>,
    pawn: Vec<u8>,
}

impl EndgameTable {
    /// Solves the three endings. Takes a fraction of a second.
    #[must_use]
    pub fn build() -> EndgameTable {
        let queen = solve(PieceKind::Queen, &[]);
        let rook = solve(PieceKind::Rook, &[]);
        let pawn = solve(PieceKind::Pawn, &[&queen, &rook]);
        EndgameTable { queen, rook, pawn }
    }

    /// The result of `pos`; `None` if it has other pieces than this table knows.
    #[must_use]
    pub fn probe(&self, pos: &Position) -> Option<Outcome> {
        if !pos.castling().is_empty() {
            return None;
        }
        let mut extra = pos
            .board()
            .iter()
            .filter(|(_, piece)| piece.kind != PieceKind::King);
        let Some((square, piece)) = extra.next() else {
            return Some(Outcome::Draw);
        };
        if extra.next().is_some() {
            return None;
        }
        let table = match piece.kind {
            PieceKind::Queen => &self.queen,
            PieceKind::Rook => &self.rook,
            PieceKind::Pawn => &self.pawn,
            // A lone knight or bishop cannot give checkmate.
            _ => return Some(Outcome::Draw),
        };
        // The tables have the extra piece on White's side: otherwise mirror the board.
        let mirror = if piece.color == Color::White { 0 } else { 56 };
        let place = |square: Square| square.index() ^ mirror;
        let state = State {
            strong_to_move: pos.side_to_move() == piece.color,
            king: place(pos.board().find_king(piece.color)?),
            piece: place(square),
            lone: place(pos.board().find_king(piece.color.opposite())?),
        };
        Some(match table.get(state.index()) {
            Some(&plies) if plies != NOT_WON => Outcome::Win {
                winner: piece.color,
                plies,
            },
            _ => Outcome::Draw,
        })
    }
}

/// White has a king and one more piece, Black a lone king. Squares are 0 to 63.
#[derive(Clone, Copy)]
struct State {
    strong_to_move: bool,
    king: usize,
    piece: usize,
    lone: usize,
}

impl State {
    const fn index(self) -> usize {
        (self.strong_to_move as usize) << 18 | self.king << 12 | self.piece << 6 | self.lone
    }

    const fn from_index(index: usize) -> State {
        State {
            strong_to_move: index >> 18 == 1,
            king: index >> 12 & 63,
            piece: index >> 6 & 63,
            lone: index & 63,
        }
    }

    /// Whether the position can occur with this side to move.
    fn is_legal(self, kind: PieceKind) -> bool {
        let apart = self.king != self.piece
            && self.piece != self.lone
            && distance(self.king, self.lone) > 1;
        let on_board = kind != PieceKind::Pawn || (1..7).contains(&(self.piece / 8));
        apart && on_board && !(self.strong_to_move && self.checks(kind, self.lone))
    }

    /// Whether the extra piece attacks `target`, with only its own king in the way.
    fn checks(self, kind: PieceKind, target: usize) -> bool {
        let (files, ranks) = difference(self.piece, target);
        if kind == PieceKind::Pawn {
            return ranks == 1 && files.abs() == 1;
        }
        let straight = files == 0 || ranks == 0;
        let diagonal = files.abs() == ranks.abs() && kind == PieceKind::Queen;
        if self.piece == target || !(straight || diagonal) {
            return false;
        }
        let (king_files, king_ranks) = difference(self.piece, self.king);
        let same_direction = files.signum() == king_files.signum()
            && ranks.signum() == king_ranks.signum()
            && (king_files == 0 || king_ranks == 0 || king_files.abs() == king_ranks.abs());
        let king_is_nearer = distance(self.piece, self.king) < distance(self.piece, target);
        !(same_direction && king_is_nearer)
    }

    /// Lone king to move: half-moves until it is mated if that cannot be avoided,
    /// as far as `solved` tells.
    fn lost_in(self, kind: PieceKind, solved: &[u8]) -> Option<u8> {
        let mut longest = None;
        for lone in neighbours(self.lone) {
            if distance(self.king, lone) <= 1 || self.checks(kind, lone) {
                continue;
            }
            if lone == self.piece {
                return None; // it takes the last piece
            }
            let next = State {
                strong_to_move: true,
                lone,
                ..self
            };
            match solved[next.index()] {
                NOT_WON => return None,
                plies => longest = longest.max(Some(plies + 1)),
            }
        }
        // Without a move it is checkmate or stalemate.
        longest.or_else(|| self.checks(kind, self.lone).then_some(0))
    }

    /// Positions from which the strong side can move to this one.
    fn before_strong_move(self, kind: PieceKind) -> Vec<State> {
        let earlier = State {
            strong_to_move: true,
            ..self
        };
        let mut states: Vec<State> = neighbours(self.king)
            .map(|king| State { king, ..earlier })
            .collect();
        if kind == PieceKind::Pawn {
            let free = |square: usize| square != self.king && square != self.lone;
            if self.piece >= 16 {
                let piece = self.piece - 8;
                states.push(State { piece, ..earlier });
                if self.piece / 8 == 3 && free(piece) {
                    let piece = piece - 8;
                    states.push(State { piece, ..earlier });
                }
            }
        } else {
            for direction in DIRECTIONS {
                let diagonal = direction.0 != 0 && direction.1 != 0;
                if diagonal && kind == PieceKind::Rook {
                    continue;
                }
                let mut square = self.piece;
                while let Some(next) = step(square, direction) {
                    if next == self.king || next == self.lone {
                        break;
                    }
                    states.push(State {
                        piece: next,
                        ..earlier
                    });
                    square = next;
                }
            }
        }
        states.retain(|state| state.is_legal(kind));
        states
    }

    /// Positions from which the lone king can move to this one.
    fn before_lone_move(self, kind: PieceKind) -> impl Iterator<Item = State> {
        neighbours(self.lone)
            .map(move |lone| State {
                strong_to_move: false,
                lone,
                ..self
            })
            .filter(move |state| state.is_legal(kind))
    }
}

/// Fills the table of one ending, shortest mates first. `promoted` holds the tables
/// of the endings a pawn can turn into.
fn solve(kind: PieceKind, promoted: &[&Vec<u8>]) -> Vec<u8> {
    let mut solved = vec![NOT_WON; POSITIONS];
    // waiting[n]: positions known to be won in n half-moves, unless in fewer.
    let mut waiting: Vec<Vec<usize>> = vec![Vec::new(); usize::from(NOT_WON) + 1];
    for index in 0..POSITIONS {
        let state = State::from_index(index);
        if !state.is_legal(kind) {
            continue;
        }
        if !state.strong_to_move {
            if state.lost_in(kind, &solved) == Some(0) {
                waiting[0].push(index);
            }
        } else if state.piece / 8 == 6 && !promoted.is_empty() {
            let piece = state.piece + 8;
            let next = State {
                strong_to_move: false,
                piece,
                ..state
            };
            let best = promoted.iter().map(|table| table[next.index()]).min();
            if let Some(plies) = best
                && plies != NOT_WON
                && piece != state.king
                && piece != state.lone
            {
                waiting[usize::from(plies) + 1].push(index);
            }
        }
    }
    for plies in 0..NOT_WON - 1 {
        for index in std::mem::take(&mut waiting[usize::from(plies)]) {
            if solved[index] != NOT_WON {
                continue;
            }
            solved[index] = plies;
            let state = State::from_index(index);
            if state.strong_to_move {
                for earlier in state.before_lone_move(kind) {
                    if let Some(plies) = earlier.lost_in(kind, &solved) {
                        waiting[usize::from(plies)].push(earlier.index());
                    }
                }
            } else {
                for earlier in state.before_strong_move(kind) {
                    if solved[earlier.index()] == NOT_WON {
                        waiting[usize::from(plies) + 1].push(earlier.index());
                    }
                }
            }
        }
    }
    solved
}

const DIRECTIONS: [(i32, i32); 8] = [
    (1, 0),
    (-1, 0),
    (0, 1),
    (0, -1),
    (1, 1),
    (1, -1),
    (-1, 1),
    (-1, -1),
];

/// The next square in a direction, unless the board ends there.
fn step(square: usize, (files, ranks): (i32, i32)) -> Option<usize> {
    let file = (square % 8).checked_add_signed(files as isize)?;
    let rank = (square / 8).checked_add_signed(ranks as isize)?;
    (file < 8 && rank < 8).then_some(rank * 8 + file)
}

/// The squares a king can go to.
fn neighbours(square: usize) -> impl Iterator<Item = usize> {
    DIRECTIONS
        .into_iter()
        .filter_map(move |direction| step(square, direction))
}

/// Files and ranks from one square to another.
fn difference(from: usize, to: usize) -> (i32, i32) {
    let part = |n: usize| i32::try_from(n).unwrap_or(0);
    (part(to % 8) - part(from % 8), part(to / 8) - part(from / 8))
}

/// King moves from one square to another.
fn distance(a: usize, b: usize) -> i32 {
    let (files, ranks) = difference(a, b);
    files.abs().max(ranks.abs())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Board, Piece};

    fn longest(table: &[u8]) -> Option<u8> {
        table.iter().copied().filter(|&p| p != NOT_WON).max()
    }

    #[test]
    fn longest_mates_are_the_known_ones() {
        // In moves: queen 10, rook 16, pawn 28; the last move is the strong side's,
        // and the longest defences start with the lone king to move.
        let table = EndgameTable::build();
        assert_eq!(longest(&table.queen), Some(20));
        assert_eq!(longest(&table.rook), Some(32));
        assert_eq!(longest(&table.pawn), Some(56));
    }

    /// Every result follows from the results after each move, with the moves taken
    /// from the ordinary move generator.
    #[test]
    fn results_agree_with_the_move_generator() {
        let table = EndgameTable::build();
        let mut checked = 0;
        for kind in [PieceKind::Queen, PieceKind::Rook, PieceKind::Pawn] {
            for index in (0..POSITIONS).step_by(29) {
                let state = State::from_index(index);
                if !state.is_legal(kind) {
                    continue;
                }
                for strong in [Color::White, Color::Black] {
                    check(&table, state, kind, strong);
                    checked += 1;
                }
            }
        }
        assert!(checked > 50_000, "{checked}");
    }

    fn check(table: &EndgameTable, state: State, kind: PieceKind, strong: Color) {
        let mirror = if strong == Color::White { 0 } else { 56 };
        let mut board = Board::empty();
        for (square, color, kind) in [
            (state.king, strong, PieceKind::King),
            (state.piece, strong, kind),
            (state.lone, strong.opposite(), PieceKind::King),
        ] {
            let square = Square::try_from((square ^ mirror) as u8).unwrap();
            board.set(square, Piece::new(color, kind));
        }
        let mover = if state.strong_to_move {
            strong
        } else {
            strong.opposite()
        };
        let letter = if mover == Color::White { 'w' } else { 'b' };
        let ranks: Vec<String> = (0..8)
            .rev()
            .map(|rank| {
                (0..8)
                    .map(|file| {
                        let piece = board.get(Square::new(file, rank).unwrap());
                        piece.map_or('1', Piece::to_fen_char)
                    })
                    .collect()
            })
            .collect();
        let fen = format!("{} {letter} - - 0 1", ranks.join("/"));
        let pos = Position::try_from(fen.as_str()).unwrap_or_else(|e| panic!("{fen}: {e}"));

        let after: Vec<Option<u8>> = pos
            .legal_moves()
            .into_iter()
            .map(|mv| {
                let mut next = pos.clone();
                next.make_move(mv).unwrap();
                match table.probe(&next).unwrap() {
                    Outcome::Win { winner, plies } => {
                        assert_eq!(winner, strong);
                        Some(plies)
                    }
                    Outcome::Draw => None,
                }
            })
            .collect();
        let expected = if state.strong_to_move {
            after.iter().flatten().min().map(|p| p + 1)
        } else if after.is_empty() {
            pos.in_check().then_some(0)
        } else {
            let all: Option<Vec<u8>> = after.into_iter().collect();
            all.and_then(|plies| plies.into_iter().max()).map(|p| p + 1)
        };
        let expected = expected.map_or(Outcome::Draw, |plies| Outcome::Win {
            winner: strong,
            plies,
        });
        assert_eq!(table.probe(&pos), Some(expected), "{fen}");
    }
}
