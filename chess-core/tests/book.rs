//! Checks on the built-in opening book.

use chess_core::ai::search;
use chess_core::book::{Opening, openings};
use chess_core::{Color, Position};
use std::collections::HashSet;
use std::sync::atomic::AtomicBool;

fn is_learners_move(opening: &Opening, ply: usize) -> bool {
    ply.is_multiple_of(2) == (opening.side == Color::White)
}

#[test]
fn built_in_book_is_complete() {
    let book = openings().unwrap();
    assert!(book.len() >= 10);
    for o in &book {
        assert!(!o.idea.is_empty() && !o.seen.is_empty(), "{}", o.name);
        assert!(o.lines.len() >= 2, "{}", o.name);
        for l in &o.lines {
            assert!(
                l.weight > 0 && l.steps.len() >= 8,
                "{}: {}",
                o.name,
                l.title
            );
        }
    }
}

#[test]
fn every_learner_move_is_explained() {
    for o in openings().unwrap() {
        for l in &o.lines {
            for (ply, step) in l.steps.iter().enumerate() {
                assert!(
                    !is_learners_move(&o, ply) || !step.comment.is_empty(),
                    "{}: {}: {} has no comment",
                    o.name,
                    l.title,
                    step.san
                );
            }
        }
    }
}

/// The opponent chooses the line, so in the same position the learner must
/// never be expected to know which line it is.
#[test]
fn learner_has_one_answer_per_position() {
    for o in openings().unwrap() {
        for a in &o.lines {
            for b in &o.lines {
                let same = a.steps.iter().zip(&b.steps);
                let split = same.take_while(|(x, y)| x.mv == y.mv).count();
                if split < a.steps.len().min(b.steps.len()) {
                    assert!(
                        !is_learners_move(&o, split),
                        "{}: {:?} and {:?} differ at your move {}",
                        o.name,
                        a.title,
                        b.title,
                        a.steps[split].san
                    );
                } else {
                    assert_eq!(a, b, "{}: one line contains another", o.name);
                }
            }
        }
    }
}

/// The engine must not think a taught move is much worse than its own choice.
/// Shallow, so it catches hung pieces, not subtle errors.
#[test]
#[ignore = "slow: run with --release -- --ignored"]
fn taught_moves_are_not_blunders() {
    let book = openings().unwrap();
    let bad: Vec<String> = std::thread::scope(|scope| {
        let workers: Vec<_> = book
            .iter()
            .map(|o| scope.spawn(|| suspicious_moves(o)))
            .collect();
        workers
            .into_iter()
            .flat_map(|w| w.join().unwrap())
            .collect()
    });
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// Moves the shallow engine misjudges. In the Blackburne trap it wants 4. Nxe5,
/// which is exactly the mistake Black hopes for (4...Qg5 wins material).
const ENGINE_IS_WRONG: [(&str, &str); 1] = [("3...Nd4, the Blackburne trap", "Nxd4")];

fn suspicious_moves(o: &Opening) -> Vec<String> {
    let stop = AtomicBool::new(false);
    let mut bad = Vec::new();
    let mut seen = HashSet::new();
    for l in &o.lines {
        let mut pos = Position::startpos();
        for (ply, step) in l.steps.iter().enumerate() {
            let check = is_learners_move(o, ply)
                && seen.insert(pos.to_fen())
                && !ENGINE_IS_WRONG.contains(&(l.title.as_str(), step.san.as_str()));
            let best = check.then(|| search(&pos, 5, &stop));
            pos.make_move(step.mv).unwrap();
            if let Some(best) = best {
                let loss = best.score + search(&pos, 4, &stop).score;
                if loss > 120 {
                    bad.push(format!(
                        "{}: {}: {}. {} loses {loss} (engine: {:?})",
                        o.name,
                        l.title,
                        ply / 2 + 1,
                        step.san,
                        best.best_move.map(|m| m.to_string())
                    ));
                }
            }
        }
    }
    bad
}
