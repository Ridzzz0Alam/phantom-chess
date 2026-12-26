//! Puzzles made from the player's own mistakes, kept in a small text file:
//!
//! ```text
//! phantom-chess mistakes 1
//! my-0f3a...;<FEN>;e7e5 g1f3;d1h5;b1c3 f1c4;From your game of 2026.12.20: ...
//! end 1
//! ```
//!
//! After the id: the position one move earlier, the opponent's move and the best
//! answer, the move played in the game, other good answers, and the explanation.
//! No player names are stored. [`ProgressFile`] keeps a file that cannot be understood.

use crate::progress_file::{Progress, ProgressFile};
use crate::puzzle_log::OWN_PREFIX;
use chess_core::puzzle::Puzzle;
use chess_core::{Move, Position};
use std::collections::BTreeMap;
use std::fmt::Write as _;

const HEADER: &str = "phantom-chess mistakes 1";

/// A position from the player's own game where they went wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnPuzzle {
    /// Unique and always the same for this mistake.
    pub id: String,
    /// FEN before the opponent's move.
    pub start: String,
    /// The opponent's move that leads to the position to solve.
    pub opponent: Move,
    /// The strongest answer.
    pub best: Move,
    /// What the player did in the game.
    pub played: Move,
    /// Other answers that count as solved.
    pub accepted: Vec<Move>,
    /// Why the move played was a mistake.
    pub note: String,
}

impl OwnPuzzle {
    /// Puts a puzzle together; `None` if the moves do not fit the position.
    pub fn new(
        start: &Position,
        opponent: Move,
        (best, played): (Move, Move),
        accepted: Vec<Move>,
        note: &str,
    ) -> Option<OwnPuzzle> {
        let start = start.to_fen();
        // The clocks do not matter: the same mistake in two games is one puzzle.
        let board: Vec<&str> = start.split(' ').take(4).collect();
        let id = fnv1a(&format!("{} {opponent} {played}", board.join(" ")));
        let puzzle = OwnPuzzle {
            id: format!("{OWN_PREFIX}{id:016x}"),
            start,
            opponent,
            best,
            played,
            accepted,
            // The file has one puzzle per line, with ';' between the fields.
            note: note.replace(';', ",").replace(['\r', '\n'], " "),
        };
        puzzle.playable().then_some(puzzle)
    }

    /// The puzzle in the form the trainer uses.
    pub fn puzzle(&self) -> Puzzle {
        Puzzle {
            id: self.id.clone(),
            rating: 0,
            themes: Vec::new(),
            start: self.start.clone(),
            moves: vec![self.opponent, self.best],
        }
    }

    fn playable(&self) -> bool {
        let Ok(mut position) = Position::try_from(self.start.as_str()) else {
            return false;
        };
        position.make_move(self.opponent).is_ok()
            && [self.best, self.played]
                .iter()
                .chain(&self.accepted)
                .all(|&mv| position.check_move(mv).is_ok())
    }
}

/// A hash that, unlike the standard library's, never changes between versions.
fn fnv1a(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// All puzzles from the player's games, by id.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OwnPuzzles {
    puzzles: BTreeMap<String, OwnPuzzle>,
}

/// [`OwnPuzzles`] together with the file they are kept in.
pub type OwnFile = ProgressFile<OwnPuzzles>;

impl OwnPuzzles {
    /// The puzzle with this id.
    pub fn get(&self, id: &str) -> Option<&OwnPuzzle> {
        self.puzzles.get(id)
    }

    /// All of them, in no particular order.
    pub fn iter(&self) -> impl Iterator<Item = &OwnPuzzle> {
        self.puzzles.values()
    }

    /// Adds a puzzle; false if it was there already.
    pub fn add(&mut self, puzzle: OwnPuzzle) -> bool {
        let is_new = !self.puzzles.contains_key(&puzzle.id);
        if is_new {
            self.puzzles.insert(puzzle.id.clone(), puzzle);
        }
        is_new
    }
}

impl Progress for OwnPuzzles {
    const WHAT: &str = "game puzzle";

    fn to_text(&self) -> String {
        let mut text = format!("{HEADER}\n");
        for p in self.puzzles.values() {
            let accepted: Vec<String> = p.accepted.iter().map(Move::to_string).collect();
            let _ = writeln!(
                text,
                "{};{};{} {};{};{};{}",
                p.id,
                p.start,
                p.opponent,
                p.best,
                p.played,
                accepted.join(" "),
                p.note
            );
        }
        let _ = writeln!(text, "end {}", self.puzzles.len());
        text
    }

    fn parse(text: &str) -> Result<OwnPuzzles, usize> {
        let rows: Vec<&str> = text.lines().collect();
        if rows.first() != Some(&HEADER) {
            return Err(1);
        }
        let mut found = OwnPuzzles::default();
        for (i, row) in rows.iter().enumerate().skip(1) {
            if let Some(count) = row.strip_prefix("end ") {
                let complete = count.parse() == Ok(found.puzzles.len()) && i + 1 == rows.len();
                return if complete { Ok(found) } else { Err(i + 1) };
            }
            if !found.add(parse_row(row).ok_or(i + 1)?) {
                return Err(i + 1); // the same puzzle twice
            }
        }
        Err(rows.len() + 1) // no `end`: the file was cut off
    }
}

fn parse_row(row: &str) -> Option<OwnPuzzle> {
    let fields: Vec<&str> = row.split(';').collect();
    let [id, start, moves, played, accepted, note] = fields[..] else {
        return None;
    };
    let mv = |text: &str| Move::try_from(text).ok();
    let (opponent, best) = moves.split_once(' ')?;
    let puzzle = OwnPuzzle {
        id: id.to_string(),
        start: start.to_string(),
        opponent: mv(opponent)?,
        best: mv(best)?,
        played: mv(played)?,
        accepted: accepted.split_whitespace().map(mv).collect::<Option<_>>()?,
        note: note.to_string(),
    };
    (id.starts_with(OWN_PREFIX) && puzzle.playable()).then_some(puzzle)
}

#[cfg(test)]
#[path = "own_puzzles_tests.rs"]
mod tests;
