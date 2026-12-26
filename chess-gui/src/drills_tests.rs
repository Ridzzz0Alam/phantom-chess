//! Unit tests for `drills.rs`: every drill can be done, and slips are caught.

use super::*;
use crate::games::analysis::after;
use std::fs;
use std::sync::OnceLock;

fn table() -> &'static EndgameTable {
    static TABLE: OnceLock<EndgameTable> = OnceLock::new();
    TABLE.get_or_init(EndgameTable::build)
}

fn temp_file(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("phantom-drills-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir.join("endgames.txt")
}

fn trainer(tag: &str, id: &str) -> DrillTrainer {
    let mut t = DrillTrainer::new(table(), temp_file(tag), 0);
    t.choose(DRILLS.iter().position(|d| d.id == id).unwrap());
    t
}

fn play(t: &mut DrillTrainer, mv: &str) {
    let mv = Move::try_from(mv).unwrap();
    t.click(mv.from);
    t.click(mv.to);
    if t.promotion_pending() {
        t.promote(mv.promotion);
    }
}

fn best(t: &DrillTrainer) -> Move {
    let position = t.position().unwrap();
    match t.drill().goal {
        Goal::Hold => holding_move(table(), &position),
        _ => winning_move(table(), &position),
    }
    .unwrap()
}

/// Plays the best moves; returns how many.
fn solve(t: &mut DrillTrainer) -> usize {
    while !t.finished() {
        assert!(t.ply() < 200, "{} never ends", t.drill().id);
        let mv = best(t);
        play(t, &mv.to_string());
    }
    t.ply().div_ceil(2)
}

#[test]
fn every_position_of_every_drill_can_be_done_without_a_slip() {
    let mut t = trainer("all", "queen");
    for (index, drill) in DRILLS.iter().enumerate() {
        t.choose(index);
        for _ in drill.starts {
            let start = t.position().unwrap();
            assert!(!start.in_check(), "{}", drill.id);
            let moves = solve(&mut t);
            let limit = if drill.goal == Goal::Hold { 60 } else { 20 };
            assert!((2..=limit).contains(&moves), "{} {moves}", drill.id);
            assert!(t.message().contains("No mistakes"), "{}", t.message());
            t.next();
        }
        let runs = u32::try_from(drill.starts.len()).unwrap();
        let (clean, all, _) = t.record();
        assert_eq!((clean, all), (runs, runs), "{}", drill.id);
    }
    assert!(t.titles().iter().all(|title| title.starts_with('✓')));
}

#[test]
fn pawn_drills_start_with_a_decision() {
    for drill in &DRILLS {
        if drill.goal == Goal::Mate {
            continue;
        }
        for start in drill.starts {
            let position = Position::try_from(format!("{start} w - - 0 1").as_str()).unwrap();
            let good: Vec<Move> = position
                .legal_moves()
                .into_iter()
                .filter(|&mv| match drill.goal {
                    Goal::Hold => holds(table(), &after(&position, mv)),
                    _ => plies_to_win(table(), &after(&position, mv)).is_some(),
                })
                .collect();
            // Only the first escort position is a gentle one.
            let gentle = *start == DRILLS[3].starts[0];
            assert!(gentle || good.len() == 1, "{start}: {good:?}");
        }
    }
}

#[test]
fn a_slip_is_explained_and_taken_back() {
    let mut t = trainer("slip", "race");
    let start = t.position();
    play(&mut t, "h1g2");
    assert_eq!(t.position(), start);
    assert!(t.message().contains("square"), "{}", t.message());
    solve(&mut t);
    assert!(t.message().contains("without help"), "{}", t.message());
    assert_eq!(t.record(), (0, 1, None));
}

#[test]
fn stalemate_and_a_hanging_queen_are_named() {
    let mut t = trainer("stalemate", "queen");
    for (fen, mv, word) in [
        ("7k/8/8/6Q1/8/8/8/K7 w - - 0 1", "g5g6", "stalemate"),
        ("8/8/8/3k4/8/8/8/Q3K3 w - - 0 1", "a1d4", "take your queen"),
    ] {
        t.board = Controller::with_game(AnyGame::from_fen(fen).unwrap());
        play(&mut t, mv);
        assert!(t.message().contains(word), "{}", t.message());
        assert_eq!(t.position().unwrap(), Position::try_from(fen).unwrap());
    }
}

#[test]
fn going_in_circles_with_the_queen_is_a_draw_and_not_saved() {
    let mut t = trainer("circles", "queen");
    for _ in 0..60 {
        if t.finished() {
            break;
        }
        let position = t.position().unwrap();
        // Shuffle the king without giving anything away.
        let shuffle = position.legal_moves().into_iter().find(|&mv| {
            let king = position.piece_at(mv.from).unwrap().kind == PieceKind::King;
            king && plies_to_win(table(), &after(&position, mv)).is_some()
        });
        play(&mut t, &shuffle.unwrap().to_string());
    }
    assert!(t.finished());
    assert!(t.message().starts_with("A draw"), "{}", t.message());
    assert_eq!(t.record(), (0, 0, None));
    t.restart();
    assert!(!t.finished());
}

#[test]
fn hints_show_the_piece_then_the_move_and_cost_the_clean_run() {
    let mut t = trainer("hints", "opposition");
    t.hint();
    assert!(t.squares().iter().any(|v| v.selected));
    t.hint();
    assert_eq!(t.message(), "Play Kd6.");
    solve(&mut t);
    assert_eq!(t.record().0, 0);
}

#[test]
fn results_are_kept_and_the_first_new_drill_comes_up() {
    let mut t = trainer("kept", "queen");
    let first = t.position();
    let moves = solve(&mut t);
    assert_eq!(t.record(), (1, 1, u32::try_from(moves).ok()));
    let path = temp_file("other").with_file_name("endgames.txt");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, crate::progress_file::Progress::to_text(&t.file.log)).unwrap();
    let mut again = DrillTrainer::new(table(), path, 0);
    assert_eq!(again.drill().id, "rook");
    again.choose(0);
    assert_ne!(again.position(), first);
}
