//! Unit tests for `bots.rs`.

use super::*;
use chess_core::{AnyGame, Color};
use std::collections::HashSet;

static GO: AtomicBool = AtomicBool::new(false);

/// Spreads small numbers over all bits.
fn seed(n: u64) -> u64 {
    n.wrapping_mul(0x9e37_79b9_7f4a_7c15)
}

fn position(fen: &str) -> Position {
    Position::try_from(fen).unwrap()
}

#[test]
fn every_bot_plays_legal_moves_and_the_weak_ones_vary() {
    let start = Position::startpos();
    for bot in &BOTS[..5] {
        let moves: HashSet<String> = (1..12u64)
            .map(|n| {
                let info = bot.choose(&start, seed(n), &GO, |_| {});
                let mv = info.best_move.unwrap();
                assert!(start.legal_moves().contains(&mv));
                mv.to_string()
            })
            .collect();
        assert!(moves.len() > 1 || bot.margin < 20, "{}", bot.name);
    }
}

#[test]
fn a_careful_bot_takes_a_free_queen_and_a_careless_one_not_always() {
    let p = position("4k3/8/8/3q4/8/8/8/3RK3 w - - 0 1");
    let takes = |bot: &Bot| {
        (1..60u64)
            .map(|n| bot.choose(&p, seed(n), &GO, |_| {}))
            .filter(|i| i.best_move.unwrap().to_string() == "d1d5")
            .count()
    };
    assert_eq!(takes(&BOTS[3]), 59);
    assert!((20..59).contains(&takes(&BOTS[0])));
}

#[test]
fn only_the_two_weakest_bots_walk_into_a_mate_in_one() {
    // ...g5 allows Qh5#; everything else is fine.
    let p = position("rnbqkbnr/ppppp1pp/5p2/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 2");
    let allows_mate = |bot: &Bot| {
        (1..80u64).any(|n| {
            let info = bot.choose(&p, seed(n), &GO, |_| {});
            info.best_move.unwrap().to_string() == "g7g5"
        })
    };
    let careless: Vec<bool> = BOTS[..5].iter().map(allows_mate).collect();
    assert_eq!(careless, [true, true, false, false, false]);
}

/// The order of the levels, measured: each bot beats the one before it.
#[test]
#[ignore = "slow: about a minute in release mode"]
fn every_bot_beats_the_one_before_it() {
    let play = |white: &Bot, black: &Bot, round: u64| -> f64 {
        let mut game = AnyGame::new();
        while let (Some(side), true) = (game.side_to_move(), game.history().len() < 160) {
            let bot = if side == Color::White { white } else { black };
            let number = (round + 1) * 1000 + game.history().len() as u64;
            let info = bot.choose(game.position(), seed(number), &GO, |_| {});
            game = game
                .play(info.best_move.unwrap())
                .unwrap_or_else(|_| panic!());
        }
        let ahead = ai::evaluate(game.position());
        let ahead = match game.position().side_to_move() {
            Color::White => ahead,
            Color::Black => -ahead,
        };
        match game.result() {
            Some(result) => match result.winner() {
                Some(Color::White) => 1.0,
                Some(Color::Black) => 0.0,
                None => 0.5,
            },
            // Too long: whoever is clearly ahead gets the point.
            None if ahead > 300 => 1.0,
            None if ahead < -300 => 0.0,
            None => 0.5,
        }
    };
    let games = 12;
    let scores: Vec<f64> = std::thread::scope(|scope| {
        // Kira is left out: full strength is too slow here.
        let pairs: Vec<_> = (1..5)
            .map(|i| {
                scope.spawn(move || {
                    (0..games)
                        .map(|n| {
                            if n % 2 == 0 {
                                play(&BOTS[i], &BOTS[i - 1], n)
                            } else {
                                1.0 - play(&BOTS[i - 1], &BOTS[i], n)
                            }
                        })
                        .sum()
                })
            })
            .collect();
        pairs.into_iter().map(|p| p.join().unwrap()).collect()
    });
    println!("points of 12 against the level below: {scores:?}");
    assert!(scores.iter().all(|&s| s > 6.0), "{scores:?}");
}
