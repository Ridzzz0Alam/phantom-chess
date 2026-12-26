//! Checks on the built-in puzzles. Parsing already proves every solution legal.

use chess_core::puzzle::{Theme, puzzles};
use chess_core::{AnyGame, GameResult, WinReason};
use std::collections::HashSet;

#[test]
fn built_in_puzzles_are_unique_and_rated_400_to_1200() {
    let all = puzzles().unwrap_or_else(|e| panic!("{e}"));
    assert!(all.len() >= 2000, "{}", all.len());
    let ids: HashSet<&str> = all.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids.len(), all.len());
    assert!(all.iter().all(|p| (400..=1200).contains(&p.rating)));
}

#[test]
fn every_theme_has_puzzles_for_a_600_and_a_1100_player() {
    let all = puzzles().unwrap();
    for theme in Theme::ALL {
        for band in [500..700, 1000..1200] {
            let n = all
                .iter()
                .filter(|p| p.themes.contains(&theme) && band.contains(&p.rating))
                .count();
            assert!(n >= 40, "{theme} {band:?}: {n}");
        }
    }
}

#[test]
fn mate_puzzles_end_in_checkmate_after_the_right_number_of_moves() {
    for p in puzzles().unwrap() {
        let expected = if p.themes.contains(&Theme::MateIn1) {
            2
        } else if p.themes.contains(&Theme::MateIn2) {
            4
        } else {
            continue;
        };
        assert_eq!(p.moves.len(), expected, "{}", p.id);
        let mut game = AnyGame::from_fen(&p.start).unwrap();
        for &mv in &p.moves {
            game = game.play(mv).unwrap_or_else(|(_, e)| panic!("{e}"));
        }
        assert!(
            matches!(
                game.result(),
                Some(
                    GameResult::WhiteWins(WinReason::Checkmate)
                        | GameResult::BlackWins(WinReason::Checkmate)
                )
            ),
            "{}",
            p.id
        );
    }
}
