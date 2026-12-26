//! Unit tests for `rating.rs`, with the real engine.

use super::super::tests::{HANGS_QUEEN, SCHOLARS_MATE, analyse, load};
use super::*;

fn check(before: i32, after: i32) -> Check {
    Check {
        best: Move::try_from("e2e4").unwrap(),
        played_best: false,
        before,
        after,
    }
}

#[test]
fn accuracy_follows_the_published_formula() {
    assert!((check(50, 50).accuracy() - 100.0).abs() < 0.01);
    assert!((check(50, 90).accuracy() - 100.0).abs() < 0.01); // not better than perfect
    // From 50% to 40.9% winning chances.
    let slip = check(0, -100).accuracy();
    assert!((66.0..68.0).contains(&slip), "{slip}");
    assert!(check(900, -900).accuracy() < 5.0);
}

#[test]
fn labels_go_from_excellent_to_blunder() {
    let label = |before, after| check(before, after).label();
    assert_eq!(label(30, 20), Label::Excellent);
    assert_eq!(label(30, -20), Label::Good);
    assert_eq!(label(30, -80), Label::Inaccuracy);
    assert_eq!(label(30, -150), Label::Mistake);
    assert_eq!(label(30, -500), Label::Blunder);
    assert_eq!(label(1500, 1300), Label::Excellent); // decided anyway
}

#[test]
fn every_move_gets_a_label_and_a_comment() {
    let mut g = load(HANGS_QUEEN);
    g.choose_side(Color::White);
    assert_eq!(g.accuracy(), (None, None));
    analyse(&mut g);
    assert!((0..g.ply().1).all(|ply| g.label(ply).is_some()));
    assert_eq!(g.label(0), Some(Label::Book));
    let (mine, theirs) = g.accuracy();
    assert!(mine.unwrap() < theirs.unwrap());
    g.go_to_cell(11); // 6... Nxg4
    let message = g.message();
    assert!(message.starts_with("Nxg4 is the best move!"), "{message}");
    assert!(
        message.contains("It takes your queen for free."),
        "{message}"
    );
    assert!(message.contains("Your opponent is winning"), "{message}");
}

#[test]
fn the_opponents_blunder_is_shown_as_a_chance() {
    let mut g = load(SCHOLARS_MATE);
    g.choose_side(Color::White);
    analyse(&mut g);
    assert!(g.mistakes().is_empty());
    assert_eq!(g.cells()[5], "Nf6??");
    g.go_to_cell(5);
    let message = g.message();
    assert!(message.contains("Your chance: Qxf7#!"), "{message}");
    assert!(message.contains("You can force checkmate."), "{message}");
    g.next();
    assert!(g.message().contains("Checkmate!"), "{}", g.message());
}

/// Légal's trap: 5. Nxe5 leaves the queen to the bishop and wins.
const LEGAL: &str = "rn1qkbnr/ppp2p1p/3p2p1/4p3/2B1P1b1/2N2N2/PPPP1PPP/R1BQK2R w KQkq - 0 5";

#[test]
fn only_a_real_sacrifice_in_an_open_game_is_brilliant() {
    let position = Position::try_from(LEGAL).unwrap();
    let brilliant = |mv: &str, before, after, played_best| {
        let best = Move::try_from(mv).unwrap();
        let check = Check {
            best,
            played_best,
            before,
            after,
        };
        is_brilliant(&position, &check)
    };
    assert!(brilliant("f3e5", 250, 250, true));
    assert!(brilliant("f3e5", 31_990, 31_990, true)); // it leads to mate
    assert!(!brilliant("f3e5", 250, 250, false));
    assert!(!brilliant("f3e5", 900, 900, true)); // won anyway
    assert!(!brilliant("f3e5", -300, -300, true)); // it does not work
    assert!(!brilliant("e1g1", 100, 100, true)); // gives up nothing
}

/// Set `STOCKFISH` to the program's path if it is not on the PATH.
#[test]
#[ignore = "needs Stockfish, skipped without it"]
fn stockfish_finds_the_brilliant_move() {
    use crate::uci::{Uci, installed_stockfish};
    let path = std::env::var_os("STOCKFISH").map(Into::into);
    let Some(path) = path.or_else(installed_stockfish) else {
        return println!("skipped: Stockfish is not installed");
    };
    let stop = std::sync::atomic::AtomicBool::new(false);
    let mut engine = Uci::start(&path, &stop).unwrap();
    let mut g =
        load("1. e4 e5 2. Nf3 d6 3. Bc4 Bg4 4. Nc3 g6 5. Nxe5 Bxd1 6. Bxf7+ Ke7 7. Nd5# 1-0");
    g.change_engine(true);
    g.choose_side(Color::White);
    while let Some((position, _)) = g.job() {
        g.answer(engine.search(&position, &stop).unwrap());
    }
    let cells = g.cells();
    assert!(cells.contains(&"Nxe5!!".to_string()), "{cells:?}");
    assert!(cells.contains(&"Bxd1??".to_string()), "{cells:?}");
    g.go_to_cell(8);
    assert!(g.message().contains("brilliant"), "{}", g.message());
}
