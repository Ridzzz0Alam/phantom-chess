//! Unit tests for `own_puzzles.rs`.

use super::*;

fn mv(text: &str) -> Move {
    Move::try_from(text).unwrap()
}

/// After 1.e4, Black has to find a good answer; f6 was played.
fn sample(played: &str) -> Option<OwnPuzzle> {
    OwnPuzzle::new(
        &Position::startpos(),
        mv("e2e4"),
        (mv("e7e5"), mv(played)),
        vec![mv("c7c5"), mv("e7e6")],
        "It weakens the king; really.\nTip: do not.",
    )
}

fn log() -> OwnPuzzles {
    let mut log = OwnPuzzles::default();
    assert!(log.add(sample("f7f6").unwrap()));
    assert!(log.add(sample("a7a5").unwrap()));
    log
}

#[test]
fn text_round_trips_and_every_cut_is_noticed() {
    let text = log().to_text();
    assert_eq!(OwnPuzzles::parse(&text), Ok(log()));
    for end in 0..text.len() - 1 {
        assert!(OwnPuzzles::parse(&text[..end]).is_err(), "{end}");
    }
    let edits = [
        ("mistakes 1", "mistakes 2"),
        ("my-", "xx-"),
        ("e2e4 e7e5", "e2e4 e7e4"),
        ("c7c5 e7e6", "c7c5 e2e4"),
        ("f7f6", "f7f9"),
        ("end 2", "end 1"),
    ];
    for (from, to) in edits {
        assert!(text.contains(from));
        assert!(OwnPuzzles::parse(&text.replace(from, to)).is_err(), "{to}");
    }
}

#[test]
fn the_same_mistake_is_added_once() {
    let mut log = log();
    assert!(!log.add(sample("f7f6").unwrap()));
    // The clocks of another game do not make it another puzzle.
    let later = Position::try_from("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 6 4");
    let again = OwnPuzzle::new(
        &later.unwrap(),
        mv("e2e4"),
        (mv("e7e5"), mv("f7f6")),
        vec![],
        "",
    );
    assert!(!log.add(again.unwrap()));
    assert_eq!(log.iter().count(), 2);
}

#[test]
fn ids_never_change() {
    // Results in saves/puzzles.txt are kept under this id.
    assert_eq!(sample("f7f6").unwrap().id, "my-8be6a3f2dc704d1d");
}

#[test]
fn impossible_moves_are_refused() {
    assert_eq!(sample("e2e4"), None);
}
