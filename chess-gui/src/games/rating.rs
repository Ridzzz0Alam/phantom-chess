//! Rates every move of a game, not only the mistakes: a label, a comment in simple
//! words, and the accuracy of each side.

use super::analysis::{Check, Verdict, after, chance, mate_in, verdict};
use super::explain::{name, san};
use super::{GameReview, Review};
use chess_core::{Color, Move, PieceKind, Position};

/// How good a move was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Label {
    Book,
    Forced,
    /// The best move, and it gives up material.
    Brilliant,
    Best,
    Excellent,
    Good,
    Inaccuracy,
    Mistake,
    Blunder,
}

impl Label {
    /// The usual sign after the move.
    pub fn mark(self) -> &'static str {
        match self {
            Label::Brilliant => "!!",
            Label::Inaccuracy => "?!",
            Label::Mistake => "?",
            Label::Blunder => "??",
            _ => "",
        }
    }
}

impl Check {
    pub fn label(&self) -> Label {
        // The engine's own choice was only searched once, so both scores are equal.
        if self.played_best {
            return Label::Best;
        }
        match verdict(self.before, self.after) {
            Some(Verdict::Blunder) => Label::Blunder,
            Some(Verdict::Mistake) => Label::Mistake,
            None => match self.drop() {
                drop if drop <= 2.0 => Label::Excellent,
                drop if drop <= 6.0 => Label::Good,
                _ => Label::Inaccuracy,
            },
        }
    }

    /// Winning chances given away, in percent.
    fn drop(&self) -> f64 {
        (chance(self.before) - chance(self.after)).max(0.0)
    }

    /// Accuracy of one move in percent, by the formula Lichess publishes
    /// (<https://lichess.org/page/accuracy>).
    pub fn accuracy(&self) -> f64 {
        (103.1668 * (-0.043_54 * self.drop()).exp() - 3.1669).clamp(0.0, 100.0)
    }
}

impl Review {
    /// The label of a move, as far as it is known yet.
    pub fn label(&self, position: &Position, ply: usize) -> Option<Label> {
        if self.departure.as_ref().is_some_and(|d| ply < d.plies) {
            return Some(Label::Book);
        }
        if position.legal_moves().len() == 1 {
            return Some(Label::Forced);
        }
        Some(self.check(ply)?.label())
    }

    fn check(&self, ply: usize) -> Option<&Check> {
        let own = self.analysis.checks.get(&ply);
        own.or_else(|| self.opponent.checks.get(&ply))
    }
}

impl GameReview {
    /// Accuracy in percent of the player and the opponent, once every move is
    /// checked: the average over all moves except those of the book and forced ones.
    /// `None` also if there are no such moves.
    pub fn accuracy(&self) -> (Option<f64>, Option<f64>) {
        let Some(review) = self.review() else {
            return (None, None);
        };
        let of = |analysis: &super::Analysis| {
            let checks = &analysis.checks;
            let total: f64 = checks.values().map(Check::accuracy).sum();
            (analysis.done() && !checks.is_empty()).then(|| total / checks.len() as f64)
        };
        (of(&review.analysis), of(&review.opponent))
    }

    /// The label of the move at `ply`, as far as it is known yet.
    pub fn label(&self, ply: usize) -> Option<Label> {
        let position = self.game.as_ref()?.positions.get(ply)?;
        let label = self.review()?.label(position, ply)?;
        let brilliant = || {
            let check = self.review()?.check(ply)?;
            Some(is_brilliant(position, check))
        };
        // The built-in engine is not strong enough to tell a sacrifice from a blunder.
        if self.strong && label == Label::Best && brilliant() == Some(true) {
            return Some(Label::Brilliant);
        }
        Some(label)
    }

    /// A comment on a move that is no mistake of the player's.
    pub(super) fn comment(&self, ply: usize) -> Option<String> {
        let (game, review) = (self.game.as_ref()?, self.review()?);
        let (position, mv) = (&game.positions[ply], game.moves[ply]);
        let mine = Some(position.side_to_move()) == self.side;
        let who = if mine { "You" } else { "Your opponent" };
        let played = san(position, mv);
        let fact = fact(position, mv, mine).map_or(String::new(), |f| format!("\n{f}"));
        let label = self.label(ply);
        let best = review.check(ply).map(|c| san(position, c.best));
        let best = best.unwrap_or_default();
        Some(match label {
            None => format!("{who} played {played}.{fact}"),
            Some(Label::Book) => format!("{played} is in your opening book."),
            Some(Label::Forced) => format!("{played} was the only legal move.{fact}"),
            Some(Label::Brilliant) => format!(
                "{played}!! is brilliant! It gives up material, and it is still the best move.{fact}"
            ),
            Some(Label::Best) => format!("{played} is the best move!{fact}"),
            Some(Label::Excellent) => format!("{played} is excellent.{fact}"),
            Some(Label::Good) => {
                format!("{played} is a good move. {best} was slightly better.{fact}")
            }
            Some(Label::Inaccuracy) => {
                format!("{played}?! is not the most accurate. {best} was better.{fact}")
            }
            Some(label) => {
                let what = if label == Label::Blunder {
                    "a blunder"
                } else {
                    "a mistake"
                };
                let mistakes = &review.opponent.mistakes;
                let reply = mistakes.iter().find(|m| m.ply == ply).and_then(|m| m.reply);
                let chance = reply.map_or(String::new(), |reply| {
                    let next = after(position, mv);
                    format!("\nYour chance: {}!", san(&next, reply))
                });
                format!(
                    "{played}{} is {what}. {best} was better.{chance}",
                    label.mark()
                )
            }
        })
    }

    /// Who stands better after the move at `ply`, in words.
    pub(super) fn balance(&self, ply: usize) -> Option<String> {
        let position = self.game.as_ref()?.positions.get(ply)?;
        let score = self.review()?.check(ply)?.after;
        let mine = Some(position.side_to_move()) == self.side;
        let score = if mine { score } else { -score };
        if let Some(n) = mate_in(score) {
            let who = if score > 0 { "You" } else { "Your opponent" };
            return (n > 0).then(|| format!("{who} can force checkmate."));
        }
        let pawns = format!("{:+.1}", f64::from(score) / 100.0);
        Some(match score {
            300.. => format!("You are winning ({pawns})."),
            100..300 => format!("You are better ({pawns})."),
            -99..100 => format!("About equal ({pawns})."),
            -299..=-100 => format!("Your opponent is better ({pawns})."),
            _ => format!("Your opponent is winning ({pawns})."),
        })
    }
}

/// Whether the best move is a real sacrifice: not in a game that is won anyway, and
/// without ending up worse.
fn is_brilliant(position: &Position, check: &Check) -> bool {
    let quick_mate = check.before > 0 && mate_in(check.before).is_some();
    let won_anyway = check.before >= 700 && !quick_mate;
    check.played_best && !won_anyway && check.after >= -50 && gives_up(position, check.best) >= 2
}

/// How much material the opponent can win by taking a piece after this move, in pawns.
fn gives_up(position: &Position, mv: Move) -> i32 {
    let value = |square| position_value(after(position, mv).piece_at(square).map(|p| p.kind));
    let next = after(position, mv);
    let won = position_value(position.piece_at(mv.to).map(|p| p.kind));
    let offers = next.legal_moves().into_iter().filter_map(|take| {
        let victim = value(take.to);
        if victim < 3 {
            return None; // pawns are given up all the time
        }
        let then = after(&next, take);
        let retaken = then.legal_moves().iter().any(|back| back.to == take.to);
        Some(victim - if retaken { value(take.from) } else { 0 })
    });
    offers.max().unwrap_or(0) - won
}

fn position_value(piece: Option<PieceKind>) -> i32 {
    match piece {
        Some(PieceKind::Pawn) => 1,
        Some(PieceKind::Knight | PieceKind::Bishop) => 3,
        Some(PieceKind::Rook) => 5,
        Some(PieceKind::Queen) => 9,
        Some(PieceKind::King) | None => 0,
    }
}

/// Something worth noticing about the move itself.
fn fact(position: &Position, mv: Move, mine: bool) -> Option<String> {
    let piece = position.piece_at(mv.from)?;
    let next = after(position, mv);
    let (its, whose) = if mine {
        ("your", "the opponent's")
    } else {
        ("the", "your")
    };
    if next.in_check() {
        return Some(if next.legal_moves().is_empty() {
            "Checkmate!".into()
        } else {
            "It gives check, so there are few answers.".into()
        });
    }
    if let Some(victim) = position.piece_at(mv.to) {
        let safe = !next.legal_moves().iter().any(|reply| reply.to == mv.to);
        let free = if safe { " for free" } else { "" };
        return Some(format!("It takes {whose} {}{free}.", name(victim.kind)));
    }
    if mv.promotion.is_some() {
        return Some("The pawn becomes a new piece.".into());
    }
    let home = match piece.color {
        Color::White => 0,
        Color::Black => 7,
    };
    match piece.kind {
        PieceKind::King if mv.from.file().abs_diff(mv.to.file()) == 2 => Some(format!(
            "Castling brings {its} king to safety and the rook into the game."
        )),
        PieceKind::Knight | PieceKind::Bishop
            if mv.from.rank() == home && position.fullmove_number() <= 15 =>
        {
            Some(format!(
                "It brings a new {} into the game.",
                name(piece.kind)
            ))
        }
        PieceKind::Pawn
            if (3..=4).contains(&mv.to.file())
                && (3..=4).contains(&mv.to.rank())
                && position.fullmove_number() <= 10 =>
        {
            Some("It takes space in the centre.".into())
        }
        _ => None,
    }
}

#[cfg(test)]
#[path = "rating_tests.rs"]
mod tests;
