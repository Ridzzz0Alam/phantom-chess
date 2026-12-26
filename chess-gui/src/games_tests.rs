//! Unit tests for `games.rs` and its parts, with the real engine.

use super::*;
use chess_core::book::openings;
use chess_core::{ai, puzzle};
use std::sync::atomic::AtomicBool;

pub(super) const SCHOLARS_MATE: &str = "[White \"opponent\"]\n[Black \"learner\"]\n[Date \"2026.12.20\"]\n\n\
     1. e4 e5 2. Bc4 Nc6 3. Qh5 Nf6 4. Qxf7# 1-0\n";
pub(super) const HANGS_QUEEN: &str = "[White \"learner\"]\n[Black \"rival\"]\n[Date \"????.??.??\"]\n\n\
     1. e4 e5 2. Nf3 Nc6 3. d4 exd4 4. Nxd4 Nf6 5. Nc3 Bb4 6. Qg4 Nxg4 0-1\n";

pub(super) fn load(pgn: &str) -> GameReview {
    let mut g = GameReview::new(openings().unwrap());
    g.show_games(pgn::parse(pgn).unwrap());
    g
}

/// Runs the engine as the worker thread would.
pub(super) fn analyse(g: &mut GameReview) {
    let stop = AtomicBool::new(false);
    while let Some((position, depth)) = g.job() {
        g.answer(ai::search(&position, depth, &stop));
    }
}

/// Reviews a game for `side` and shows the first mistake.
fn first_mistake(pgn: &str, side: Color) -> GameReview {
    let mut g = load(pgn);
    g.choose_side(side);
    analyse(&mut g);
    g.next_mistake();
    g
}

/// The message for a mistake at the first move of a position.
fn explained(fen: &str, moves: &str) -> String {
    let side = if fen.contains(" w ") {
        Color::White
    } else {
        Color::Black
    };
    let g = first_mistake(&format!("[FEN \"{fen}\"]\n\n{moves} *"), side);
    assert_eq!((g.ply, g.mistakes().len()), (1, 1), "{}", g.message());
    g.message()
}

#[test]
fn the_player_is_the_name_in_every_game() {
    let mut g = load(&format!("{SCHOLARS_MATE}\n{HANGS_QUEEN}"));
    assert_eq!(
        g.titles(),
        ["2026.12.20  vs opponent, lost", "vs rival, lost"]
    );
    assert_eq!(g.side(), Some(Color::Black));
    assert_eq!(g.squares()[0].square.to_string(), "h1"); // seen from Black's side
    g.choose(1);
    assert_eq!(g.side(), Some(Color::White));
    // The name is remembered for the next file, even with a single game.
    g.show_games(pgn::parse(SCHOLARS_MATE).unwrap());
    assert_eq!(g.side(), Some(Color::Black));
}

#[test]
fn a_single_game_asks_for_the_side_before_judging_anyone() {
    let mut g = load(SCHOLARS_MATE);
    assert_eq!(g.side(), None);
    assert!(g.message().starts_with("Which side did you play?"));
    assert!(g.job().is_none() && g.puzzles().is_empty());
    g.choose_side(Color::Black);
    assert!(g.job().is_some());
    assert_eq!(g.titles(), ["2026.12.20  vs opponent, lost"]);
}

#[test]
fn a_blunder_into_mate_is_explained_with_the_book_move() {
    let mut g = first_mistake(SCHOLARS_MATE, Color::Black);
    assert_eq!(g.ply(), (6, 7));
    assert_eq!(
        g.summary(),
        "Left the book: 3... Nf6 · 1 blunder · 0 mistakes"
    );
    let message = g.message();
    assert!(message.starts_with("Nf6?? is a blunder.\nIt allows checkmate at once: Qxf7#."));
    assert!(message.contains("left your opening book; its move is g6."));
    assert_eq!(
        g.cells(),
        ["e4", "e5", "Bc4", "Nc6", "Qh5", "Nf6??", "Qxf7#"]
    );
    g.next_mistake(); // the only one: stays
    assert_eq!(g.ply().0, 6);
}

#[test]
fn only_the_players_own_mistakes_count() {
    let g = first_mistake(SCHOLARS_MATE, Color::White);
    assert!(g.mistakes().is_empty());
    g.message();
    assert_eq!(g.ply().0, 0);
}

#[test]
fn hanging_a_piece_is_explained() {
    let g = first_mistake(HANGS_QUEEN, Color::White);
    let message = g.message();
    assert!(message.starts_with("Qg4?? is a blunder.\nYou moved your queen to g4, where Nxg4"));
    let left = explained("r3k3/8/8/3b4/8/P1N5/8/4K2R w - - 0 1", "1. Nb5");
    assert!(
        left.contains("It leaves your rook on h1 unprotected: Bxh1"),
        "{left}"
    );
}

#[test]
fn stalemate_missed_mate_fork_and_bad_trade_are_explained() {
    let stalemate = explained("7k/8/8/6Q1/8/8/8/K7 w - - 0 1", "1. Qg6");
    assert!(stalemate.contains("This is stalemate"), "{stalemate}");
    let mate = explained("6k1/5ppp/8/8/8/8/5PPP/R5K1 w - - 0 1", "1. h3 h6");
    assert!(mate.contains("You missed checkmate: Ra8#!"), "{mate}");
    let fork = explained("r3k3/7p/8/3N4/8/8/8/4K3 b - - 0 1", "1... h6");
    assert!(
        fork.contains("Nc7+ attacks your king and the rook on a8"),
        "{fork}"
    );
    let trade = explained("4k3/8/2p5/3p4/8/8/8/3QK3 w - - 0 1", "1. Qxd5");
    assert!(trade.contains("You only got a pawn for it."), "{trade}");
}

#[test]
fn a_small_loss_is_not_given_as_the_reason_for_a_big_one() {
    // 6.Rf1 leads to 6...Qxe4+ and mate threats; the pawn on e4 is a detail.
    let pgn = "1. e4 e5 2. Nf3 Nc6 3. Bc4 Nd4 4. Nxe5 Qg5 5. Nxf7 Qxg2 6. Rf1 Qxe4+ *";
    let mut g = first_mistake(pgn, Color::White);
    g.go_to(11);
    let message = g.message();
    assert!(
        message.contains("Rf1??") && !message.contains("for free"),
        "{message}"
    );
}

#[test]
fn book_departures_name_who_left_and_what_to_play() {
    let text = |moves: &str, side| {
        let mut g = load(&format!("{moves} *"));
        g.choose_side(side);
        let d = g.review().unwrap().departure.clone().unwrap();
        (d.plies, d.text)
    };
    let (plies, me) = text("1. e4 e5 2. Nf3 Nc6 3. Bc4 Nf6 4. a3", Color::White);
    assert_eq!(plies, 6);
    assert!(
        me.contains("(Italian Game). You played a3; the book's move is d3."),
        "{me}"
    );
    let (plies, _) = text("1. e4 e5 2. Nf3 Nc6 3. d4 exd4", Color::White);
    assert_eq!(plies, 6, "the Scotch is in the book too");
    let (plies, them) = text("1. e4 a6 2. d4", Color::White);
    assert_eq!(plies, 1);
    assert!(
        them.starts_with("Your opponent left the opening book with a6"),
        "{them}"
    );
    let (_, whole) = text("1. e4 e5", Color::White);
    assert!(whole.starts_with("The whole game followed your opening book"));
    // Another move order that reaches a position of the book counts as book.
    let (plies, _) = text("1. Nf3 Nc6 2. e4 e5 3. Bc4 Nf6 4. a3", Color::White);
    assert_eq!(plies, 6);
    let mut g = load("[FEN \"4k3/8/8/8/8/8/8/4KQ2 w - - 0 1\"]\n\n1. Qf2 *");
    g.choose_side(Color::White);
    assert!(g.review().unwrap().departure.is_none());
}

#[test]
fn stepping_and_clicking_moves() {
    let mut g = load(SCHOLARS_MATE);
    g.back();
    assert_eq!((g.ply(), g.current_cell()), ((0, 7), None));
    g.go_to_cell(4);
    assert_eq!(g.last_move().unwrap(), (Move::try_from("d1h5").unwrap(), 5));
    assert_eq!(g.current_cell(), Some(4));
    for _ in 0..9 {
        g.next();
    }
    assert_eq!(g.ply(), (7, 7));
    // If Black moves first, the table starts with an empty cell for White.
    let mut g = load("[FEN \"4k3/8/8/8/8/8/8/4KQ2 b - - 0 1\"]\n\n1... Kd7 2. Qf5+ *");
    assert_eq!(g.cells(), ["…", "Kd7", "Qf5+"]);
    g.go_to_cell(1);
    assert_eq!((g.ply().0, g.current_cell()), (1, Some(1)));
}

#[test]
fn a_game_that_repeats_moves_can_be_shown_to_the_end() {
    let shuffle = "Nf3 Nf6 Ng1 Ng8 ".repeat(4);
    let mut g = load(&format!("{shuffle} e4 *"));
    g.go_to(17);
    assert_eq!(g.last_move().unwrap().0.to_string(), "e2e4");
}

#[test]
fn problems_with_files_are_explained() {
    let dir = std::env::temp_dir().join(format!("phantom-games-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let mut g = load(SCHOLARS_MATE);
    g.open(&dir.join("missing.pgn"));
    assert!(g.message().starts_with("Cannot read missing.pgn"));
    let empty = dir.join("empty.pgn");
    fs::write(&empty, "hello\u{0}").unwrap();
    fs::write(&empty, "[White \"a\"]\n").unwrap();
    g.open(&empty);
    assert_eq!(g.message(), "There are no chess games in empty.pgn.");
    assert!(g.has_game()); // the earlier game is still there
    g.next();
    assert!(!g.message().contains("empty.pgn"));
    let latin1 = dir.join("latin1.pgn");
    fs::write(&latin1, b"[White \"Jos\xe9\"]\n\n1. e4 *").unwrap();
    g.open(&latin1);
    assert!(g.has_game() && g.message().starts_with("Which side"));
    g.show_games(pgn::parse("1. e5 *\n\n1. d4 *").unwrap());
    assert_eq!(
        g.message(),
        "This game cannot be shown: 1. e5 is not a legal move."
    );
    assert!(!g.has_game() && g.cells().is_empty());
    g.next();
    g.choose(1);
    assert!(g.has_game());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn mistakes_become_puzzles_with_the_games_moves() {
    let g = first_mistake(SCHOLARS_MATE, Color::Black);
    let puzzles = g.puzzles();
    assert_eq!(puzzles.len(), 1);
    let p = &puzzles[0];
    assert_eq!(
        (p.opponent.to_string(), p.played.to_string()),
        ("d1h5".into(), "g8f6".into())
    );
    assert_eq!(p.best.to_string(), "g7g6"); // the book's move, though others are as good
    assert!(!p.accepted.is_empty() && !p.accepted.contains(&p.best));
    assert!(!p.accepted.contains(&p.played));
    assert!(
        p.note
            .starts_with("Your game of 2026.12.20: Nf6?? is a blunder.")
    );
    // The file on disk must not contain anybody's name.
    assert!(!p.note.contains("learner") && !p.note.contains("opponent\""));
}

/// The claim in `games/analysis.rs`: every puzzle starts with a known mistake, and
/// its solution starts with a good move.
#[test]
#[ignore = "slow: about 10 s in release mode"]
fn engine_recognises_known_mistakes_and_good_moves() {
    let puzzles = puzzle::puzzles().unwrap();
    let sample: Vec<_> = puzzles.iter().step_by(18).collect();
    let threads = 6;
    let flagged = |start: &Position, mv: Move| {
        let game = Replay {
            positions: vec![start.clone(), analysis::after(start, mv)],
            moves: vec![mv],
        };
        let mut a = Analysis::new(game, start.side_to_move(), 0, Vec::new());
        let stop = AtomicBool::new(false);
        // The search for alternatives does not matter here.
        while let Some((position, depth)) = a.job().filter(|_| !a.found_one()) {
            a.answer(ai::search(&position, depth, &stop));
        }
        a.found_one()
    };
    let (caught, wrong) = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|t| {
                let part: Vec<_> = sample.iter().skip(t).step_by(threads).collect();
                scope.spawn(move || {
                    part.iter().fold((0, 0), |(caught, wrong), p| {
                        let start = Position::try_from(p.start.as_str()).unwrap();
                        let next = analysis::after(&start, p.moves[0]);
                        (
                            caught + usize::from(flagged(&start, p.moves[0])),
                            wrong + usize::from(flagged(&next, p.moves[1])),
                        )
                    })
                })
            })
            .collect();
        workers.into_iter().fold((0, 0), |(a, b), w| {
            let (caught, wrong) = w.join().unwrap();
            (a + caught, b + wrong)
        })
    });
    println!(
        "caught {caught}, wrongly flagged {wrong}, of {}",
        sample.len()
    );
    assert!(
        caught * 100 >= sample.len() * 70,
        "{caught} of {}",
        sample.len()
    );
    assert!(
        wrong * 100 <= sample.len() * 3,
        "{wrong} of {}",
        sample.len()
    );
}
