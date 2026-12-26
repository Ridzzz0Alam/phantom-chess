//! Chooses moves with the endgame table: the computer's, and the ones for hints.

use crate::games::analysis::after;
use chess_core::endgame::{EndgameTable, Outcome};
use chess_core::{Color, Move, PieceKind, Position};

/// Half-moves until White, who has the extra piece, gives checkmate.
pub fn plies_to_win(table: &EndgameTable, position: &Position) -> Option<u8> {
    match table.probe(position) {
        Some(Outcome::Win {
            winner: Color::White,
            plies,
        }) => Some(plies),
        _ => None,
    }
}

/// Whether White, who defends, still holds the draw.
pub fn holds(table: &EndgameTable, position: &Position) -> bool {
    table.probe(position) == Some(Outcome::Draw)
}

/// The quickest winning move; a safe new queen comes first.
pub fn winning_move(table: &EndgameTable, position: &Position) -> Option<Move> {
    let moves = position.legal_moves().into_iter().filter_map(|mv| {
        let plies = plies_to_win(table, &after(position, mv))?;
        Some((mv.promotion.is_none(), plies, mv))
    });
    moves
        .min_by_key(|&(quiet, plies, _)| (quiet, plies))
        .map(|(.., mv)| mv)
}

/// The defence that lasts longest.
pub fn stubborn_move(table: &EndgameTable, position: &Position) -> Option<Move> {
    position
        .legal_moves()
        .into_iter()
        .max_by_key(|&mv| plies_to_win(table, &after(position, mv)))
}

/// How many of White's answers lose, in percent.
fn danger(table: &EndgameTable, position: &Position) -> usize {
    let moves = position.legal_moves();
    let losing = moves
        .iter()
        .filter(|&&mv| !holds(table, &after(position, mv)))
        .count();
    losing * 100 / moves.len().max(1)
}

/// In a drawn ending, Black's most difficult try: keep the pawn, avoid positions
/// already `seen` and leave White few good answers.
pub fn tricky_move(table: &EndgameTable, position: &Position, seen: &[u64]) -> Option<Move> {
    position.legal_moves().into_iter().max_by_key(|&mv| {
        let next = after(position, mv);
        let keeps_pawn = !next
            .legal_moves()
            .iter()
            .any(|answer| next.piece_at(answer.to).is_some());
        let pushes = position
            .piece_at(mv.from)
            .is_some_and(|p| p.kind == PieceKind::Pawn);
        (
            keeps_pawn,
            !seen.contains(&next.repetition_key()),
            danger(table, &next),
            pushes,
        )
    })
}

/// The drawing move after which Black's best try is least difficult.
pub fn holding_move(table: &EndgameTable, position: &Position) -> Option<Move> {
    let holding = position
        .legal_moves()
        .into_iter()
        .filter(|&mv| holds(table, &after(position, mv)));
    holding.min_by_key(|&mv| {
        let next = after(position, mv);
        let replies = next.legal_moves();
        let worst = replies.iter().map(|&r| danger(table, &after(&next, r)));
        // Taking the pawn ends it.
        (position.piece_at(mv.to).is_none(), worst.max().unwrap_or(0))
    })
}
