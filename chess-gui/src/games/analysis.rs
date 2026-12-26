//! Finds one player's mistakes in a game with the built-in engine.
//!
//! The engine runs on a worker thread, so an [`Analysis`] only says which position
//! to search next ([`Analysis::job`]) and takes in the result ([`Analysis::answer`]).
//!
//! At this depth the engine recognised 81% of the mistakes that start the Lichess
//! puzzles and wrongly flagged 0.5% of the good answers (measured on 402 puzzles).

use chess_core::ai::{MATE, SearchInfo};
use chess_core::pgn::Replay;
use chess_core::{Color, Move, Position};
use std::collections::BTreeMap;

/// Half-moves the engine looks ahead before the player's move; one less after it.
pub const DEPTH: u8 = 5;

/// How bad a mistake is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Gives away part of the advantage (written `?`).
    Mistake,
    /// Throws away much of the game (written `??`).
    Blunder,
}

/// One mistake. Scores are in centipawns from the player's point of view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mistake {
    /// Index of the move in the game.
    pub ply: usize,
    /// How bad it was.
    pub verdict: Verdict,
    /// The strongest move instead.
    pub best: Move,
    /// Other moves that would have been about as good.
    pub accepted: Vec<Move>,
    /// The opponent's strongest answer; `None` if the game was over.
    pub reply: Option<Move>,
    /// Score with the strongest move.
    pub before: i32,
    /// Score after the move played.
    pub after: i32,
}

/// The engine's opinion of one move. Scores as in [`Mistake`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Check {
    /// The strongest move.
    pub best: Move,
    /// Whether that was the move played.
    pub played_best: bool,
    pub before: i32,
    pub after: i32,
}

/// What the next search is for.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Step {
    /// What was the best move at this ply?
    Best(usize),
    /// How good was the move played there?
    Played(usize, SearchInfo),
    /// Would the last of these moves have been fine as well?
    Alternative(Mistake, Vec<Move>),
    Done,
}

/// An analysis in progress or finished.
#[derive(Clone, Debug)]
pub struct Analysis {
    game: Replay,
    player: Color,
    /// Moves to recommend at the first ply if they are about as good as the best.
    taught: (usize, Vec<Move>),
    /// Whether to look for other good moves instead of a mistake (slow).
    alternatives: bool,
    step: Step,
    /// Every move checked so far, by its index in the game.
    pub checks: BTreeMap<usize, Check>,
    /// The mistakes found so far, in game order.
    pub mistakes: Vec<Mistake>,
}

impl Analysis {
    /// Plans to check the moves of `player` from ply `first` on, where the opening
    /// book teaches one of `taught`.
    pub fn new(game: Replay, player: Color, first: usize, taught: Vec<Move>) -> Analysis {
        let mut analysis = Analysis {
            game,
            player,
            taught: (first, taught),
            alternatives: true,
            step: Step::Done,
            checks: BTreeMap::new(),
            mistakes: Vec::new(),
        };
        analysis.go_to(first);
        analysis
    }

    /// The same for the opponent's moves, whose alternatives do not matter.
    pub fn of_opponent(game: Replay, opponent: Color, first: usize) -> Analysis {
        let mut analysis = Analysis::new(game, opponent, first, Vec::new());
        analysis.alternatives = false;
        analysis
    }

    /// Whether every move has been checked.
    pub fn done(&self) -> bool {
        self.step == Step::Done
    }

    /// How many of the game's moves are behind us.
    pub fn progress(&self) -> (usize, usize) {
        let ply = match &self.step {
            Step::Best(ply) | Step::Played(ply, _) => *ply,
            Step::Alternative(mistake, _) => mistake.ply,
            Step::Done => self.game.moves.len(),
        };
        (ply, self.game.moves.len())
    }

    /// The position to search now, and how deep; `None` when done.
    pub fn job(&self) -> Option<(Position, u8)> {
        match &self.step {
            Step::Best(ply) => Some((self.game.positions[*ply].clone(), DEPTH)),
            Step::Played(ply, _) => Some((self.game.positions[ply + 1].clone(), DEPTH - 1)),
            Step::Alternative(mistake, left) => Some((
                after(&self.game.positions[mistake.ply], *left.last()?),
                DEPTH - 1,
            )),
            Step::Done => None,
        }
    }

    /// Takes in the result of searching [`Analysis::job`].
    pub fn answer(&mut self, info: SearchInfo) {
        let Some((searched, _)) = self.job() else {
            return;
        };
        match std::mem::replace(&mut self.step, Step::Done) {
            Step::Best(ply) if info.best_move == Some(self.game.moves[ply]) => {
                self.note(ply, info, info.score);
                self.go_to(ply + 1);
            }
            Step::Best(ply) => self.step = Step::Played(ply, info),
            Step::Played(ply, best) => {
                self.note(ply, best, score_for_mover(&searched, info));
                match judge(ply, best, &searched, info) {
                    Some(mistake) => {
                        let mut left = self.game.positions[ply].legal_moves();
                        left.retain(|&mv| {
                            self.alternatives && mv != mistake.best && mv != self.game.moves[ply]
                        });
                        self.try_alternatives(mistake, left);
                    }
                    None => self.go_to(ply + 1),
                }
            }
            Step::Alternative(mut mistake, mut left) => {
                if let Some(mv) = left.pop()
                    && about_as_good(mistake.before, score_for_mover(&searched, info))
                {
                    mistake.accepted.push(mv);
                }
                self.try_alternatives(mistake, left);
            }
            Step::Done => {}
        }
    }

    fn note(&mut self, ply: usize, best: SearchInfo, after: i32) {
        if let Some(mv) = best.best_move {
            let check = Check {
                best: mv,
                played_best: mv == self.game.moves[ply],
                before: best.score,
                after,
            };
            self.checks.insert(ply, check);
        }
    }

    fn try_alternatives(&mut self, mut mistake: Mistake, left: Vec<Move>) {
        if left.is_empty() {
            let next = mistake.ply + 1;
            let (ply, taught) = &self.taught;
            let as_good = mistake.accepted.iter_mut().find(|mv| taught.contains(mv));
            if *ply == mistake.ply
                && !taught.contains(&mistake.best)
                && let Some(mv) = as_good
            {
                std::mem::swap(mv, &mut mistake.best);
            }
            self.mistakes.push(mistake);
            self.go_to(next);
        } else {
            self.step = Step::Alternative(mistake, left);
        }
    }

    /// Continues with the player's next real choice at or after `ply`.
    fn go_to(&mut self, ply: usize) {
        self.step = (ply..self.game.moves.len())
            .find(|&i| {
                let position = &self.game.positions[i];
                position.side_to_move() == self.player && position.legal_moves().len() > 1
            })
            .map_or(Step::Done, Step::Best);
    }
}

/// Judges a move from two searches: `best` of the position before it and `info` of
/// `searched`, the position after it. `None` if it was good enough.
pub fn judge(
    ply: usize,
    best: SearchInfo,
    searched: &Position,
    info: SearchInfo,
) -> Option<Mistake> {
    let (before, after) = (best.score, score_for_mover(searched, info));
    let verdict = verdict(before, after)?;
    Some(Mistake {
        ply,
        verdict,
        best: best.best_move?,
        accepted: Vec::new(),
        reply: info.best_move,
        before,
        after,
    })
}

/// The position after a legal move.
pub fn after(position: &Position, mv: Move) -> Position {
    let mut next = position.clone();
    // Cannot fail: callers pass moves of the game or from `legal_moves`.
    let _ = next.make_move(mv);
    next
}

/// Moves until checkmate, if the score means a forced mate for the player (when
/// positive) or against them.
pub fn mate_in(score: i32) -> Option<i32> {
    let plies = MATE - score.abs();
    (plies < 200).then_some((plies + 1) / 2)
}

/// The score of a searched position for the player who has just moved.
pub fn score_for_mover(searched: &Position, info: SearchInfo) -> i32 {
    match info.best_move {
        Some(_) => -info.score,
        None if searched.in_check() => MATE - 1,
        None => 0, // stalemate
    }
}

/// Chance to win in percent, by the formula Lichess uses. It keeps small slips in
/// decided positions from counting: losing a rook matters less when a queen up.
pub fn chance(score: i32) -> f64 {
    let score = f64::from(score.clamp(-1500, 1500));
    100.0 / (1.0 + (-0.003_68 * score).exp())
}

/// Whether going from one score to another is a mistake.
pub fn verdict(before: i32, after: i32) -> Option<Verdict> {
    let wins = |score: i32| score > 0 && mate_in(score).is_some();
    let loses = |score: i32| score < 0 && mate_in(score).is_some();
    let drop = chance(before) - chance(after);
    // Missing a mate this short is worth knowing even if the game is still won.
    let missed_mate = wins(before) && !wins(after) && mate_in(before) <= Some(2);
    if drop >= 25.0 || (loses(after) && drop >= 12.0) {
        Some(Verdict::Blunder)
    } else if missed_mate || (before - after >= 150 && drop >= 12.0) {
        Some(Verdict::Mistake)
    } else {
        None
    }
}

fn about_as_good(best: i32, other: i32) -> bool {
    let mates = best > 0 && mate_in(best).is_some();
    if mates {
        return other > 0 && mate_in(other).is_some();
    }
    best - other <= 80 || chance(best) - chance(other) <= 6.0
}

#[cfg(test)]
impl Analysis {
    /// Whether a mistake has been found, even if its alternatives are still unknown.
    pub fn found_one(&self) -> bool {
        !self.mistakes.is_empty() || matches!(self.step, Step::Alternative(..))
    }
}
