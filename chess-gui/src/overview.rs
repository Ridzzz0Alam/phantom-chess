//! The progress page: what the player has achieved everywhere, read from the results
//! files (every screen saves at once, so they are up to date). Slint-free.

use crate::drill_log::{DrillFile, DrillLog};
use crate::drills;
use crate::game_log::{GameFile, GameLog};
use crate::line_log::{LineFile, LineLog, key};
use crate::puzzle_log::{LogFile, PuzzleLog};
use crate::rush_log::{RushFile, RushLog};
use chess_core::book::Opening;
use std::path::Path;

/// Points shown in a chart at most: the latest ones.
const SHOWN: usize = 30;

/// A headline number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tile {
    pub value: String,
    pub label: &'static str,
}

/// A line chart; positions go from 0 (left, bottom) to 1.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chart {
    /// Height and what to say about each point, from left to right.
    pub points: Vec<(f32, String)>,
    /// Heights of the grid lines and their labels.
    pub ticks: Vec<(f32, String)>,
    /// The latest value.
    pub latest: String,
    /// First and last date.
    pub from: String,
    pub to: String,
}

/// Something to aim for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Achievement {
    pub title: &'static str,
    pub task: &'static str,
    pub done: u32,
    pub goal: u32,
}

impl Achievement {
    pub fn reached(&self) -> bool {
        self.done >= self.goal
    }
}

/// Everything on the page.
#[derive(Clone, Debug, PartialEq)]
pub struct Overview {
    pub tiles: Vec<Tile>,
    pub rating: Chart,
    pub accuracy: Chart,
    pub achievements: Vec<Achievement>,
    /// Problems with results files, or empty.
    pub warning: String,
}

struct Logs {
    lines: LineLog,
    puzzles: PuzzleLog,
    rush: RushLog,
    drills: DrillLog,
    games: GameLog,
}

impl Overview {
    /// Reads the results in `dir`.
    pub fn read(book: &[Opening], dir: &Path, now: u64) -> Overview {
        let (lines, w1) = LineFile::open(dir.join("training.txt"), now);
        let (puzzles, w2) = LogFile::open(dir.join("puzzles.txt"), now);
        let (rush, w3) = RushFile::open(dir.join("rush.txt"), now);
        let (drills, w4) = DrillFile::open(dir.join("endgames.txt"), now);
        let (games, w5) = GameFile::open(dir.join("games.txt"), now);
        let warnings: Vec<String> = [w1, w2, w3, w4, w5].into_iter().flatten().collect();
        let logs = Logs {
            lines: lines.log,
            puzzles: puzzles.log,
            rush: rush.log,
            drills: drills.log,
            games: games.log,
        };
        Overview {
            warning: warnings.join("\n"),
            ..Overview::new(book, &logs)
        }
    }

    fn new(book: &[Opening], logs: &Logs) -> Overview {
        let learned_in = |o: &Opening| {
            let learned = |line| {
                logs.lines
                    .get(&key(o.side, line))
                    .is_some_and(|r| r.learned)
            };
            o.lines.iter().filter(|line| learned(line)).count()
        };
        let lines: usize = book.iter().map(|o| o.lines.len()).sum();
        let learned: usize = book.iter().map(learned_in).sum();
        let whole = book.iter().filter(|o| learned_in(o) == o.lines.len());
        let whole = whole.count();
        let (_, solved) = logs.puzzles.totals();
        let (mastered, drills) = drills::mastered(&logs.drills);
        let rush = logs.rush.best("3min").max(logs.rush.best("5min"));
        let games = logs.games.games();
        let best_accuracy = games.iter().map(|g| g.accuracy / 10).max().unwrap_or(0);

        let tile = |value: String, label| Tile { value, label };
        let goal = |title, task, done: usize, goal| Achievement {
            title,
            task,
            done: u32::try_from(done).unwrap_or(u32::MAX).min(goal),
            goal,
        };
        let number = |n: u32| usize::try_from(n).unwrap_or(usize::MAX);
        Overview {
            tiles: vec![
                tile(format!("{learned} / {lines}"), "Opening lines learned"),
                tile(logs.puzzles.rating().to_string(), "Puzzle rating"),
                tile(solved.to_string(), "Puzzles solved first try"),
                tile(rush.to_string(), "Best Puzzle Rush"),
                tile(format!("{mastered} / {drills}"), "Endgames mastered"),
            ],
            rating: rating_chart(&logs.puzzles.history()),
            accuracy: accuracy_chart(&logs.games),
            achievements: vec![
                goal("First steps", "Learn an opening line", learned, 1),
                goal("Well read", "Learn a whole opening", whole, 1),
                goal("Book worm", "Learn 25 opening lines", learned, 25),
                goal("Sharp eye", "Solve 25 puzzles", solved, 25),
                goal("Tactician", "Solve 200 puzzles", solved, 200),
                goal(
                    "Club player",
                    "Puzzle rating 1000",
                    number(logs.puzzles.rating()),
                    1000,
                ),
                goal("Quick thinker", "Solve 10 in one Rush", number(rush), 10),
                goal("Lightning", "Solve 25 in one Rush", number(rush), 25),
                goal("Finisher", "Master 2 endgames", mastered, 2),
                goal(
                    "Endgame expert",
                    "Master every endgame",
                    mastered,
                    drills as u32,
                ),
                goal("Honest look", "Review 5 of your games", games.len(), 5),
                goal(
                    "Precise",
                    "Play a game with 85% accuracy",
                    number(best_accuracy),
                    85,
                ),
            ],
            warning: String::new(),
        }
    }
}

fn latest<T>(items: &[T]) -> &[T] {
    &items[items.len().saturating_sub(SHOWN)..]
}

/// Rating at the end of each day with new puzzles.
fn rating_chart(history: &[(u64, u32)]) -> Chart {
    let days = latest(history);
    let (Some(first), Some(last)) = (days.first(), days.last()) else {
        return Chart::default();
    };
    // Round hundreds around all values, so the grid lines have clean numbers.
    let low = days.iter().map(|d| d.1).min().unwrap_or(0) / 100 * 100;
    let high = days.iter().map(|d| d.1).max().unwrap_or(0) / 100 * 100 + 100;
    let height = |rating: u32| (rating - low) as f32 / (high - low) as f32;
    let step = ((high - low) / 100).div_ceil(4) * 100;
    Chart {
        points: days
            .iter()
            .map(|&(day, rating)| (height(rating), format!("{}: {rating}", date(day))))
            .collect(),
        ticks: (low..=high)
            .step_by(step as usize)
            .map(|rating| (height(rating), rating.to_string()))
            .collect(),
        latest: last.1.to_string(),
        from: date(first.0),
        to: date(last.0),
    }
}

/// Accuracy of each reviewed game, by date.
fn accuracy_chart(log: &GameLog) -> Chart {
    let games = log.games();
    let games = latest(&games);
    let (Some(first), Some(last)) = (games.first(), games.last()) else {
        return Chart::default();
    };
    let percent = |tenths: u32| format!("{}.{}%", tenths / 10, tenths % 10);
    let day = |date: &str| {
        if date.is_empty() {
            "No date".into()
        } else {
            date.to_string()
        }
    };
    Chart {
        points: games
            .iter()
            .map(|g| {
                let about = format!("{}: {}, {}", day(&g.date), percent(g.accuracy), g.result);
                (g.accuracy as f32 / 1000.0, about)
            })
            .collect(),
        ticks: [0, 25, 50, 75, 100]
            .into_iter()
            .map(|p| (p as f32 / 100.0, format!("{p}%")))
            .collect(),
        latest: percent(last.accuracy),
        from: day(&first.date),
        to: day(&last.date),
    }
}

/// The date of a day counted from 1 January 1970, such as `2026.12.26` (the method
/// is Howard Hinnant's "civil from days").
fn date(day: u64) -> String {
    let shifted = day + 719_468;
    let (era, day) = (shifted / 146_097, shifted % 146_097);
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153; // from March
    let day = day - (153 * month + 2) / 5 + 1;
    let (month, next) = if month < 10 {
        (month + 3, 0)
    } else {
        (month - 9, 1)
    };
    format!("{}.{month:02}.{day:02}", era * 400 + year + next)
}

#[cfg(test)]
#[path = "overview_tests.rs"]
mod tests;
