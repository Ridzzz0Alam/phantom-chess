//! Standard algebraic notation (SAN): `Nf3`, `exd5`, `O-O`, `e8=Q+`.
//!
//! SAN depends on the position (which knight goes to f3?), so both directions
//! are methods on [`Position`].

use crate::error::ParseError;
use crate::mv::Move;
use crate::piece::PieceKind;
use crate::position::Position;

impl Position {
    /// Writes `mv` in SAN, or `None` if it is not legal here.
    ///
    /// ```
    /// use chess_core::{Move, Position};
    /// let mv = Move::try_from("g1f3").unwrap();
    /// assert_eq!(Position::startpos().to_san(mv).as_deref(), Some("Nf3"));
    /// ```
    #[must_use]
    pub fn to_san(&self, mv: Move) -> Option<String> {
        let mut after = self.clone();
        after.make_move(mv).ok()?;
        let mut san = self.san_body(mv, &self.legal_moves())?;
        if after.in_check() {
            san.push(if after.legal_moves().is_empty() {
                '#'
            } else {
                '+'
            });
        }
        Some(san)
    }

    /// Finds the legal move written as `san`. Check marks (`+`, `#`) and
    /// `!`/`?` at the end are optional and not verified.
    ///
    /// # Errors
    /// [`ParseError::BadMove`] if no legal move is written that way.
    pub fn parse_san(&self, san: &str) -> Result<Move, ParseError> {
        let wanted = san.trim_end_matches(['+', '#', '!', '?']);
        let legal = self.legal_moves();
        legal
            .iter()
            .copied()
            .find(|&mv| self.san_body(mv, &legal).as_deref() == Some(wanted))
            .ok_or_else(|| ParseError::BadMove(san.to_string()))
    }

    /// SAN without the check mark. `legal` must be this position's legal moves.
    fn san_body(&self, mv: Move, legal: &[Move]) -> Option<String> {
        let kind = self.piece_at(mv.from)?.kind;
        let (from_file, to_file) = (mv.from.file(), mv.to.file());
        if kind == PieceKind::King && from_file.abs_diff(to_file) == 2 {
            return Some(if to_file > from_file { "O-O" } else { "O-O-O" }.into());
        }
        let from = mv.from.to_string();
        let (file, rank) = from.split_at(1);
        // A pawn changing file always captures (en passant lands on an empty square).
        let capture =
            self.piece_at(mv.to).is_some() || (kind == PieceKind::Pawn && from_file != to_file);

        let mut san = String::new();
        if kind == PieceKind::Pawn {
            if capture {
                san.push_str(file);
            }
        } else {
            san.push(kind.to_char().to_ascii_uppercase());
            let rivals: Vec<_> = legal
                .iter()
                .filter(|m| m.to == mv.to && m.from != mv.from)
                .filter(|m| self.piece_at(m.from).is_some_and(|p| p.kind == kind))
                .map(|m| m.from)
                .collect();
            if !rivals.is_empty() {
                let same_file = rivals.iter().any(|r| r.file() == from_file);
                let same_rank = rivals.iter().any(|r| r.rank() == mv.from.rank());
                san.push_str(match (same_file, same_rank) {
                    (false, _) => file,
                    (true, false) => rank,
                    (true, true) => &from,
                });
            }
        }
        if capture {
            san.push('x');
        }
        san.push_str(&mv.to.to_string());
        if let Some(promotion) = mv.promotion {
            san.push('=');
            san.push(promotion.to_char().to_ascii_uppercase());
        }
        Some(san)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn san(fen: &str, mv: &str) -> Option<String> {
        let pos = Position::try_from(fen).unwrap();
        pos.to_san(Move::try_from(mv).unwrap())
    }

    #[test]
    fn writes_special_moves() {
        let castle = "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1";
        assert_eq!(san(castle, "e1g1").as_deref(), Some("O-O"));
        assert_eq!(san(castle, "e1c1").as_deref(), Some("O-O-O"));
        let ep = "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1";
        assert_eq!(san(ep, "e5d6").as_deref(), Some("exd6"));
        let promote = "3r3k/4P3/8/8/8/8/8/4K3 w - - 0 1";
        assert_eq!(san(promote, "e7d8q").as_deref(), Some("exd8=Q+"));
        assert_eq!(san(promote, "e7e8n").as_deref(), Some("e8=N"));
    }

    #[test]
    fn marks_checkmate() {
        let fen = "6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1";
        assert_eq!(san(fen, "a1a8").as_deref(), Some("Ra8#"));
    }

    #[test]
    fn disambiguates_by_file_then_rank_then_square() {
        let two = "4k3/8/8/8/8/5N2/8/1N2K3 w - - 0 1";
        assert_eq!(san(two, "b1d2").as_deref(), Some("Nbd2"));
        let ranks = "4k3/8/8/R7/8/8/8/R3K3 w - - 0 1";
        assert_eq!(san(ranks, "a1a3").as_deref(), Some("R1a3"));
        let square = "1k6/8/8/8/7Q/8/8/K6Q w - - 0 1";
        assert_eq!(san(square, "h4e1").as_deref(), Some("Q4e1"));
        let both = "6k1/8/8/8/Q2Q4/8/8/Q2K4 w - - 0 1";
        assert_eq!(san(both, "a4b4").as_deref(), Some("Qab4"));
        let full = "8/k7/8/8/4Q2Q/8/8/K6Q w - - 0 1";
        assert_eq!(san(full, "h4e1").as_deref(), Some("Qh4e1"));
    }

    #[test]
    fn pinned_rival_needs_no_disambiguation() {
        // The knight on e2 is pinned to the king, so only b1 can reach c3.
        let fen = "4r2k/8/8/8/8/8/4N3/1N2K3 w - - 0 1";
        assert_eq!(san(fen, "b1c3").as_deref(), Some("Nc3"));
    }

    #[test]
    fn illegal_moves_have_no_san_and_bad_san_is_an_error() {
        let start = Position::startpos();
        assert_eq!(start.to_san(Move::try_from("e2e5").unwrap()), None);
        for bad in ["", "e5", "Nd2", "O-O", "nf3", "é4"] {
            assert_eq!(
                start.parse_san(bad),
                Err(ParseError::BadMove(bad.to_string())),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn every_legal_move_round_trips() {
        for fen in [
            crate::STARTPOS_FEN,
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
        ] {
            let pos = Position::try_from(fen).unwrap();
            for mv in pos.legal_moves() {
                let san = pos.to_san(mv).unwrap();
                assert_eq!(pos.parse_san(&san), Ok(mv), "{san}");
            }
        }
    }
}
