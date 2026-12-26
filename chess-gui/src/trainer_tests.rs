//! Unit tests for `trainer.rs`.

use super::*;
use chess_core::book::openings;

fn trainer() -> Trainer {
    Trainer::new(openings().unwrap(), 42).unwrap()
}

fn choose(t: &mut Trainer, name: &str) {
    let index = t.opening_names().iter().position(|n| n == name).unwrap();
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
    assert!(Trainer::new(Vec::new(), 1).is_none());
}

#[test]
fn study_steps_forward_and_back_with_explanations() {
    let mut t = trainer();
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
    let mut t = trainer();
    t.click(sq("e2"));
    t.click(sq("e4"));
    assert!(t.history().is_empty());
}

#[test]
fn every_line_can_be_practised_to_the_end() {
    let mut t = trainer();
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
    let mut t = trainer();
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
    let mut t = trainer();
    t.practise();
    t.click(sq("e2"));
    t.click(sq("e5"));
    assert!(t.message().contains("not a legal move"), "{}", t.message());
    assert_eq!(t.mistakes, 0);
}

#[test]
fn hint_highlights_the_piece_then_names_the_move() {
    let mut t = trainer();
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
    let mut t = trainer();
    choose(&mut t, "Black: against 1.d4");
    assert_eq!(t.squares()[0].square, sq("h1"));
    t.practise();
    assert!(t.message().starts_with("White plays d4."));
    answer(&mut t);
    assert_eq!(t.history().len(), 3);
}

#[test]
fn simulated_opponent_varies_and_prefers_common_lines() {
    let mut t = trainer();
    let mut counts = vec![0u32; t.current().lines.len()];
    for _ in 0..2000 {
        counts[t.pick_line()] += 1;
    }
    assert!(counts.iter().all(|&n| n > 0), "{counts:?}");
    assert!(counts[0] > counts[1] && counts[1] > counts[4], "{counts:?}");
    // A line practised cleanly comes up less often.
    t.clean_runs[0][0] = 5;
    let again = (0..2000).filter(|_| t.pick_line() == 0).count();
    assert!(again < counts[0] as usize / 2);
}
