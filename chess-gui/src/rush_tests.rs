//! Unit tests for `rush.rs`, with the built-in puzzles.

use super::*;
use chess_core::puzzle::puzzles;
use std::collections::HashSet;
use std::fs;

fn rush(tag: &str) -> (Rush, Instant) {
    let dir = std::env::temp_dir().join(format!("phantom-rush-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let rush = Rush::new(puzzles().unwrap(), dir.join("rush.txt"), 0, 42).unwrap();
    (rush, Instant::now())
}

fn play(r: &mut Rush, mv: Move, now: Instant) {
    r.click(mv.from, now);
    r.click(mv.to, now);
    if r.promotion_pending() {
        r.promote(mv.promotion, now);
    }
}

fn solve_one(r: &mut Rush, now: Instant) {
    let score = r.score;
    while r.running() && r.score == score {
        let mv = r.pool[r.current].moves[r.ply()];
        play(r, mv, now);
    }
}

fn miss_one(r: &mut Rush, now: Instant) {
    let expected = r.pool[r.current].moves[r.ply()];
    let position = r.board.game().unwrap().position().clone();
    let wrong = position.legal_moves().into_iter().find(|&mv| {
        let mut next = position.clone();
        next.make_move(mv).unwrap();
        mv != expected && !(next.in_check() && next.legal_moves().is_empty())
    });
    play(r, wrong.unwrap(), now);
}

#[test]
fn puzzles_get_harder_and_never_repeat() {
    let (mut r, now) = rush("harder");
    r.start(0, now);
    let mut seen = HashSet::new();
    let first = r.pool[r.current].rating;
    for _ in 0..40 {
        assert!(seen.insert(r.current));
        solve_one(&mut r, now);
    }
    assert_eq!((r.score(), r.strikes()), (40, 0));
    assert!(first < 450 && r.pool[r.current].rating > 1150);
}

#[test]
fn the_third_miss_ends_the_run_and_saves_the_score() {
    let (mut r, now) = rush("misses");
    r.start(1, now);
    solve_one(&mut r, now);
    for left in [2, 1, 0] {
        assert!(r.running());
        miss_one(&mut r, now);
        assert_eq!(STRIKES - r.strikes(), left);
    }
    assert!(!r.running());
    assert!(r.message().contains("third miss"), "{}", r.message());
    assert!(
        r.message().contains("1 puzzle. A new best!"),
        "{}",
        r.message()
    );
    assert_eq!((r.best(0), r.best(1)), (0, 1));
    assert_eq!(r.missed().len(), 3);
    r.start(1, now);
    r.give_up();
    assert_eq!(r.best(1), 1);
    assert!(r.missed().is_empty());
}

#[test]
fn the_clock_ends_the_run_and_later_clicks_do_nothing() {
    let (mut r, now) = rush("clock");
    assert_eq!(r.clock(now), "–");
    r.start(0, now);
    assert_eq!(r.clock(now), "3:00");
    assert_eq!(r.clock(now + Duration::from_millis(500)), "3:00");
    assert_eq!(r.clock(now + Duration::from_secs(55)), "2:05");
    assert!(!r.tick(now + Duration::from_secs(179)));
    let late = now + Duration::from_secs(180);
    let mv = r.pool[r.current].moves[1];
    play(&mut r, mv, late);
    assert_eq!((r.running(), r.score()), (false, 0));
    assert!(r.message().starts_with("Time is up!"));
    assert!(!r.tick(late));
}

#[test]
fn an_illegal_move_is_not_a_miss() {
    let (mut r, now) = rush("illegal");
    r.start(0, now);
    let king = r
        .board
        .game()
        .unwrap()
        .position()
        .board()
        .find_king(r.solver());
    let king = king.unwrap();
    let far = Square::all()
        .find(|s| s.file().abs_diff(king.file()) > 2)
        .unwrap();
    r.click(king, now);
    r.click(far, now);
    assert_eq!((r.strikes(), r.running()), (0, true));
}
