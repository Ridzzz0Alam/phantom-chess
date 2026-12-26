//! Endgame drills: the player wins or holds an ending against perfect play. A move
//! that gives the result away is explained and taken back. Slint-free like
//! [`Controller`], which it reuses for the board.

mod list;
mod perfect;

use crate::controller::{Controller, SquareView};
use crate::drill_log::{DrillFile, DrillLog};
use crate::games::explain::san;
use chess_core::endgame::EndgameTable;
use chess_core::{AnyGame, DrawReason, GameResult, Move, PieceKind, Position, Square};
use list::{DRILLS, Drill, Goal};
use perfect::{holding_move, holds, plies_to_win, stubborn_move, tricky_move, winning_move};
use std::path::PathBuf;

/// How many drills were finished cleanly at least once, and how many there are.
pub fn mastered(log: &DrillLog) -> (usize, usize) {
    let done = DRILLS.iter().filter(|d| log.get(d.id).clean_runs > 0);
    (done.count(), DRILLS.len())
}

/// State of the endgame drills.
pub struct DrillTrainer {
    table: &'static EndgameTable,
    drill: usize,
    /// Which of the drill's start positions is on the board.
    start: usize,
    board: Controller,
    finished: bool,
    /// No slip and no hint so far in this run.
    clean: bool,
    /// Hints asked for in this position: first the piece, then the move.
    hints: u32,
    /// Positions the computer has reached, so it does not go round in circles.
    seen: Vec<u64>,
    message: String,
    /// A problem with the results file, shown until it is resolved.
    warning: String,
    file: DrillFile,
    /// Moves shown before this run, so that move numbers only grow.
    shown_before: usize,
}

impl DrillTrainer {
    /// Loads the results from `path` and sets up the first drill not yet mastered.
    pub fn new(table: &'static EndgameTable, path: PathBuf, now: u64) -> DrillTrainer {
        let (file, warning) = DrillFile::open(path, now);
        let mut trainer = DrillTrainer {
            table,
            drill: 0,
            start: 0,
            board: Controller::default(),
            finished: false,
            clean: true,
            hints: 0,
            seen: Vec::new(),
            message: String::new(),
            warning: warning.unwrap_or_default(),
            file,
            shown_before: 0,
        };
        let new = DRILLS.iter().position(|d| trainer.clean_runs(d) == 0);
        trainer.choose(new.unwrap_or(0));
        trainer
    }

    /// The board as the view draws it.
    pub fn squares(&self) -> Vec<SquareView> {
        self.board.squares()
    }

    /// The moves on the board in standard notation, one full move per entry.
    pub fn move_list(&self) -> Vec<String> {
        self.board.move_list()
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

    /// Whether this run is over.
    pub fn finished(&self) -> bool {
        self.finished
    }

    /// Names of the drills; a tick marks those finished cleanly at least once.
    pub fn titles(&self) -> Vec<String> {
        let title = |d: &Drill| {
            let tick = if self.clean_runs(d) > 0 { "✓ " } else { "" };
            format!("{tick}{}", d.title)
        };
        DRILLS.iter().map(title).collect()
    }

    /// Index of the current drill in [`DrillTrainer::titles`].
    pub fn index(&self) -> usize {
        self.drill
    }

    /// How the current ending is played.
    pub fn lesson(&self) -> &'static str {
        self.drill().lesson
    }

    /// Feedback on the latest action.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// A problem with the results file, or empty.
    pub fn warning(&self) -> &str {
        &self.warning
    }

    /// Clean runs, all runs, and the fewest moves of a clean run. Holding a draw is
    /// not about speed, so there it is `None`.
    pub fn record(&self) -> (u32, u32, Option<u32>) {
        let r = self.file.log.get(self.drill().id);
        let best = r.best.filter(|_| self.drill().goal != Goal::Hold);
        (r.clean_runs, r.runs, best)
    }

    /// Sets up a drill by index.
    pub fn choose(&mut self, index: usize) {
        if index < DRILLS.len() {
            self.drill = index;
            // Go on with the position after the last one finished.
            let runs = self.file.log.get(self.drill().id).runs;
            self.start = usize::try_from(runs).unwrap_or(0) % self.drill().starts.len();
            self.restart();
        }
    }

    /// Sets up the next start position of the drill.
    pub fn next(&mut self) {
        self.start = (self.start + 1) % self.drill().starts.len();
        self.restart();
    }

    /// Sets up the same position again.
    pub fn restart(&mut self) {
        self.shown_before += self.ply();
        // The positions are all valid (checked by the tests).
        let fen = format!("{} w - - 0 1", self.drill().starts[self.start]);
        self.board = Controller::with_game(AnyGame::from_fen(&fen).unwrap_or_default());
        self.finished = false;
        self.clean = true;
        self.hints = 0;
        self.seen.clear();
        let goal = match self.drill().goal {
            Goal::Mate => "You have White. Give checkmate!",
            Goal::Promote => "You have White. Bring the pawn to the last row and get a queen!",
            Goal::Hold => "You have White and must not lose. Stop the pawn and get a draw!",
        };
        self.message = goal.into();
    }

    /// Helps: first which piece, then which move. The run no longer counts as clean.
    pub fn hint(&mut self) {
        let Some(position) = self.position() else {
            return;
        };
        let best = match self.drill().goal {
            Goal::Hold => holding_move(self.table, &position),
            _ => winning_move(self.table, &position),
        };
        let (false, Some(mv)) = (self.finished, best) else {
            return;
        };
        self.clean = false;
        self.hints += 1;
        self.board.cancel_promotion();
        self.board.click(mv.from);
        self.message = if self.hints == 1 {
            "Move the highlighted piece. Press Hint again to see where.".into()
        } else {
            format!("Play {}.", san(&position, mv))
        };
    }

    /// A click on the board: selects a piece or makes a move.
    pub fn click(&mut self, square: Square) {
        if self.finished {
            self.message = "This run is over. Press Next position to go on.".into();
            return;
        }
        let deselects = self
            .squares()
            .iter()
            .any(|v| v.selected && v.square == square);
        let before = self.position();
        self.board.click(square);
        if !deselects {
            self.moved(before);
        }
    }

    /// Finishes a promotion, or abandons it with `None`.
    pub fn promote(&mut self, kind: Option<PieceKind>) {
        let before = self.position();
        match kind {
            Some(kind) => self.board.promote(kind),
            None => self.board.cancel_promotion(),
        }
        self.moved(before);
    }

    /// Judges the player's move, if one was made since `before`, and answers it.
    fn moved(&mut self, before: Option<Position>) {
        let (Some(before), Some(now)) = (before, self.position()) else {
            return;
        };
        if before == now {
            // Selecting a piece, or an illegal move: pass on the board's reason.
            let selected = self.squares().iter().any(|v| v.selected);
            if !selected && !self.promotion_pending() {
                self.message = format!("{}.", self.board.status());
            }
            return;
        }
        let Some((mv, _)) = self.board.last_move() else {
            return;
        };
        let good = match self.drill().goal {
            Goal::Hold => holds(self.table, &now),
            _ => plies_to_win(self.table, &now).is_some(),
        };
        if !good {
            self.board.undo();
            self.clean = false;
            self.message = format!(
                "{} {}\nI took it back. Try again!",
                san(&before, mv),
                self.why_bad(&now)
            );
            return;
        }
        self.hints = 0;
        let promoted = self.drill().goal == Goal::Promote && mv.promotion.is_some();
        if promoted || self.result().is_some() {
            return self.finish();
        }
        self.answer(&before, &now);
    }

    /// Why a move that reached `now` gave the result away.
    fn why_bad(&self, now: &Position) -> String {
        let replies = now.legal_moves();
        if replies.is_empty() {
            return "is stalemate: Black is not in check but has no move. That is a draw.".into();
        }
        let taken = replies.iter().find_map(|mv| now.piece_at(mv.to));
        match taken.map(|piece| piece.kind) {
            Some(PieceKind::Queen) => "lets the king take your queen.".into(),
            Some(PieceKind::Rook) => "lets the king take your rook.".into(),
            Some(_) => "lets the king take your pawn.".into(),
            None => format!("does not work. {}", self.drill().slip),
        }
    }

    /// Plays the computer's best reply.
    fn answer(&mut self, before: &Position, now: &Position) {
        let hold = self.drill().goal == Goal::Hold;
        let reply = if hold {
            tricky_move(self.table, now, &self.seen)
        } else {
            stubborn_move(self.table, now)
        };
        let Some(reply) = reply else { return };
        self.board.play(reply);
        let Some(position) = self.position() else {
            return;
        };
        self.seen.push(position.repetition_key());
        if self.result().is_some() {
            return self.finish();
        }
        let reply = san(now, reply);
        self.message = match self.drill().goal {
            Goal::Hold => format!("Good, still a draw. Black plays {reply}. What now?"),
            Goal::Promote => format!("Good, still winning. Black plays {reply}. What now?"),
            Goal::Mate => {
                let moves = |p: &Position| plies_to_win(self.table, p).map_or(0, |n| n.div_ceil(2));
                let (old, new) = (moves(before), moves(&position));
                let progress = if new < old {
                    "Good, you are getting closer."
                } else {
                    "Safe, but no closer to checkmate."
                };
                format!(
                    "{progress} Black plays {reply}. Checkmate is possible in {new} more moves."
                )
            }
        };
    }

    /// Ends the run and saves its result.
    fn finish(&mut self) {
        self.finished = true;
        let drawn = match self.result() {
            Some(GameResult::Draw(reason)) => Some(reason),
            _ => None,
        };
        let goal = self.drill().goal;
        if let (Some(reason), true) = (drawn, goal != Goal::Hold) {
            // Every single move was fine, but together they led nowhere.
            let why = match reason {
                DrawReason::ThreefoldRepetition => "the same position came up three times",
                _ => "there were 50 moves without progress",
            };
            self.message = format!("A draw: {why}. Read the plan again and press Start again.");
            return;
        }
        let moves = u32::try_from(self.ply().div_ceil(2)).unwrap_or(u32::MAX);
        let id = self.drill().id;
        let new_best = self.file.log.record(id, self.clean, moves);
        self.warning = match self.file.save() {
            Ok(()) => String::new(),
            Err(e) => format!("Your results could not be saved: {e}."),
        };
        let done = match (goal, drawn) {
            (Goal::Mate, _) => format!("Checkmate in {moves} moves! "),
            (Goal::Promote, _) => format!(
                "The pawn made it in {moves} moves! The first two drills show how to win from here. "
            ),
            (Goal::Hold, Some(DrawReason::Stalemate)) => {
                "Stalemate: you have no move left and are not in check. You held the draw! ".into()
            }
            (Goal::Hold, Some(DrawReason::InsufficientMaterial)) => {
                "The pawn is gone. You held the draw! ".into()
            }
            (Goal::Hold, _) => "Black makes no progress. You held the draw! ".into(),
        };
        let judgement = if !self.clean {
            "Now try one without help."
        } else if new_best && goal != Goal::Hold {
            "No mistakes, and your fewest moves so far!"
        } else {
            "No mistakes. Well done!"
        };
        self.message = format!("{done}{judgement}");
    }

    fn drill(&self) -> &'static Drill {
        &DRILLS[self.drill]
    }

    fn clean_runs(&self, drill: &Drill) -> u32 {
        self.file.log.get(drill.id).clean_runs
    }

    fn position(&self) -> Option<Position> {
        self.board.game().map(|game| game.position().clone())
    }

    fn result(&self) -> Option<GameResult> {
        self.board.game().and_then(AnyGame::result)
    }

    fn ply(&self) -> usize {
        self.board.game().map_or(0, |game| game.history().len())
    }
}

#[cfg(test)]
#[path = "drills_tests.rs"]
mod tests;
