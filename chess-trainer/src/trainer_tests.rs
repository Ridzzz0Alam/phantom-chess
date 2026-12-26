//! Unit tests for `trainer.rs`.

use super::*;
use crate::line_log::key;
use chess_core::book::openings;
use std::collections::HashSet;
use std::fs;
use std::sync::atomic::{AtomicU32, Ordering};

const NOW: u64 = 1_798_000_000;
const DAY: u64 = 24 * 3600;

/// A results file in a new folder, which is removed when the test ends.
struct TempFile(PathBuf);

impl TempFile {
    fn new() -> TempFile {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let n = COUNT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("phantom-trainer-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        TempFile(dir.join("training.txt"))
    }

    fn open(&self, now: u64) -> Trainer {
        Trainer::new(openings().unwrap(), self.0.clone(), now, 42).unwrap()
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(self.0.parent().unwrap());
    }
}

/// A trainer without earlier results, and the file that has to outlive it.
fn trainer() -> (Trainer, TempFile) {
    let file = TempFile::new();
    (file.open(NOW), file)
}

/// Notes clean runs of the given lines at `NOW`.
fn practised(t: &mut Trainer, lines: &[(usize, usize)]) {
    for &(o, l) in lines {
        let key = key(t.book[o].side, &t.book[o].lines[l]);
        t.file.log.record(&key, true, NOW);
    }
}

fn finish(t: &mut Trainer) {
    while !t.finished() {
        answer(t);
    }
}

fn choose(t: &mut Trainer, name: &str) {
    let index = t.book.iter().position(|o| o.name == name).unwrap();
    t.choose_opening(index);
}

/// Plays the expected move by clicking, as a learner would.
fn answer(t: &mut Trainer) {
    let mv = t.expected().unwrap().mv;
    t.click(mv.from);
    t.click(mv.to);
}

fn sq(s: &str) -> Square {
    Square::try_from(s).unwrap()
}

#[test]
fn empty_book_is_rejected() {
    assert!(Trainer::new(Vec::new(), TempFile::new().0.clone(), NOW, 1).is_none());
}

#[test]
fn study_steps_forward_and_back_with_explanations() {
    let (mut t, _file) = trainer();
    t.next();
    assert!(t.message().starts_with("You play e4: "));
    t.next();
    assert_eq!(t.message(), "Black plays e5.");
    assert_eq!(t.move_list(), ["1. e4  e5"]);
    t.back();
    t.back();
    t.back();
    assert!(t.move_list().is_empty());
    while !t.finished() {
        t.next();
    }
    let end = t.move_list();
    t.next();
    assert_eq!(t.move_list(), end);
    assert!(t.message().contains("End of the line"));
}

#[test]
fn clicks_do_not_move_pieces_while_studying() {
    let (mut t, _file) = trainer();
    t.click(sq("e2"));
    t.click(sq("e4"));
    assert!(t.history().is_empty());
}

#[test]
fn every_line_can_be_practised_to_the_end() {
    let (mut t, _file) = trainer();
    for opening in 0..t.book.len() {
        for line in 0..t.book[opening].lines.len() {
            t.choose_opening(opening);
            t.practise();
            // Force the line instead of the random one.
            t.line = line;
            while !t.finished() {
                answer(&mut t);
            }
            assert!(t.message().contains("no mistakes!"), "{}", t.message());
            assert!(t.line_titles()[line].starts_with('✓'));
        }
    }
}

#[test]
fn wrong_move_is_taken_back_and_counted() {
    let (mut t, _file) = trainer();
    t.practise();
    t.click(sq("a2"));
    t.click(sq("a3"));
    assert!(t.message().starts_with("a3 is not the move"));
    assert_eq!((t.mistakes, t.history().len()), (1, 0));
    while !t.finished() {
        answer(&mut t);
    }
    assert!(t.message().contains("mistakes: 1"));
    assert!(t.line_titles().iter().all(|l| !l.starts_with('✓')));
}

#[test]
fn illegal_move_is_explained_but_not_a_mistake() {
    let (mut t, _file) = trainer();
    t.practise();
    t.click(sq("e2"));
    t.click(sq("e5"));
    assert!(t.message().contains("not a legal move"), "{}", t.message());
    assert_eq!(t.mistakes, 0);
}

#[test]
fn hint_highlights_the_piece_then_names_the_move() {
    let (mut t, _file) = trainer();
    t.practise();
    t.hint();
    assert!(
        t.squares()
            .iter()
            .any(|v| v.selected && v.square == sq("e2"))
    );
    t.hint();
    assert!(t.message().starts_with("Play e4: "));
    t.click(sq("e4"));
    assert!(t.message().starts_with("Correct!"));
    assert_eq!(t.hints, 2);
}

#[test]
fn black_openings_flip_the_board_and_white_moves_first() {
    let (mut t, _file) = trainer();
    choose(&mut t, "Black: against 1.d4");
    assert_eq!(t.squares()[0].square, sq("h1"));
    t.practise();
    assert!(t.message().starts_with("White plays d4."));
    answer(&mut t);
    assert_eq!(t.history().len(), 3);
}

#[test]
fn simulated_opponent_varies_and_prefers_common_lines() {
    let (mut t, _file) = trainer();
    let mut counts = vec![0u32; t.current().lines.len()];
    for _ in 0..2000 {
        counts[t.pick_line()] += 1;
    }
    assert!(counts.iter().all(|&n| n > 0), "{counts:?}");
    assert!(counts[0] > counts[1] && counts[1] > counts[4], "{counts:?}");
    // A line practised cleanly comes up less often.
    practised(&mut t, &[(0, 0)]);
    let again = (0..2000).filter(|_| t.pick_line() == 0).count();
    assert!(again < counts[0] as usize * 2 / 3);
    // Until it is due again.
    t.set_now(NOW + DAY);
    let due = (0..2000).filter(|_| t.pick_line() == 0).count();
    assert!(due > again * 3 / 2);
}

#[test]
fn learned_lines_survive_closing_the_app() {
    let (mut t, file) = trainer();
    assert_eq!(t.opening_titles()[0], "Italian Game (0/5)");
    t.practise();
    let line = t.line;
    finish(&mut t);
    assert!(t.message().contains("comes back tomorrow"));
    drop(t);
    let mut t = file.open(NOW + DAY);
    assert_eq!((t.warning(), t.due_count()), ("", 1));
    assert!(t.message().contains("1 line is due today"));
    assert_eq!(t.opening_titles()[0], "Italian Game (1/5)");
    assert!(t.line_titles()[line].starts_with('✓'));
    t.review();
    assert_eq!((t.opening, t.line), (0, line));
    finish(&mut t);
    assert!(t.message().contains("comes back in 2 days"));
    assert!(t.message().contains("All reviews done"));
}

#[test]
fn a_slip_counts_at_once_and_only_once() {
    let (mut t, file) = trainer();
    t.practise();
    t.hint();
    t.click(sq("a2"));
    t.click(sq("a3"));
    drop(t); // closing the window in the middle of the line
    let mut t = file.open(NOW + DAY);
    assert_eq!(t.due_count(), 1);
    t.review();
    let key = key(t.current().side, t.current_line());
    let record = *t.file.log.get(&key).unwrap();
    assert_eq!((record.runs, record.learned), (1, false));
}

#[test]
fn reviews_mix_the_openings_and_ask_every_due_line_once() {
    let (mut t, _file) = trainer();
    let lines = [(0, 0), (0, 1), (3, 0), (3, 1), (12, 0), (12, 1)];
    practised(&mut t, &lines);
    t.review();
    assert!(!t.reviewing() && t.message().contains("comes back tomorrow"));
    t.set_now(NOW + DAY);
    let (mut asked, mut before) = (HashSet::new(), usize::MAX);
    for left in (0..lines.len()).rev() {
        t.review();
        assert!(t.reviewing() && t.message().contains(&t.current().name));
        // The opening changes unless no other one is waiting.
        let others = lines.iter().any(|l| l.0 != before && !asked.contains(l));
        assert!(t.opening != before || !others);
        before = t.opening;
        assert!(asked.insert((t.opening, t.line)));
        finish(&mut t);
        assert_eq!(t.due_count(), left);
    }
    assert_eq!(asked, HashSet::from(lines));
}

#[test]
fn restarting_a_review_keeps_the_line_and_practise_leaves_the_reviews() {
    let (mut t, _file) = trainer();
    practised(&mut t, &[(3, 4)]);
    t.set_now(NOW + DAY);
    t.review();
    answer(&mut t);
    for _ in 0..20 {
        t.practise();
        assert_eq!((t.opening, t.line, t.reviewing()), (3, 4, true));
    }
    assert_eq!(t.due_count(), 1); // nothing was decided yet
    finish(&mut t);
    t.practise();
    assert!(!t.reviewing());
}

#[test]
fn nothing_due_explains_reviews_and_leaves_the_board_alone() {
    let (mut t, _file) = trainer();
    t.practise();
    answer(&mut t);
    let moves = t.move_list();
    t.review();
    assert!(t.message().starts_with("Nothing to review yet."));
    assert_eq!(t.move_list(), moves);
}

#[test]
fn results_of_lines_no_longer_in_the_book_are_kept() {
    let (mut t, file) = trainer();
    t.file.log.record("white:a4,a5", true, NOW);
    t.practise();
    finish(&mut t);
    let t = file.open(NOW + DAY);
    assert!(t.file.log.get("white:a4,a5").is_some());
    assert_eq!(t.due_count(), 1);
}
