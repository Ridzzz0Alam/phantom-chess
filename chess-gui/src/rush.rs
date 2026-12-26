//! Puzzle Rush: as many puzzles as possible before the time is up. They get harder,
//! and the third miss ends the run. Slint-free; the caller passes the time in.

use crate::controller::{Controller, SquareView};
use crate::games::explain::san;
use crate::rush_log::RushFile;
use chess_core::puzzle::Puzzle;
use chess_core::{AnyGame, Color, Move, PieceKind, Square};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Misses that end a run.
pub const STRIKES: usize = 3;
/// Name in the results file, and the time.
const MODES: [(&str, Duration); 2] = [
    ("3min", Duration::from_secs(180)),
    ("5min", Duration::from_secs(300)),
];
const EASIEST: u32 = 400;
const HARDEST: u32 = 1200;
/// How much harder the puzzles get with each one solved.
const STEP: u32 = 25;
/// The next puzzle is drawn from this many of about the right difficulty.
const CHOICES: usize = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Ready,
    Running { mode: usize, end: Instant },
    Over,
}

/// State of Puzzle Rush.
#[derive(Debug)]
pub struct Rush {
    pool: Vec<Puzzle>,
    /// Puzzles not shown in this run yet.
    fresh: Vec<usize>,
    current: usize,
    phase: Phase,
    board: Controller,
    score: u32,
    /// Puzzles missed in this run.
    misses: Vec<usize>,
    message: String,
    /// A problem with the results file, shown until it is resolved.
    warning: String,
    file: RushFile,
    rng: u64,
    /// Moves shown before this puzzle, so that move numbers only grow.
    shown_before: usize,
}

impl Rush {
    /// Loads the best scores from `path`. `None` if `pool` is empty.
    pub fn new(pool: Vec<Puzzle>, path: PathBuf, now: u64, seed: u64) -> Option<Rush> {
        if pool.is_empty() {
            return None;
        }
        let (file, warning) = RushFile::open(path, now);
        Some(Rush {
            pool,
            fresh: Vec::new(),
            current: 0,
            phase: Phase::Ready,
            board: Controller::default(),
            score: 0,
            misses: Vec::new(),
            message: "Solve as many puzzles as you can. They start easy and get harder. \
                      Three misses, and the run is over. Ready?"
                .into(),
            warning: warning.unwrap_or_default(),
            file,
            rng: seed | 1, // xorshift needs a non-zero state
            shown_before: 0,
        })
    }

    /// The board as the view draws it.
    pub fn squares(&self) -> Vec<SquareView> {
        self.board.squares()
    }

    /// The latest move and a number that grows with every move shown.
    pub fn last_move(&self) -> Option<(Move, usize)> {
        let (mv, count) = self.board.last_move()?;
        Some((mv, self.shown_before + count))
    }

    /// Whether a promotion piece is being chosen.
    pub fn promotion_pending(&self) -> bool {
        self.board.promotion_pending()
    }

    /// Whether the clock is running.
    pub fn running(&self) -> bool {
        matches!(self.phase, Phase::Running { .. })
    }

    /// Feedback on the latest action.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// A problem with the results file, or empty.
    pub fn warning(&self) -> &str {
        &self.warning
    }

    /// Puzzles solved in this run.
    pub fn score(&self) -> u32 {
        self.score
    }

    /// Misses in this run.
    pub fn strikes(&self) -> usize {
        self.misses.len()
    }

    /// Ids of the puzzles missed in this run.
    pub fn missed(&self) -> Vec<String> {
        let id = |&i: &usize| self.pool[i].id.clone();
        self.misses.iter().map(id).collect()
    }

    /// The best score of a mode (0: 3 minutes, 1: 5 minutes).
    pub fn best(&self, mode: usize) -> u32 {
        MODES.get(mode).map_or(0, |m| self.file.log.best(m.0))
    }

    /// The side the player has.
    pub fn solver(&self) -> Color {
        let game = self.board.game();
        let turn = game.map(|g| g.position().side_to_move());
        turn.unwrap_or(Color::White)
    }

    /// Time left, such as `2:05`; rounded up, so `0:00` really is the end.
    pub fn clock(&self, now: Instant) -> String {
        let Phase::Running { end, .. } = self.phase else {
            return "–".into();
        };
        let left = end.saturating_duration_since(now);
        let seconds = left.as_millis().div_ceil(1000);
        format!("{}:{:02}", seconds / 60, seconds % 60)
    }

    /// Starts a run.
    pub fn start(&mut self, mode: usize, now: Instant) {
        let Some(&(_, time)) = MODES.get(mode) else {
            return;
        };
        self.phase = Phase::Running {
            mode,
            end: now + time,
        };
        self.score = 0;
        self.misses.clear();
        self.fresh = (0..self.pool.len()).collect();
        self.message = "Go! Find the best move.".into();
        self.next_puzzle();
    }

    /// Ends the run when the time is up; true if it just did.
    pub fn tick(&mut self, now: Instant) -> bool {
        match self.phase {
            Phase::Running { end, .. } if now >= end => {
                self.finish("Time is up!");
                true
            }
            _ => false,
        }
    }

    /// Ends the run early.
    pub fn give_up(&mut self) {
        self.finish("You stopped.");
    }

    /// A click on the board: selects a piece or tries a move.
    pub fn click(&mut self, square: Square, now: Instant) {
        self.tick(now);
        if self.running() {
            let before = self.ply();
            self.board.click(square);
            self.check_move(before);
        }
    }

    /// Finishes a promotion, or abandons it with `None`.
    pub fn promote(&mut self, kind: Option<PieceKind>, now: Instant) {
        self.tick(now);
        if self.running() {
            let before = self.ply();
            match kind {
                Some(kind) => self.board.promote(kind),
                None => self.board.cancel_promotion(),
            }
            self.check_move(before);
        }
    }

    /// Judges the move just made on the board, if there is one.
    fn check_move(&mut self, before: usize) {
        if self.ply() == before {
            return;
        }
        let expected = self.pool[self.current].moves[before];
        let right = self.board.last_move().is_some_and(|(mv, _)| mv == expected);
        // Some puzzles have several checkmates; every one is a solution.
        let result = self.board.game().and_then(AnyGame::result);
        let mates = result.is_some_and(|r| r.winner().is_some());
        if !right && !mates {
            self.board.undo();
            let position = self.board.game().map(|g| g.position().clone());
            let answer = position.map_or_else(String::new, |p| san(&p, expected));
            self.misses.push(self.current);
            self.message = format!("Missed. {answer} was the move.");
            if self.misses.len() >= STRIKES {
                let reason = format!("{} That was the third miss.", self.message);
                return self.finish(&reason);
            }
            return self.next_puzzle();
        }
        if !mates && let Some(&reply) = self.pool[self.current].moves.get(before + 1) {
            self.board.play(reply);
            self.message = "Correct! One more move.".into();
            return;
        }
        self.score += 1;
        self.message = "Correct!".into();
        self.next_puzzle();
    }

    /// Shows an unused puzzle of the difficulty the player has reached.
    fn next_puzzle(&mut self) {
        let wanted = (EASIEST + STEP * self.score).min(HARDEST);
        let distance = |&i: &usize| self.pool[i].rating.abs_diff(wanted);
        self.fresh.sort_by_key(distance);
        if self.fresh.is_empty() {
            return self.finish("You solved every puzzle there is!");
        }
        let choices = self.fresh.len().min(CHOICES) as u64;
        let roll = (self.random() % choices) as usize;
        self.current = self.fresh.swap_remove(roll);

        self.shown_before += self.ply();
        let puzzle = &self.pool[self.current];
        // The built-in puzzles are all valid (checked when they are parsed).
        let game = AnyGame::from_fen(&puzzle.start).unwrap_or_default();
        self.board = Controller::with_game(game);
        self.board.play(puzzle.moves[0]);
        if self.solver() == Color::Black {
            self.board.flip();
        }
    }

    fn finish(&mut self, reason: &str) {
        let Phase::Running { mode, .. } = self.phase else {
            return;
        };
        self.phase = Phase::Over;
        self.board.cancel_promotion();
        let record = self.file.log.record(MODES[mode].0, self.score);
        self.warning = match self.file.save() {
            Ok(()) => String::new(),
            Err(e) => format!("Your score could not be saved: {e}."),
        };
        let puzzles = if self.score == 1 { "puzzle" } else { "puzzles" };
        let praise = if record { " A new best!" } else { "" };
        let misses = if self.misses.is_empty() {
            ""
        } else {
            "\nThe missed ones come back in Puzzles tomorrow."
        };
        self.message = format!(
            "{reason}\nYou solved {} {puzzles}.{praise}{misses}",
            self.score
        );
    }

    fn ply(&self) -> usize {
        self.board.game().map_or(0, |g| g.history().len())
    }

    /// Xorshift: plenty for choosing puzzles, and needs no dependency.
    fn random(&mut self) -> u64 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        self.rng >> 16
    }
}

#[cfg(test)]
#[path = "rush_tests.rs"]
mod tests;
