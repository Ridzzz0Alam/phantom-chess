//! Says in simple words why a move was a mistake.

use super::analysis::{Mistake, after, mate_in};
use chess_core::ai::evaluate;
use chess_core::{Color, Move, PieceKind, Position, Square};

/// Explains `mistake`, the move `played` in `position`.
pub fn explain(position: &Position, played: Move, mistake: &Mistake) -> String {
    let e = Explainer {
        before: position,
        after: after(position, played),
        played,
        mistake,
        tell: true,
    };
    let best = san(position, mistake.best);
    let (why, tip) = e.why();
    let other = if mistake.accepted.len() > 3 {
        " (other moves were fine too)"
    } else {
        ""
    };
    // The reason sometimes names the better move already.
    let better = if why.contains(&best) {
        String::new()
    } else {
        format!(" Better: {best}{other}.")
    };
    format!("{why}{better}\n{tip}")
}

/// What is wrong with the move, and a tip, without giving the better move away: for
/// a player who may still take it back.
pub fn warn(position: &Position, played: Move, mistake: &Mistake) -> (String, &'static str) {
    Explainer {
        before: position,
        after: after(position, played),
        played,
        mistake,
        tell: false,
    }
    .why()
}

const TIP_SAFE: &str = "Tip: before you move, ask what your opponent can take afterwards.";
const TIP_CHECKS: &str = "Tip: before you move, look at every check your opponent could give.";
const TIP_LOOK: &str = "Tip: look at your checks and captures first, on every move.";

struct Explainer<'a> {
    before: &'a Position,
    after: Position,
    played: Move,
    mistake: &'a Mistake,
    /// Whether the better move may be named.
    tell: bool,
}

impl Explainer<'_> {
    /// The reason and a tip, from the most to the least urgent.
    fn why(&self) -> (String, &'static str) {
        let m = self.mistake;
        let Some(reply) = m.reply else {
            let why = "This is stalemate: your opponent is not in check but has no legal move, \
                       so the game is a draw.";
            return (
                why.into(),
                "Tip: when you are far ahead, leave the king a free square or give check.",
            );
        };
        let reply_san = san(&self.after, reply);
        if m.after < 0
            && let Some(n) = mate_in(m.after)
        {
            let why = match n {
                1 => format!("It allows checkmate at once: {reply_san}."),
                _ => format!("It allows checkmate in {n} moves, starting with {reply_san}."),
            };
            return (why, TIP_CHECKS);
        }
        let best_san = san(self.before, m.best);
        if m.before > 0
            && let Some(n) = mate_in(m.before)
        {
            let why = match n {
                1 if !self.tell => "You can give checkmate in one move here!".into(),
                _ if !self.tell => format!("You can force checkmate in {n} moves here!"),
                1 => format!("You missed checkmate: {best_san}!"),
                _ => format!("You missed checkmate in {n} moves, starting with {best_san}."),
            };
            return (why, TIP_LOOK);
        }
        // Nothing was lost compared with the board as it stood: a missed chance.
        if m.after >= evaluate(self.before) - 120 {
            if !self.tell {
                let why = format!(
                    "There is a much stronger move: you can win {}.",
                    self.worth()
                );
                return (why, TIP_LOOK);
            }
            return (self.missed(&best_san), TIP_LOOK);
        }
        let why = self
            .loses_piece(reply, &reply_san)
            .or_else(|| fork(&self.after, reply, &reply_san, "your"))
            .unwrap_or_else(|| self.gets_worse(&reply_san));
        (why, TIP_SAFE)
    }

    /// Whether `points` are at least half of what the mistake cost, so that losing
    /// them is the real reason and not a detail.
    fn accounts_for(&self, points: i32) -> bool {
        points * 200 >= (self.mistake.before - self.mistake.after).min(900)
    }

    /// The reply simply takes something.
    fn loses_piece(&self, reply: Move, reply_san: &str) -> Option<String> {
        let victim = self.after.piece_at(reply.to)?.kind;
        let taker = self.after.piece_at(reply.from)?.kind;
        let gained = self
            .before
            .piece_at(self.played.to)
            .map_or(0, |p| points(p.kind));
        let next = after(&self.after, reply);
        let can_take_back = next.legal_moves().iter().any(|mv| mv.to == reply.to);
        let (victim, lost) = (name(victim), points(victim));
        if can_take_back {
            let bad_trade = self.accounts_for(lost - points(taker) - gained);
            return bad_trade.then(|| {
                format!(
                    "{reply_san} takes your {victim}. You can take back, but you give a {victim} \
                     ({lost} points) for a {} ({}).",
                    name(taker),
                    points(taker)
                )
            });
        }
        if !self.accounts_for(lost - gained) {
            return None;
        }
        let bait = match gained {
            0 => String::new(),
            1 => " You only got a pawn for it.".into(),
            _ => format!(" What you took was worth less ({gained} points against {lost})."),
        };
        Some(if reply.to == self.played.to {
            format!(
                "You moved your {victim} to {}, where {reply_san} takes it for free.{bait}",
                reply.to
            )
        } else {
            format!(
                "It leaves your {victim} on {} unprotected: {reply_san} takes it for free.{bait}",
                reply.to
            )
        })
    }

    fn missed(&self, best_san: &str) -> String {
        let best = self.mistake.best;
        if let Some(target) = self.before.piece_at(best.to) {
            let next = after(self.before, best);
            let safe = !next.legal_moves().iter().any(|mv| mv.to == best.to);
            let is_the_point = self.accounts_for(points(target.kind));
            let target = name(target.kind);
            return if safe && is_the_point {
                format!(
                    "You missed a free {target}: {best_san} takes it, and nothing can take back."
                )
            } else {
                format!("You missed {best_san}, which takes a {target} and comes out ahead.")
            };
        }
        fork(self.before, best, best_san, "their").map_or_else(
            || {
                format!(
                    "You missed a strong move: {best_san} wins {}.",
                    self.worth()
                )
            },
            |fork| format!("You missed a chance. {fork}"),
        )
    }

    fn gets_worse(&self, reply_san: &str) -> String {
        format!(
            "After {reply_san} you lose {} over the next moves.",
            self.worth()
        )
    }

    /// The difference in familiar units.
    fn worth(&self) -> &'static str {
        match self.mistake.before - self.mistake.after {
            ..=249 => "about 2 pawns",
            250..=420 => "about a knight or bishop (3 points)",
            421..=700 => "about a rook (5 points)",
            _ => "about a queen (9 points)",
        }
    }
}

/// Describes `mv` as a fork if the piece then attacks two valuable things and cannot
/// be taken. `whose` is `"your"` or `"their"`: whose pieces are attacked.
fn fork(position: &Position, mv: Move, mv_san: &str, whose: &str) -> Option<String> {
    let next = after(position, mv);
    let forker = next.piece_at(mv.to)?;
    let victim_side = forker.color.opposite();
    if next.legal_moves().iter().any(|m| m.to == mv.to) {
        return None;
    }
    let mut targets: Vec<(Square, PieceKind)> = attacks(&next, mv.to)
        .into_iter()
        .filter_map(|sq| Some((sq, next.piece_at(sq)?)))
        .filter(|(sq, piece)| {
            piece.color == victim_side
                && (piece.kind == PieceKind::King
                    || points(piece.kind) > points(forker.kind)
                    || (piece.kind != PieceKind::Pawn && !next.is_attacked(*sq, victim_side)))
        })
        .map(|(sq, piece)| (sq, piece.kind))
        .collect();
    // The king first, then by value.
    targets.sort_by_key(|&(_, kind)| match kind {
        PieceKind::King => 0,
        kind => 10 - points(kind),
    });
    let [(_, first), (at, second), ..] = targets[..] else {
        return None;
    };
    Some(format!(
        "{mv_san} attacks {whose} {} and the {} on {at} at the same time (a fork), and only one \
         can be saved.",
        name(first),
        name(second)
    ))
}

/// The squares the piece on `from` attacks.
fn attacks(position: &Position, from: Square) -> Vec<Square> {
    const STRAIGHT: [(i8, i8); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
    const DIAGONAL: [(i8, i8); 4] = [(1, 1), (1, -1), (-1, 1), (-1, -1)];
    const KNIGHT: [(i8, i8); 8] = [
        (1, 2),
        (2, 1),
        (2, -1),
        (1, -2),
        (-1, -2),
        (-2, -1),
        (-2, 1),
        (-1, 2),
    ];
    let Some(piece) = position.piece_at(from) else {
        return Vec::new();
    };
    let forward = match piece.color {
        Color::White => 1,
        Color::Black => -1,
    };
    let (steps, reach): (Vec<(i8, i8)>, i8) = match piece.kind {
        PieceKind::Pawn => (vec![(1, forward), (-1, forward)], 1),
        PieceKind::Knight => (KNIGHT.to_vec(), 1),
        PieceKind::Bishop => (DIAGONAL.to_vec(), 7),
        PieceKind::Rook => (STRAIGHT.to_vec(), 7),
        PieceKind::Queen => ([STRAIGHT, DIAGONAL].concat(), 7),
        PieceKind::King => ([STRAIGHT, DIAGONAL].concat(), 1),
    };
    let mut found = Vec::new();
    for (df, dr) in steps {
        for n in 1..=reach {
            let Some(sq) = from.offset(df * n, dr * n) else {
                break;
            };
            found.push(sq);
            if position.piece_at(sq).is_some() {
                break;
            }
        }
    }
    found
}

/// The move in standard notation.
pub fn san(position: &Position, mv: Move) -> String {
    position.to_san(mv).unwrap_or_else(|| mv.to_string())
}

/// A piece in words.
pub fn name(kind: PieceKind) -> &'static str {
    match kind {
        PieceKind::Pawn => "pawn",
        PieceKind::Knight => "knight",
        PieceKind::Bishop => "bishop",
        PieceKind::Rook => "rook",
        PieceKind::Queen => "queen",
        PieceKind::King => "king",
    }
}

/// The values every beginner learns.
fn points(kind: PieceKind) -> i32 {
    match kind {
        PieceKind::Pawn => 1,
        PieceKind::Knight | PieceKind::Bishop => 3,
        PieceKind::Rook => 5,
        PieceKind::Queen => 9,
        PieceKind::King => 0,
    }
}
