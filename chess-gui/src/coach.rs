//! The coach: watches a game against the computer and warns about a blunder before
//! the computer may answer, so the player can take the move back.
//!
//! Slint-free. [`Coach::follow`] is called after every change of the game; the
//! engine runs elsewhere (see [`Coach::job`]).

use crate::games::analysis::{DEPTH, Mistake, after, judge, score_for_mover};
use crate::games::explain::{san, warn};
use crate::games::left_book::taught;
use chess_core::ai::SearchInfo;
use chess_core::book::Opening;
use chess_core::{AnyGame, Color, Move, PieceKind, Position};

const ASK: &str = "Take your time. Before you move, ask: what can my opponent take, and is the \
                   square I am going to safe?";

/// Where we are in the player's turn.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Stage {
    /// Nothing to watch.
    Idle,
    /// The player is choosing a move.
    Choosing,
    /// The player moved; the engine looks at the position after it.
    Checking(Move, Position),
    /// The move is a mistake; the player decides whether to take it back.
    Warned(Move, Position, Mistake),
    /// The move stands.
    Settled(Position),
    /// The move is being taken back.
    TakenBack,
}

/// Watches one side of a game.
#[derive(Debug)]
pub struct Coach {
    book: Vec<Opening>,
    /// The position in which the player chooses (or chose) a move.
    before: Option<Position>,
    /// What the engine would do there, once known.
    best: Option<SearchInfo>,
    /// Hints asked for in this position: first the piece, then the move.
    hints: u8,
    stage: Stage,
    comment: String,
}

impl Coach {
    /// A coach who knows the openings of `book`.
    pub fn new(book: Vec<Opening>) -> Coach {
        Coach {
            book,
            before: None,
            best: None,
            hints: 0,
            stage: Stage::Idle,
            comment: String::new(),
        }
    }

    /// Catches up with `game`, in which the player has the `side` pieces.
    pub fn follow(&mut self, game: &AnyGame, side: Color) {
        let now = game.position();
        if game.side_to_move() == Some(side) {
            let same = self.before.as_ref() == Some(now);
            let keep_comment = match self.stage {
                Stage::Choosing if same => return,
                Stage::TakenBack => true,
                Stage::Settled(_) => !same, // the computer answered; otherwise an undo
                _ => false,
            };
            if !keep_comment {
                self.comment.clear();
            }
            if !same {
                self.before = Some(now.clone());
                self.best = None;
            }
            self.hints = 0;
            self.stage = Stage::Choosing;
            return;
        }
        match &self.stage {
            Stage::Checking(_, p) | Stage::Warned(_, p, _) | Stage::Settled(p) if p == now => {}
            Stage::Choosing => {
                let before = self.before.clone();
                let played = game.history().last().copied();
                match (before, played) {
                    (Some(before), Some(mv)) if after(&before, mv) == *now => {
                        self.player_moved(&before, mv, game);
                    }
                    _ => self.rest(game, side),
                }
            }
            _ => self.rest(game, side),
        }
    }

    /// Stops watching.
    pub fn stop(&mut self) {
        self.stage = Stage::Idle;
        self.comment.clear();
    }

    /// Nothing to check: the game is over, or another one was loaded.
    fn rest(&mut self, game: &AnyGame, side: Color) {
        self.stage = Stage::Idle;
        let position = game.position();
        self.comment = if game.result().is_none() {
            "I am watching. Your turn comes next.".into()
        } else if !is_checkmate(position) {
            "The game is a draw.".into()
        } else if position.side_to_move() == side {
            "Checkmate. Never mind, every lost game teaches something! Press Undo move to go \
             back and look for a better defence."
                .into()
        } else {
            "Checkmate! Well played!".into()
        };
    }

    fn player_moved(&mut self, before: &Position, mv: Move, game: &AnyGame) {
        let now = game.position();
        let settled = if is_checkmate(now) {
            Some("Checkmate! Well played!".to_string())
        } else if game.is_over() && !now.legal_moves().is_empty() {
            Some("The game is a draw.".into()) // by repetition and the like
        } else if let Some(step) = taught(&self.book, before).iter().find(|s| s.mv == mv) {
            Some(format!("{} is a book move. {}", step.san, step.comment))
        } else if before.legal_moves().len() == 1 {
            Some("That was your only move.".into())
        } else {
            None
        };
        if let Some(comment) = settled {
            return self.settle(now.clone(), comment);
        }
        self.stage = Stage::Checking(mv, now.clone());
        self.settle_if_best();
    }

    fn settle(&mut self, position: Position, comment: String) {
        self.comment = comment;
        self.stage = Stage::Settled(position);
    }

    /// The engine's own choice needs no second look.
    fn settle_if_best(&mut self) {
        if let Stage::Checking(mv, position) = &self.stage
            && self.best.is_some_and(|best| best.best_move == Some(*mv))
        {
            let position = position.clone();
            self.settle(position, "Excellent! I would have played that too.".into());
        }
    }

    /// The position to search now, and how deep; `None` when nothing is needed.
    pub fn job(&self) -> Option<(Position, u8)> {
        match (&self.stage, self.best) {
            (Stage::Choosing | Stage::Checking(..), None) => Some((self.before.clone()?, DEPTH)),
            (Stage::Checking(_, position), Some(_)) => Some((position.clone(), DEPTH - 1)),
            _ => None,
        }
    }

    /// Takes in the result of searching [`Coach::job`].
    pub fn answer(&mut self, info: SearchInfo) {
        if self.job().is_none() {
            return;
        }
        let Some(best) = self.best else {
            self.best = Some(info);
            return self.settle_if_best();
        };
        let Stage::Checking(mv, position) = self.stage.clone() else {
            return;
        };
        if let Some(mistake) = judge(0, best, &position, info) {
            self.stage = Stage::Warned(mv, position, mistake);
            return;
        }
        let lost = best.score - score_for_mover(&position, info);
        let comment = match (&self.before, best.best_move) {
            (Some(before), Some(better)) if lost > 80 => {
                format!(
                    "That is playable, but {} was a bit stronger.",
                    san(before, better)
                )
            }
            _ => "Good move.".into(),
        };
        self.settle(position, comment);
    }

    /// Whether the computer must wait before it answers.
    pub fn holds_computer(&self) -> bool {
        matches!(self.stage, Stage::Checking(..) | Stage::Warned(..))
    }

    /// Whether the player must decide about a mistake.
    pub fn warned(&self) -> bool {
        matches!(self.stage, Stage::Warned(..))
    }

    /// Prepares for the move to be taken back; false if there was no warning.
    /// The caller undoes the move and calls [`Coach::follow`].
    pub fn take_back(&mut self) -> bool {
        let (Stage::Warned(mv, _, mistake), Some(before)) = (&self.stage, &self.before) else {
            return false;
        };
        let (_, tip) = warn(before, *mv, mistake);
        self.comment = format!("Good idea, look again.\n{tip}");
        self.stage = Stage::TakenBack;
        true
    }

    /// Lets the mistake stand.
    pub fn play_on(&mut self) {
        let (Stage::Warned(mv, position, mistake), Some(before)) = (&self.stage, &self.before)
        else {
            return;
        };
        let comment = format!(
            "You kept {}. {} was better.",
            san(before, *mv),
            san(before, mistake.best)
        );
        let position = position.clone();
        self.settle(position, comment);
    }

    /// Whether another hint is possible.
    pub fn can_hint(&self) -> bool {
        self.stage == Stage::Choosing && self.hints < 2
    }

    /// Gives a hint: first which piece, then which move.
    pub fn hint(&mut self) {
        if self.can_hint() {
            self.hints += 1;
        }
    }

    /// What the coach says now.
    pub fn message(&self) -> String {
        match (&self.stage, &self.before) {
            (Stage::Checking(..), _) => "Let me look at that move…".into(),
            (Stage::Warned(mv, _, mistake), Some(before)) => {
                let (why, tip) = warn(before, *mv, mistake);
                format!("Wait! {why}\n{tip}")
            }
            (Stage::Choosing, Some(before)) if self.hints > 0 => self.hint_text(before),
            (Stage::Choosing, _) if self.comment.is_empty() => ASK.into(),
            _ => self.comment.clone(),
        }
    }

    /// The book's move if there is one, otherwise the engine's.
    fn hint_text(&self, position: &Position) -> String {
        let steps = taught(&self.book, position);
        let (mv, why) = match (steps.first(), self.best) {
            (Some(step), _) => (step.mv, step.comment.as_str()),
            (
                None,
                Some(SearchInfo {
                    best_move: Some(mv),
                    ..
                }),
            ) => (mv, ""),
            _ => return "Let me look at the position…".into(),
        };
        if self.hints > 1 {
            return format!("Play {}. {why}", san(position, mv));
        }
        let piece = position
            .piece_at(mv.from)
            .map_or("piece", |p| match p.kind {
                PieceKind::Pawn => "pawn",
                PieceKind::Knight => "knight",
                PieceKind::Bishop => "bishop",
                PieceKind::Rook => "rook",
                PieceKind::Queen => "queen",
                PieceKind::King => "king",
            });
        format!(
            "Look at your {piece} on {}. Where could it go? Press Hint again to see the move.",
            mv.from
        )
    }
}

fn is_checkmate(position: &Position) -> bool {
    position.in_check() && position.legal_moves().is_empty()
}

#[cfg(test)]
#[path = "coach_tests.rs"]
mod tests;
