//! Unit tests for `puzzles.rs`.

use super::*;
use chess_core::puzzle::{parse, puzzles};
use std::fs;

const NOW: u64 = 1_798_000_000;
const DAY: u64 = 24 * 3600;

// Black blunders with Ra3 or Kh8, then White mates: in one, or two ways in one.
const BACK_RANK: &str =
    "back;600;mateIn1,backRankMate;6k1/5ppp/8/8/8/8/r7/3R2K1 b - - 0 1;a2a3 d1d8";
const TWO_MATES: &str = "twom;610;mateIn1;k7/8/1K6/8/8/8/8/6QR b - - 0 1;a8b8 g1g8";
const PROMOTION: &str = "prom;620;hangingPiece;7k/P7/8/8/8/8/6r1/K7 b - - 0 1;g2g3 a7a8q";
// Black to move and find two moves.
const LONG: &str = "long;630;mateIn2;6k1/8/8/8/7r/r7/8/1K6 w - - 0 1;b1b2 a3g3 b2b1 h4h1";

fn temp_file(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("phantom-puzzles-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir.join("puzzles.txt")
}

fn trainer(tag: &str, rows: &[&str]) -> PuzzleTrainer {
    let pool = parse(&rows.join("\n")).unwrap();
    PuzzleTrainer::new(pool, temp_file(tag), NOW, 42).unwrap()
}

fn play(t: &mut PuzzleTrainer, mv: Move) {
    t.click(mv.from);
    t.click(mv.to);
    if t.promotion_pending() {
        t.promote(mv.promotion);
    }
}

fn mv(s: &str) -> Move {
    Move::try_from(s).unwrap()
}

/// Plays the expected moves by clicking until the puzzle is solved.
fn solve(t: &mut PuzzleTrainer) {
    while let Some(expected) = t.expected() {
        play(t, expected);
    }
}

#[test]
fn empty_pool_is_rejected() {
    assert!(PuzzleTrainer::new(Vec::new(), temp_file("empty"), NOW, 1).is_none());
}

#[test]
fn solving_at_the_first_try_raises_the_rating() {
    let mut t = trainer("solve", &[BACK_RANK]);
    assert!(t.message().contains("White to move"), "{}", t.message());
    play(&mut t, mv("d1d8"));
    assert!(!t.solving());
    assert!(t.message().starts_with("Solved! Rating 600 → 620."));
    assert!(t.message().contains("Back-rank mate"));
    assert_eq!(t.move_list(), ["1. …  Ra3", "2. Rd8#"]);
}

#[test]
fn wrong_move_is_taken_back_and_counts_once() {
    let mut t = trainer("wrong", &[BACK_RANK]);
    play(&mut t, mv("d1d7"));
    assert!(t.message().starts_with("Rd7 is not the best move"));
    assert!(t.message().contains("comes back tomorrow"));
    let rating = t.file.log.rating();
    assert!(rating < 600);
    assert_eq!(t.ply(), 1);
    play(&mut t, mv("d1d6"));
    solve(&mut t);
    assert!(t.message().starts_with("Solved, with help."));
    t.retry();
    solve(&mut t);
    assert_eq!(t.file.log.rating(), rating);
    assert_eq!(t.file.log.totals(), (1, 0));
    assert_eq!(t.file.log.wait_days("back"), Some(1));
}

#[test]
fn illegal_move_is_explained_but_not_a_mistake() {
    let mut t = trainer("illegal", &[BACK_RANK]);
    play(&mut t, mv("d1e8"));
    assert!(t.message().contains("not a legal move"), "{}", t.message());
    assert!(t.message().contains("White to move. Find"));
    // Selecting and deselecting a piece leaves the message alone.
    let message = t.message().to_string();
    t.click(mv("d1d8").from);
    t.click(mv("d1d8").from);
    assert_eq!(t.message(), message);
    assert!(!t.recorded);
}

#[test]
fn any_checkmate_is_accepted() {
    let mut t = trainer("mates", &[TWO_MATES]);
    play(&mut t, mv("h1h8"));
    assert!(t.message().starts_with("Solved!"), "{}", t.message());
}

#[test]
fn promotion_waits_for_the_choice_of_piece() {
    let mut t = trainer("promotion", &[PROMOTION]);
    t.click(mv("a7a8").from);
    t.click(mv("a7a8").to);
    assert!(t.promotion_pending() && t.solving());
    t.promote(None);
    assert!(!t.promotion_pending() && !t.recorded);
    play(&mut t, mv("a7a8q"));
    assert!(t.message().starts_with("Solved!"), "{}", t.message());
}

#[test]
fn opponent_replies_between_the_solvers_moves() {
    let mut t = trainer("reply", &[LONG]);
    assert_eq!(t.squares()[0].square, Square::try_from("h1").unwrap());
    play(&mut t, mv("a3g3"));
    assert!(t.message().starts_with("Correct! The opponent plays Kb1."));
    assert_eq!(t.ply(), 3);
    assert_eq!(t.move_list(), ["1. Kb2  Rg3", "2. Kb1"]);
    play(&mut t, mv("h4h1"));
    // Rh1+ is not mate here, but it is the last move of the solution.
    assert!(!t.solving());
}

#[test]
fn hints_name_the_theme_then_the_piece_then_the_move() {
    let mut t = trainer("hints", &[BACK_RANK]);
    t.hint();
    assert!(t.message().contains("Back-rank mate"));
    t.hint();
    assert!(t.squares().iter().any(|v| v.selected));
    t.hint();
    assert_eq!(t.message(), "Play Rd8#.");
    solve(&mut t);
    assert_eq!(t.file.log.totals(), (1, 0));
}

#[test]
fn solution_can_be_stepped_through() {
    let mut t = trainer("solution", &[LONG]);
    t.show_solution();
    assert!(!t.solving());
    assert_eq!((t.ply(), t.can_step()), (2, (true, true)));
    t.forward();
    t.forward();
    t.forward();
    assert_eq!((t.ply(), t.can_step()), (4, (true, false)));
    for _ in 0..9 {
        t.back();
    }
    assert_eq!((t.ply(), t.can_step()), (1, (false, true)));
    assert_eq!(t.file.log.totals(), (1, 0));
}

#[test]
fn missed_puzzle_comes_back_the_next_day_even_after_a_restart() {
    let rows = [BACK_RANK, TWO_MATES, PROMOTION, LONG];
    let path = temp_file("return");
    let pool = || parse(&rows.join("\n")).unwrap();
    let mut t = PuzzleTrainer::new(pool(), path.clone(), NOW, 42).unwrap();
    let missed = t.puzzle().id.clone();
    t.show_solution();
    t.next();
    assert_ne!(t.puzzle().id, missed);
    let mut later = PuzzleTrainer::new(pool(), path, NOW + DAY, 7).unwrap();
    assert_eq!(later.puzzle().id, missed);
    let rating = later.file.log.rating();
    solve(&mut later);
    assert!(later.message().contains("comes back in 2 days"));
    assert_eq!(later.file.log.rating(), rating);
}

#[test]
fn skipping_leaves_no_result() {
    let mut t = trainer("skip", &[BACK_RANK, TWO_MATES]);
    let first = t.current;
    t.next();
    assert_ne!(t.current, first);
    assert_eq!(t.file.log.totals(), (0, 0));
}

#[test]
fn filter_shows_only_that_theme() {
    let mut t = trainer("filter", &[BACK_RANK, TWO_MATES, PROMOTION, LONG]);
    for (i, theme) in Theme::ALL.into_iter().enumerate() {
        t.set_filter(i + 1);
        assert_eq!(t.filter_index(), i + 1);
        if t.pool.iter().any(|p| p.themes.contains(&theme)) {
            assert!(t.puzzle().themes.contains(&theme), "{theme}");
        }
    }
}

#[test]
fn damaged_results_are_reported_and_kept() {
    let path = temp_file("damaged");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, "rubbish").unwrap();
    let t = PuzzleTrainer::new(parse(BACK_RANK).unwrap(), path, NOW, 1).unwrap();
    assert!(t.warning().contains("damaged"));
}

#[test]
fn twenty_built_in_puzzles_in_a_row_get_harder() {
    let mut t = PuzzleTrainer::new(puzzles().unwrap(), temp_file("twenty"), NOW, 3).unwrap();
    let mut seen = std::collections::HashSet::new();
    let first = t.puzzle().rating;
    for _ in 0..20 {
        assert!(seen.insert(t.puzzle().id.clone()));
        solve(&mut t);
        assert!(t.message().starts_with("Solved!"), "{}", t.message());
        t.next();
    }
    assert_eq!(t.file.log.totals(), (20, 20));
    assert!(t.puzzle().rating > first + 100);
}

/// Black answered 1.e4 with 1...f6; e5 is best and c5 is fine too.
fn own_mistake() -> OwnPuzzle {
    OwnPuzzle::new(
        &chess_core::Position::startpos(),
        mv("e2e4"),
        (mv("e7e5"), mv("f7f6")),
        vec![mv("c7c5")],
        "Your game: f6? is a mistake.",
    )
    .unwrap()
}

#[test]
fn own_mistakes_are_practised_at_once_and_return_the_next_day() {
    let path = temp_file("own");
    let pool = || parse(BACK_RANK).unwrap();
    let mut t = PuzzleTrainer::new(pool(), path.clone(), NOW, 1).unwrap();
    t.practise_own(vec![own_mistake()]);
    assert_eq!(t.filter_index(), PuzzleTrainer::filter_names().len() - 1);
    assert!(t.message().contains("After e4 you played f6, a mistake."));
    assert_eq!(t.solver(), Color::Black);
    play(&mut t, mv("f7f6"));
    assert!(t.message().starts_with("f6 is not the best move"));
    play(&mut t, mv("c7c5")); // not the best, but as good
    assert!(!t.solving());
    assert_eq!(t.move_list(), ["1. e4  c5"]); // what was played, not the solution
    assert!(
        t.message().contains("comes back tomorrow"),
        "{}",
        t.message()
    );
    assert!(t.message().contains("Your game: f6? is a mistake."));
    assert_eq!((t.rating(), t.totals()), (600, (0, 0)));
    // Adding the same game again does not start the puzzle over.
    t.practise_own(vec![own_mistake()]);
    assert_eq!(t.pool.len(), 2);

    let mut later = PuzzleTrainer::new(pool(), path.clone(), NOW + DAY, 1).unwrap();
    assert_eq!(later.due_count(), 1);
    assert!(later.message().starts_with("From your own game."));
    play(&mut later, mv("e7e5"));
    assert!(later.message().contains("comes back in 2 days"));
    let _ = fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn the_filter_for_own_mistakes_explains_itself_when_empty() {
    let mut t = trainer("no-own", &[BACK_RANK]);
    t.set_filter(PuzzleTrainer::filter_names().len() - 1);
    assert_eq!(t.filter_index(), 0);
    assert!(t.message().contains("Open a game under Games"));
}
