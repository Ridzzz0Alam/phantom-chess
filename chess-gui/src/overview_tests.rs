//! Unit tests for `overview.rs`.

use super::*;
use crate::game_log::GameRecord;
use chess_core::book::openings;

const DAY: u64 = 86_400;

fn empty() -> Logs {
    Logs {
        lines: LineLog::default(),
        puzzles: PuzzleLog::default(),
        rush: RushLog::default(),
        drills: DrillLog::default(),
        games: GameLog::default(),
    }
}

#[test]
fn days_become_dates() {
    for (day, text) in [
        (0, "1970.01.01"),
        (11_016, "2000.02.29"),
        (11_017, "2000.03.01"),
        (20_813, "2026.12.26"),
        (20_819, "2027.01.01"),
    ] {
        assert_eq!(date(day), text);
    }
}

#[test]
fn a_new_player_has_empty_charts_and_no_achievements() {
    let o = Overview::new(&openings().unwrap(), &empty());
    assert!(o.rating.points.is_empty() && o.accuracy.points.is_empty());
    assert!(o.achievements.iter().all(|a| !a.reached()));
    assert!(o.tiles[0].value.starts_with("0 / "));
}

#[test]
fn results_show_up_in_tiles_charts_and_achievements() {
    let book = openings().unwrap();
    let mut logs = empty();
    for line in &book[0].lines {
        logs.lines.record(&key(book[0].side, line), true, 0);
    }
    for i in 0..40 {
        logs.puzzles.record(&format!("p{i}"), 700, true, i * DAY);
    }
    logs.rush.record("5min", 12);
    logs.drills.record("queen", true, 9);
    logs.games.record(
        1,
        GameRecord {
            date: "2026.12.20".into(),
            accuracy: 734,
            result: "lost".into(),
            reviewed: 0,
        },
    );
    let o = Overview::new(&book, &logs);
    let reached: Vec<&str> = o
        .achievements
        .iter()
        .filter(|a| a.reached())
        .map(|a| a.title)
        .collect();
    assert_eq!(
        reached,
        ["First steps", "Well read", "Sharp eye", "Quick thinker"]
    );
    assert_eq!(o.rating.points.len(), SHOWN);
    assert_eq!(o.rating.latest, logs.puzzles.rating().to_string());
    assert_eq!(o.rating.to, "1970.02.09");
    assert!(o.rating.points.iter().all(|p| (0.0..=1.0).contains(&p.0)));
    assert!((3..=6).contains(&o.rating.ticks.len()));
    assert_eq!(o.accuracy.points[0].1, "2026.12.20: 73.4%, lost");
    assert_eq!(o.tiles[4].value, "1 / 7");
}
