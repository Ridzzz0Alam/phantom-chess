//! Tactics trainer: shows a position after the opponent's mistake and asks for
//! the winning moves. Slint-free like [`Controller`], which it reuses for the
//! board.

mod pick;

use crate::controller::{Controller, SquareView};
use crate::puzzle_log::LogFile;
use chess_core::puzzle::{Puzzle, Theme};
use chess_core::{AnyGame, Color, Move, PieceKind, Square};
use std::path::PathBuf;

/// What the player is doing with the current puzzle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// Looking for the next move.
    Solving,
    /// Solved or given up: stepping through the solution.
    Reviewing,
}

/// State of the tactics trainer.
#[derive(Debug)]
pub struct PuzzleTrainer {
    pool: Vec<Puzzle>,
    current: usize,
    /// Only puzzles with this theme, or all.
    filter: Option<Theme>,
    phase: Phase,
    board: Controller,
    /// Whether this showing of the puzzle already has a result (missed by a
    /// wrong move or help, or solved). A retry never changes it.
    recorded: bool,
    hints: u32,
    message: String,
    /// A problem with the results file, shown until it is resolved.
    warning: String,
    file: LogFile,
    /// Unix time in seconds, set by the caller before each action.
    now: u64,
    rng: u64,
    /// Moves shown before this puzzle, so that move numbers only grow.
    shown_before: usize,
}

impl PuzzleTrainer {
    /// Loads the results from `path` and shows a first puzzle; `seed` varies the
    /// choice. `None` if `pool` is empty.
    pub fn new(pool: Vec<Puzzle>, path: PathBuf, now: u64, seed: u64) -> Option<PuzzleTrainer> {
        if pool.is_empty() {
            return None;
        }
        let (file, warning) = LogFile::open(path, now);
        let mut trainer = PuzzleTrainer {
            pool,
            current: 0,
            filter: None,
            phase: Phase::Solving,
            board: Controller::default(),
            recorded: false,
            hints: 0,
            message: String::new(),
            warning: warning.unwrap_or_default(),
            file,
            now,
            rng: seed | 1, // xorshift needs a non-zero state
            shown_before: 0,
        };
        trainer.current = trainer.pick();
        trainer.start();
        Some(trainer)
    }

    /// Tells the trainer the time, which decides which reviews are due.
    pub fn set_now(&mut self, now: u64) {
        self.now = now;
    }

    /// Entries of the theme filter; the first means "no filter".
    pub fn filter_names() -> Vec<String> {
        std::iter::once("All themes".to_string())
            .chain(Theme::ALL.iter().map(Theme::to_string))
            .collect()
    }

    /// Index of the chosen filter in [`PuzzleTrainer::filter_names`].
    pub fn filter_index(&self) -> usize {
        Theme::ALL
            .iter()
            .position(|&t| Some(t) == self.filter)
            .map_or(0, |i| i + 1)
    }

    /// Chooses a filter by index and shows a matching puzzle.
    pub fn set_filter(&mut self, index: usize) {
        self.filter = index
            .checked_sub(1)
            .and_then(|i| Theme::ALL.get(i))
            .copied();
        self.next();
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

    /// Whether the player is still looking for a move.
    pub fn solving(&self) -> bool {
        self.phase == Phase::Solving
    }

    /// Whether the solution can be stepped back or forward.
    pub fn can_step(&self) -> (bool, bool) {
        let ply = self.ply();
        let reviewing = !self.solving();
        (
            reviewing && ply > 1,
            reviewing && ply < self.puzzle().moves.len(),
        )
    }

    /// Feedback on the latest action.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// A problem with the results file, or empty.
    pub fn warning(&self) -> &str {
        &self.warning
    }

    /// The player's puzzle rating.
    pub fn rating(&self) -> u32 {
        self.file.log.rating()
    }

    /// How many puzzles were tried, and how many solved at the first try.
    pub fn totals(&self) -> (usize, usize) {
        self.file.log.totals()
    }

    /// How many missed puzzles (with the chosen theme) are ready to review.
    pub fn due_count(&self) -> usize {
        self.due().len()
    }

    /// The side the player has to find moves for.
    pub fn solver(&self) -> Color {
        let turn = AnyGame::from_fen(&self.puzzle().start)
            .ok()
            .and_then(|g| g.side_to_move());
        turn.map_or(Color::White, Color::opposite)
    }

    /// The moves on the board in standard notation, one full move per entry.
    /// Numbered from 1: what matters is how long the solution is.
    pub fn move_list(&self) -> Vec<String> {
        let mut sans = self.sans();
        sans.truncate(self.ply());
        let opponent = self.board.game().map(|g| {
            let turn = g.position().side_to_move();
            if self.ply().is_multiple_of(2) {
                turn
            } else {
                turn.opposite()
            }
        });
        if opponent == Some(Color::Black) {
            sans.insert(0, "…".into());
        }
        sans.chunks(2)
            .enumerate()
            .map(|(i, pair)| format!("{}. {}", i + 1, pair.join("  ")))
            .collect()
    }

    /// Shows another puzzle. Leaving one before trying it has no effect on it.
    pub fn next(&mut self) {
        self.current = self.pick();
        self.start();
    }

    /// Shows the same puzzle again, without changing its result.
    pub fn retry(&mut self) {
        self.set_up();
        self.message = format!("Try again: {}", self.task());
    }

    /// Helps a little more each time: the theme, the piece, then the move.
    pub fn hint(&mut self) {
        let Some(mv) = self.expected() else { return };
        self.record(false);
        self.hints += 1;
        self.board.cancel_promotion();
        self.message = match self.hints {
            1 => format!("Look for this: {}.\n{}", self.themes(), self.comes_back()),
            2 => {
                self.board.click(mv.from);
                "Move the highlighted piece. Press Hint again for the move.".into()
            }
            _ => {
                self.board.click(mv.from);
                format!("Play {}.", self.san_at(self.ply()))
            }
        };
    }

    /// Gives up: shows the first move of the solution.
    pub fn show_solution(&mut self) {
        if !self.solving() {
            return;
        }
        self.record(false);
        self.set_up();
        self.phase = Phase::Reviewing;
        self.forward();
        self.message = format!("{}\n{}", self.summary(), self.comes_back());
    }

    /// After the puzzle: steps the solution forward.
    pub fn forward(&mut self) {
        if self.can_step().1
            && let Some(&mv) = self.puzzle().moves.get(self.ply())
        {
            self.board.play(mv);
        }
    }

    /// After the puzzle: steps the solution back.
    pub fn back(&mut self) {
        if self.can_step().0 {
            self.board.undo();
        }
    }

    /// A click on the board: selects a piece or tries a move.
    pub fn click(&mut self, square: Square) {
        if !self.solving() {
            self.message = "This puzzle is finished. Step through it with Back and Forward, \
                            or press Next puzzle."
                .into();
            return;
        }
        let deselects = self
            .squares()
            .iter()
            .any(|v| v.selected && v.square == square);
        let before = self.ply();
        self.board.click(square);
        if deselects {
            return;
        }
        self.check_move(before);
    }

    /// Finishes a promotion, or abandons it with `None`.
    pub fn promote(&mut self, kind: Option<PieceKind>) {
        let before = self.ply();
        match kind {
            Some(kind) => self.board.promote(kind),
            None => self.board.cancel_promotion(),
        }
        self.check_move(before);
    }

    /// Judges the move just made on the board, if there is one.
    fn check_move(&mut self, before: usize) {
        if self.ply() == before {
            // Selecting a piece, or an illegal move: pass on the board's reason.
            let selected = self.squares().iter().any(|v| v.selected);
            if !selected && !self.promotion_pending() {
                self.message = format!("{}.\n{}", self.board.status(), self.task());
            }
            return;
        }
        let expected = self.puzzle().moves[before];
        let played = self.board.last_move().map(|(mv, _)| mv);
        // Some puzzles have several checkmates; every one is a solution.
        let mates = self
            .board
            .game()
            .and_then(AnyGame::result)
            .is_some_and(|r| r.winner().is_some());
        if played == Some(expected) || mates {
            return self.right_move(before, mates);
        }
        self.board.undo();
        let san = played
            .and_then(|mv| self.board.game()?.position().to_san(mv))
            .unwrap_or_default();
        self.record(false);
        self.message = format!(
            "{san} is not the best move. Try again, or press Hint.\n{}",
            self.comes_back()
        );
    }

    fn right_move(&mut self, before: usize, mates: bool) {
        // The opponent's reply, unless that was the last move.
        if !mates && let Some(&reply) = self.puzzle().moves.get(before + 1) {
            self.board.play(reply);
            self.hints = 0;
            self.message = format!(
                "Correct! The opponent plays {}. What now?",
                self.san_at(before + 1)
            );
            return;
        }
        self.phase = Phase::Reviewing;
        let missed_before = self.recorded;
        let old = self.file.log.rating();
        let was_review = self.file.log.tried(&self.puzzle().id);
        self.record(true);
        let rating = self.file.log.rating();
        let result = if missed_before {
            format!("Solved, with help. {}", self.comes_back())
        } else if was_review {
            format!("Solved! {}", self.comes_back())
        } else {
            format!("Solved! Rating {old} → {rating}.")
        };
        self.message = format!("{result}\n{}", self.summary());
    }

    /// Saves the first result of this showing of the puzzle.
    fn record(&mut self, solved: bool) {
        if self.recorded {
            return;
        }
        self.recorded = true;
        let puzzle = &self.pool[self.current];
        self.file
            .log
            .record(&puzzle.id, puzzle.rating, solved, self.now);
        self.warning = match self.file.save() {
            Ok(()) => String::new(),
            Err(e) => format!("Your results could not be saved: {e}."),
        };
    }

    fn comes_back(&self) -> String {
        match self.file.log.wait_days(&self.puzzle().id) {
            Some(1) => "This puzzle comes back tomorrow.".into(),
            Some(days) => format!("This puzzle comes back in {days} days."),
            None => "You know this one now, so it will not come back.".into(),
        }
    }

    /// Themes and rating, which would be spoilers while solving.
    fn summary(&self) -> String {
        format!(
            "{}.\nPuzzle rating: {}",
            self.themes(),
            self.puzzle().rating
        )
    }

    fn themes(&self) -> String {
        let themes: Vec<String> = self
            .puzzle()
            .themes
            .iter()
            .map(|t| format!("{t} ({})", t.explanation()))
            .collect();
        themes.join("; ")
    }

    /// The move to find now, if any.
    fn expected(&self) -> Option<Move> {
        self.solving()
            .then(|| self.puzzle().moves.get(self.ply()).copied())
            .flatten()
    }

    /// Moves of the puzzle on the board, including the opponent's first.
    fn ply(&self) -> usize {
        self.board.game().map_or(0, |g| g.history().len())
    }

    /// The whole puzzle in standard notation.
    fn sans(&self) -> Vec<String> {
        let mut game = AnyGame::from_fen(&self.puzzle().start).ok();
        let mut sans = Vec::new();
        for &mv in &self.puzzle().moves {
            let Some(g) = game.take() else { break };
            sans.push(g.position().to_san(mv).unwrap_or_else(|| mv.to_string()));
            game = g.play(mv).ok();
        }
        sans
    }

    fn san_at(&self, ply: usize) -> String {
        self.sans().get(ply).cloned().unwrap_or_default()
    }

    fn task(&self) -> String {
        let side = self.board.game().and_then(AnyGame::side_to_move);
        let side = side.map(|s| s.to_string()).unwrap_or_default();
        format!("{side} to move. Find the best move.")
    }

    /// Shows the current puzzle as a new one.
    fn start(&mut self) {
        self.set_up();
        self.recorded = false;
        let intro = format!("The opponent just played {}.", self.san_at(0));
        let again = if self.file.log.tried(&self.puzzle().id) {
            "You have seen this one before. "
        } else {
            ""
        };
        self.message = format!("{again}{intro}\n{}", self.task());
    }

    /// Puts the puzzle on the board, up to the opponent's mistake.
    fn set_up(&mut self) {
        self.shown_before += self.ply();
        // The built-in puzzles are all valid (checked when they are parsed).
        let game = AnyGame::from_fen(&self.puzzle().start).unwrap_or_default();
        self.board = Controller::with_game(game);
        self.board.play(self.puzzle().moves[0]);
        if self.solver() == Color::Black {
            self.board.flip();
        }
        self.phase = Phase::Solving;
        self.hints = 0;
    }

    fn puzzle(&self) -> &Puzzle {
        &self.pool[self.current]
    }
}

#[cfg(test)]
#[path = "puzzles_tests.rs"]
mod tests;
