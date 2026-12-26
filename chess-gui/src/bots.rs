//! The computer's opponents: six characters, from absent-minded to strong. The weak
//! ones see the best move but do not always play it.

use crate::games::analysis::{after, score_for_mover};
use chess_core::ai::{self, SearchInfo};
use chess_core::{PieceKind, Position};
use std::sync::atomic::{AtomicBool, Ordering};

/// One character.
#[derive(Debug)]
pub struct Bot {
    pub name: &'static str,
    pub about: &'static str,
    /// Half-moves to look ahead.
    depth: u8,
    /// How much worse than the best a move may be, in centipawns. 0: always the best.
    margin: i32,
    /// How often, in percent, almost any move will do.
    slips: u64,
    /// The piece it likes to move, and whose picture it has.
    favourite: PieceKind,
}

/// A slip may cost this much, but not allow a checkmate the bot can see. Pip and Nell
/// look too short a way ahead to see one, so beginners can mate them.
const SLIP_MARGIN: i32 = 1000;
const FAVOURITE_BONUS: i32 = 30;

/// All bots, weakest first; the level on the Play screen is the index plus 1.
pub const BOTS: [Bot; 6] = [
    Bot {
        name: "Pip",
        about: "Has just learned the rules and often forgets a piece.",
        depth: 2,
        margin: 120,
        slips: 45,
        favourite: PieceKind::Pawn,
    },
    Bot {
        name: "Nell",
        about: "Loves jumping about with her knights. Look for loose pieces.",
        depth: 2,
        margin: 80,
        slips: 22,
        favourite: PieceKind::Knight,
    },
    Bot {
        name: "Bruno",
        about: "Plays sensibly, but dreams now and then.",
        depth: 3,
        margin: 45,
        slips: 9,
        favourite: PieceKind::Bishop,
    },
    Bot {
        name: "Rosa",
        about: "Takes everything you leave unprotected.",
        depth: 3,
        margin: 10,
        slips: 0,
        favourite: PieceKind::Rook,
    },
    Bot {
        name: "Quentin",
        about: "Sees most tricks coming. Bring all your pieces.",
        depth: 4,
        margin: 0,
        slips: 0,
        favourite: PieceKind::Queen,
    },
    Bot {
        name: "Kira",
        about: "The engine at full strength. Good luck!",
        depth: 6,
        margin: 0,
        slips: 0,
        favourite: PieceKind::King,
    },
];

/// The bot of a level from 1 to 6.
pub fn bot(level: u8) -> &'static Bot {
    &BOTS[usize::from(level.clamp(1, 6)) - 1]
}

impl Bot {
    /// Chooses a move; `seed` makes the weaker bots play differently every time.
    pub fn choose<F: FnMut(&SearchInfo)>(
        &self,
        position: &Position,
        seed: u64,
        stop: &AtomicBool,
        on_iteration: F,
    ) -> SearchInfo {
        if self.margin == 0 {
            return ai::search_with(position, self.depth, stop, on_iteration);
        }
        let mut nodes = 0;
        let mut scored = Vec::new();
        for mv in position.legal_moves() {
            let next = after(position, mv);
            let info = ai::search(&next, self.depth - 1, stop);
            nodes += info.nodes;
            scored.push((score_for_mover(&next, info), mv));
            // A stopped search is never used, so any move will do.
            if stop.load(Ordering::Relaxed) {
                break;
            }
        }
        let Some(best) = scored.iter().map(|s| s.0).max() else {
            return SearchInfo::default();
        };
        let mut rng = seed | 1; // xorshift needs a non-zero state
        let slip = random(&mut rng) % 100 < self.slips;
        let margin = if slip { SLIP_MARGIN } else { self.margin };
        scored.retain(|&(score, mv)| {
            let likes = position
                .piece_at(mv.from)
                .is_some_and(|p| p.kind == self.favourite);
            let bonus = if likes { FAVOURITE_BONUS } else { 0 };
            score == best || score + bonus >= best - margin
        });
        let (score, mv) = scored[(random(&mut rng) % scored.len() as u64) as usize];
        SearchInfo {
            depth: self.depth,
            best_move: Some(mv),
            score,
            nodes,
        }
    }
}

fn random(state: &mut u64) -> u64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state >> 16
}

#[cfg(test)]
#[path = "bots_tests.rs"]
mod tests;
