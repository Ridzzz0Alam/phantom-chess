//! Learn mode: study an opening move by move, or practise it against a
//! simulated opponent who picks replies as often as real players under 1000 do.
//!
//! Slint-free like [`Controller`], which it reuses for the board. It has its own
//! board, so the game in progress is untouched while learning.

use crate::controller::{Controller, SquareView};
use chess_core::book::{Line, Opening, Step};
use chess_core::{AnyGame, Color, Move, Square};

/// What the learner is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Stepping through a line with explanations.
    Study,
    /// Finding the moves from memory.
    Practice,
}

/// State of Learn mode.
#[derive(Debug)]
pub struct Trainer {
    book: Vec<Opening>,
    opening: usize,
    line: usize,
    mode: Mode,
    board: Controller,
    /// Moves of the current line already on the board.
    ply: usize,
    mistakes: u32,
    hints: u32,
    message: String,
    /// Clean practice runs this session, per opening and line.
    clean_runs: Vec<Vec<u32>>,
    rng: u64,
}

impl Trainer {
    /// Starts by studying the first line of `book`; `seed` varies the simulated
    /// opponent. `None` if the book has no openings or an opening has no lines.
    pub fn new(book: Vec<Opening>, seed: u64) -> Option<Trainer> {
        if book.is_empty() || book.iter().any(|o| o.lines.is_empty()) {
            return None;
        }
        let clean_runs = book.iter().map(|o| vec![0; o.lines.len()]).collect();
        let mut trainer = Trainer {
            book,
            opening: 0,
            line: 0,
            mode: Mode::Study,
            board: Controller::default(),
            ply: 0,
            mistakes: 0,
            hints: 0,
            message: String::new(),
            clean_runs,
            rng: seed | 1, // xorshift needs a non-zero state
        };
        trainer.study(0);
        Some(trainer)
    }

    /// Names of all openings.
    pub fn opening_names(&self) -> Vec<String> {
        self.book.iter().map(|o| o.name.clone()).collect()
    }

    /// Titles of the current opening's lines; a tick marks lines practised without mistakes.
    pub fn line_titles(&self) -> Vec<String> {
        let done = &self.clean_runs[self.opening];
        self.current()
            .lines
            .iter()
            .zip(done)
            .map(|(l, &runs)| format!("{}{}", if runs > 0 { "✓ " } else { "" }, l.title))
            .collect()
    }

    /// Index of the current opening.
    pub fn opening_index(&self) -> usize {
        self.opening
    }

    /// Index of the current line.
    pub fn line_index(&self) -> usize {
        self.line
    }

    /// Whether the learner is being tested (the line's title is then a spoiler).
    pub fn practising(&self) -> bool {
        self.mode == Mode::Practice
    }

    /// Whether every move of the line is on the board.
    pub fn finished(&self) -> bool {
        self.ply == self.steps().len()
    }

    /// The side, how common the opening is, and its plan.
    pub fn about(&self) -> String {
        let o = self.current();
        format!(
            "You play {}. Seen in {} of games under 1000.\n{}",
            o.side, o.seen, o.idea
        )
    }

    /// Feedback on the latest move or an explanation of it.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// Progress, e.g. `"Move 5 of 12"`.
    pub fn progress(&self) -> String {
        let position = format!("Move {} of {}", self.ply, self.steps().len());
        match self.mode {
            Mode::Study => position,
            Mode::Practice => format!(
                "{position} · mistakes: {} · hints: {}",
                self.mistakes, self.hints
            ),
        }
    }

    /// The board as the view draws it.
    pub fn squares(&self) -> Vec<SquareView> {
        self.board.squares()
    }

    /// The latest move and how many moves have been played, if any.
    pub fn last_move(&self) -> Option<(Move, usize)> {
        self.board.last_move()
    }

    /// The moves on the board in standard notation, one full move per entry.
    pub fn move_list(&self) -> Vec<String> {
        let played: Vec<&str> = self.steps()[..self.ply]
            .iter()
            .map(|s| s.san.as_str())
            .collect();
        played
            .chunks(2)
            .enumerate()
            .map(|(i, pair)| format!("{}. {}", i + 1, pair.join("  ")))
            .collect()
    }

    /// Switches to another opening and studies its first line.
    pub fn choose_opening(&mut self, index: usize) {
        if index < self.book.len() {
            self.opening = index;
            self.study(0);
        }
    }

    /// Studies line `index` of the current opening from the start.
    pub fn study(&mut self, index: usize) {
        if index < self.current().lines.len() {
            self.line = index;
            self.mode = Mode::Study;
            self.reset_board();
            self.message = "Press Next to play through the line. Each of your moves is \
                            explained. Then try Practise."
                .into();
        }
    }

    /// Study: plays the next move of the line and explains it.
    pub fn next(&mut self) {
        if self.mode == Mode::Study && self.advance() {
            self.explain_last();
        }
    }

    /// Study: takes back one move.
    pub fn back(&mut self) {
        if self.mode == Mode::Study && self.ply > 0 {
            self.board.undo();
            self.ply -= 1;
            self.explain_last();
        }
    }

    /// Practice: the simulated opponent picks a line and play starts over.
    pub fn practise(&mut self) {
        self.line = self.pick_line();
        self.mode = Mode::Practice;
        self.reset_board();
        self.message = "Your move: play the opening from memory.".into();
        if !self.learner_to_move() {
            self.advance();
            self.message = format!("{} Your answer?", self.opponent_played());
        }
    }

    /// Practice: selects the right piece, then (asked again) names the move.
    pub fn hint(&mut self) {
        let Some(step) = self.expected().cloned() else {
            return;
        };
        self.hints += 1;
        let selected = self
            .squares()
            .iter()
            .any(|v| v.selected && v.square == step.mv.from);
        if selected {
            self.message = format!("Play {}: {}", step.san, step.comment);
        } else {
            self.board.click(step.mv.from);
            self.message = "Move the highlighted piece. Press Hint again for the move.".into();
        }
    }

    /// A click on the board: in practice, selects a piece or tries a move.
    pub fn click(&mut self, square: Square) {
        let Some(step) = self.expected().cloned() else {
            self.message = match self.mode {
                Mode::Study => "Use Next and Back here, or press Practise to play the moves.",
                Mode::Practice => "This line is finished. Press Practise for another one.",
            }
            .into();
            return;
        };
        self.board.click(square);
        // Promotions never happen in the book, so choosing one is a wrong move.
        if self.board.promotion_pending() {
            self.board.cancel_promotion();
            return self.wrong_move("That");
        }
        let Some(&played) = self.history().get(self.ply) else {
            // Selecting a piece, or an illegal move: pass on the board's reason.
            let selected = self.squares().iter().any(|v| v.selected);
            if !selected {
                self.message = self.board.status().to_string();
            }
            return;
        };
        if played == step.mv {
            self.ply += 1;
            self.right_move(&step);
        } else {
            self.board.undo();
            let san = self
                .board
                .game()
                .and_then(|g| g.position().to_san(played))
                .unwrap_or_else(|| played.to_string());
            self.wrong_move(&san);
        }
    }

    fn wrong_move(&mut self, what: &str) {
        self.mistakes += 1;
        self.message = format!("{what} is not the move in this line. Try again, or press Hint.");
    }

    fn right_move(&mut self, step: &Step) {
        let praise = format!("Correct! {}: {}", step.san, step.comment);
        if self.advance() && !self.finished() {
            self.message = format!("{praise}\n{} Your answer?", self.opponent_played());
            return;
        }
        let clean = self.mistakes == 0 && self.hints == 0;
        if clean {
            self.clean_runs[self.opening][self.line] += 1;
        }
        let result = if clean {
            "no mistakes!".to_string()
        } else {
            format!("mistakes: {}, hints: {}.", self.mistakes, self.hints)
        };
        let title = &self.current_line().title;
        self.message =
            format!("{praise}\nLine complete ({title}): {result} Press Practise for another.");
    }

    /// Plays the line's next move on the board; false at the end of the line.
    fn advance(&mut self) -> bool {
        let Some(mv) = self.steps().get(self.ply).map(|s| s.mv) else {
            return false;
        };
        self.board.play(mv);
        self.ply += 1;
        true
    }

    /// The move the learner has to find now, if any.
    fn expected(&self) -> Option<&Step> {
        (self.mode == Mode::Practice && self.learner_to_move())
            .then(|| self.steps().get(self.ply))
            .flatten()
    }

    fn learner_to_move(&self) -> bool {
        self.ply.is_multiple_of(2) == (self.current().side == Color::White)
    }

    fn explain_last(&mut self) {
        let Some(step) = self.ply.checked_sub(1).and_then(|i| self.steps().get(i)) else {
            return self.message = "Start of the line. Press Next.".into();
        };
        let text = if self.learner_to_move() {
            self.opponent_played()
        } else {
            format!("You play {}: {}", step.san, step.comment)
        };
        let end = if self.finished() {
            "\nEnd of the line. Press Practise to test yourself."
        } else {
            ""
        };
        self.message = format!("{text}{end}");
    }

    fn opponent_played(&self) -> String {
        let san = self
            .ply
            .checked_sub(1)
            .and_then(|i| self.steps().get(i))
            .map_or("", |s| s.san.as_str());
        format!("{} plays {san}.", self.current().side.opposite())
    }

    fn reset_board(&mut self) {
        self.board = Controller::with_game(AnyGame::new());
        if self.current().side == Color::Black {
            self.board.flip();
        }
        self.ply = 0;
        self.mistakes = 0;
        self.hints = 0;
    }

    /// Picks a line at random: common replies come up more often, lines already
    /// practised cleanly less often.
    fn pick_line(&mut self) -> usize {
        let done = &self.clean_runs[self.opening];
        let weights: Vec<u64> = self
            .current()
            .lines
            .iter()
            .zip(done)
            .map(|(l, &runs)| (u64::from(l.weight) * 12 / (1 + u64::from(runs) * 3)).max(1))
            .collect();
        let mut roll = self.random() % weights.iter().sum::<u64>().max(1);
        for (i, &weight) in weights.iter().enumerate() {
            if roll < weight {
                return i;
            }
            roll -= weight;
        }
        0
    }

    /// Xorshift: plenty for choosing lines, and needs no dependency.
    fn random(&mut self) -> u64 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        self.rng >> 16
    }

    fn current(&self) -> &Opening {
        &self.book[self.opening]
    }

    fn current_line(&self) -> &Line {
        &self.current().lines[self.line]
    }

    fn steps(&self) -> &[Step] {
        &self.current_line().steps
    }

    fn history(&self) -> &[Move] {
        self.board.game().map(AnyGame::history).unwrap_or_default()
    }
}

#[cfg(test)]
#[path = "trainer_tests.rs"]
mod tests;
