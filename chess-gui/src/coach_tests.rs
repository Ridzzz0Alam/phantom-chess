//! Unit tests for `coach.rs`, with the real engine and controller.

use super::*;
use crate::controller::Controller;
use chess_core::{ai, book};
use std::sync::atomic::AtomicBool;

/// White, coached, against a computer that never moves on its own.
struct Table {
    game: Controller,
    coach: Coach,
}

impl Table {
    fn new(fen: &str) -> Table {
        let mut table = Table {
            game: Controller::with_game(AnyGame::from_fen(fen).unwrap()),
            coach: Coach::new(book::openings().unwrap()),
        };
        table.game.set_vs_computer(true);
        table.follow();
        table
    }

    fn follow(&mut self) {
        self.coach.follow(self.game.game().unwrap(), Color::White);
    }

    fn play(&mut self, san: &str) {
        let mv = self.game.game().unwrap().position().parse_san(san).unwrap();
        self.game.play(mv);
        self.follow();
    }

    fn think(&mut self) {
        while let Some((position, depth)) = self.coach.job() {
            let info = ai::search(&position, depth, &AtomicBool::new(false));
            self.coach.answer(info);
        }
    }

    fn fen(&self) -> String {
        self.game.fen()
    }
}

const START: &str = chess_core::STARTPOS_FEN;
/// White is a queen up and can give it away.
const QUIET: &str = "6k1/5p1p/6p1/8/3Q4/8/5PPP/6K1 w - - 0 1";

#[test]
fn a_blunder_stops_the_computer_until_the_player_decides() {
    let mut t = Table::new(QUIET);
    let before = t.fen();
    t.think();
    assert!(!t.coach.holds_computer());
    t.play("Qh4");
    t.think();
    t.game
        .play_computer_move(Some(Move::try_from("g8g7").unwrap()));
    t.follow();
    t.play("Qh6+"); // the king takes it
    assert!(t.coach.holds_computer() && !t.coach.warned());
    t.think();
    assert!(t.coach.warned() && t.coach.holds_computer());
    let message = t.coach.message();
    assert!(message.contains("Kxh6"), "{message}");
    assert!(!message.contains("Better"), "{message}");
    assert_ne!(t.fen(), before);
}

#[test]
fn taking_back_returns_to_the_same_position_with_a_tip() {
    let mut t = Table::new(QUIET);
    let before = t.fen();
    t.play("Qg7+"); // hangs the queen
    t.think();
    assert!(t.coach.warned(), "{}", t.coach.message());
    assert!(t.coach.take_back());
    t.game.undo();
    t.follow();
    assert_eq!(t.fen(), before);
    assert!(!t.coach.holds_computer());
    assert!(t.coach.message().contains("Tip:"));
    // The position is known already, so the next check is quick.
    assert_eq!(t.coach.job(), None);
}

#[test]
fn playing_on_lets_the_computer_answer_and_names_the_better_move() {
    let mut t = Table::new(QUIET);
    t.play("Qg7+");
    t.think();
    t.coach.play_on();
    assert!(!t.coach.holds_computer() && !t.coach.warned());
    assert!(t.coach.message().starts_with("You kept Qg7+."));
    // The remark stays while the player thinks about the next move.
    t.game
        .play_computer_move(Some(Move::try_from("g8g7").unwrap()));
    t.follow();
    assert!(t.coach.message().starts_with("You kept Qg7+."));
}

#[test]
fn a_missed_chance_is_not_given_away() {
    let mut t = Table::new("6k1/5ppp/8/8/8/8/5PPP/R5K1 w - - 0 1");
    t.play("h3"); // Ra8 is mate
    t.think();
    assert!(t.coach.warned());
    let message = t.coach.message();
    assert!(message.contains("checkmate in one"), "{message}");
    assert!(!message.contains("Ra8"), "{message}");
}

#[test]
fn stalemate_is_caught_although_the_game_is_over() {
    let mut t = Table::new("k7/8/8/1Q6/8/8/8/K7 w - - 0 1");
    t.play("Qb6");
    assert!(t.game.game().unwrap().is_over());
    t.think();
    assert!(t.coach.warned());
    assert!(t.coach.message().contains("stalemate"));
    assert!(t.coach.take_back());
    t.game.undo();
    t.follow();
    assert!(t.coach.can_hint());
}

#[test]
fn book_moves_are_praised_without_waiting() {
    let mut t = Table::new(START);
    t.play("e4");
    assert!(!t.coach.holds_computer());
    assert!(t.coach.message().starts_with("e4 is a book move."));
}

#[test]
fn hints_name_the_piece_and_then_the_move() {
    let mut t = Table::new("6k1/5ppp/8/8/8/8/5PPP/R5K1 w - - 0 1");
    t.coach.hint();
    assert!(t.coach.message().starts_with("Let me look"));
    t.think();
    assert!(t.coach.message().contains("rook on a1"));
    assert!(!t.coach.message().contains("Ra8"));
    t.coach.hint();
    assert!(t.coach.message().contains("Ra8#"));
    assert!(!t.coach.can_hint());
}

#[test]
fn undo_and_a_new_game_are_followed() {
    let mut t = Table::new(QUIET);
    t.play("Qe4");
    assert!(t.coach.holds_computer());
    t.game.undo();
    t.follow();
    assert!(!t.coach.holds_computer() && t.coach.can_hint());
    assert_eq!(t.coach.message(), ASK);
    t.game.new_game();
    t.follow();
    assert_eq!(t.coach.job().unwrap().0, Position::startpos());
}

#[test]
fn the_end_of_the_game_is_announced() {
    let mut t = Table::new("6k1/5ppp/8/8/8/8/5PPP/R5K1 w - - 0 1");
    t.play("Ra8");
    assert!(!t.coach.holds_computer());
    assert!(t.coach.message().contains("Well played"));
    let mut t = Table::new("r5k1/5ppp/8/8/8/8/5PPP/6K1 w - - 0 1");
    t.play("h3");
    t.think();
    t.coach.play_on();
    t.game
        .play_computer_move(Some(Move::try_from("a8a1").unwrap()));
    t.follow();
    assert!(!t.coach.message().is_empty());
}
