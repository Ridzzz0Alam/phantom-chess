//! What the player has achieved in the puzzle trainer: rating, results and
//! which missed puzzles come back when. Kept in a small text file:
//!
//! ```text
//! phantom-chess puzzles 1
//! rating 618
//! 00sHx solved
//! 00sJ9 missed                  (and since learned in reviews)
//! 00tKq missed 2 1798300000     (waits 2 days, due at this Unix time)
//! end 3
//! ```
//!
//! The `end` line counts the puzzles, so a cut-off file is noticed.
//! [`ProgressFile`] keeps a file that cannot be understood.

use crate::progress_file::{Progress, ProgressFile, due_after};
use std::collections::BTreeMap;
use std::fmt::Write as _;

const HEADER: &str = "phantom-chess puzzles 1";
/// How the ids of puzzles from the player's own games start. They have no rating and
/// are left out of the totals.
pub const OWN_PREFIX: &str = "my-";
const START_RATING: u32 = 600;
/// A missed puzzle is dropped from review once it was solved after this wait.
const LONGEST_WAIT_DAYS: u32 = 8;

/// Result of the first try at a puzzle, and its review if it was missed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Record {
    solved: bool,
    review: Option<Review>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Review {
    wait_days: u32,
    /// Unix time in seconds.
    due: u64,
}

impl Review {
    fn after(wait_days: u32, now: u64) -> Review {
        Review {
            wait_days,
            due: due_after(wait_days, now),
        }
    }
}

/// Rating and results, by puzzle id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PuzzleLog {
    rating: u32,
    records: BTreeMap<String, Record>,
}

impl Default for PuzzleLog {
    fn default() -> PuzzleLog {
        PuzzleLog {
            rating: START_RATING,
            records: BTreeMap::new(),
        }
    }
}

impl PuzzleLog {
    /// The player's puzzle rating.
    pub fn rating(&self) -> u32 {
        self.rating
    }

    /// How many puzzles were tried, and how many of them solved at the first try.
    pub fn totals(&self) -> (usize, usize) {
        let rated = || self.records.iter().filter(|(id, _)| !is_own(id));
        (rated().count(), rated().filter(|(_, r)| r.solved).count())
    }

    /// Whether the puzzle has been tried before.
    pub fn tried(&self, id: &str) -> bool {
        self.records.contains_key(id)
    }

    /// When a missed puzzle was to come back, if that time has passed.
    pub fn due_since(&self, id: &str, now: u64) -> Option<u64> {
        let review = self.records.get(id)?.review?;
        (review.due <= now).then_some(review.due)
    }

    /// Days until a missed puzzle comes back, as last scheduled.
    pub fn wait_days(&self, id: &str) -> Option<u32> {
        Some(self.records.get(id)?.review?.wait_days)
    }

    /// Notes a result. The first try changes the rating (except for own puzzles); a
    /// later one only the review: solving it when it is due doubles the wait (1, 2, 4,
    /// 8 days), missing resets it. Solving it earlier changes nothing.
    pub fn record(&mut self, id: &str, puzzle_rating: u32, solved: bool, now: u64) {
        let missed = Some(Review::after(1, now));
        match self.records.get_mut(id) {
            None => {
                if !is_own(id) {
                    self.rating = self.rating_after(puzzle_rating, solved);
                }
                let review = if solved { None } else { missed };
                self.records
                    .insert(id.to_string(), Record { solved, review });
            }
            Some(record) if solved && record.review.is_some_and(|r| r.due > now) => {}
            Some(record) if solved => {
                record.review = record
                    .review
                    .map(|r| r.wait_days * 2)
                    .filter(|&days| days <= LONGEST_WAIT_DAYS)
                    .map(|days| Review::after(days, now));
            }
            Some(record) => record.review = missed,
        }
    }

    /// Elo: beating a hard puzzle earns more than an easy one. The first 20
    /// puzzles count double, to find the player's level quickly.
    fn rating_after(&self, puzzle_rating: u32, solved: bool) -> u32 {
        let k = if self.totals().0 < 20 { 40.0 } else { 20.0 };
        let gap = f64::from(puzzle_rating) - f64::from(self.rating);
        let expected = 1.0 / (1.0 + 10f64.powf(gap / 400.0));
        let score = if solved { 1.0 } else { 0.0 };
        let change = (k * (score - expected)).round() as i32;
        self.rating.saturating_add_signed(change).max(100)
    }
}

impl Progress for PuzzleLog {
    const WHAT: &str = "puzzle";

    fn to_text(&self) -> String {
        let mut text = format!("{HEADER}\nrating {}\n", self.rating);
        for (id, record) in &self.records {
            let result = if record.solved { "solved" } else { "missed" };
            let _ = write!(text, "{id} {result}");
            if let Some(r) = record.review {
                let _ = write!(text, " {} {}", r.wait_days, r.due);
            }
            text.push('\n');
        }
        let _ = writeln!(text, "end {}", self.records.len());
        text
    }

    fn parse(text: &str) -> Result<PuzzleLog, usize> {
        let rows: Vec<&str> = text.lines().collect();
        if rows.first() != Some(&HEADER) {
            return Err(1);
        }
        let rating = rows
            .get(1)
            .and_then(|r| r.strip_prefix("rating "))
            .and_then(|r| r.parse().ok())
            .ok_or(2usize)?;
        let mut records = BTreeMap::new();
        for (i, row) in rows.iter().enumerate().skip(2) {
            if let Some(count) = row.strip_prefix("end ") {
                let complete = count.parse() == Ok(records.len()) && i + 1 == rows.len();
                return if complete {
                    Ok(PuzzleLog { rating, records })
                } else {
                    Err(i + 1)
                };
            }
            let (id, record) = parse_record(row).ok_or(i + 1)?;
            if records.insert(id.to_string(), record).is_some() {
                return Err(i + 1); // the same puzzle twice
            }
        }
        Err(rows.len() + 1) // no `end`: the file was cut off
    }
}

fn is_own(id: &str) -> bool {
    id.starts_with(OWN_PREFIX)
}

fn parse_record(row: &str) -> Option<(&str, Record)> {
    let fields: Vec<&str> = row.split(' ').collect();
    let (id, result, review) = match fields[..] {
        [id, result] => (id, result, None),
        [id, result, days, due] => {
            let wait_days = days
                .parse()
                .ok()
                .filter(|d| (1..=LONGEST_WAIT_DAYS).contains(d))?;
            let due = due.parse().ok()?;
            (id, result, Some(Review { wait_days, due }))
        }
        _ => return None,
    };
    let solved = match result {
        "solved" => true,
        "missed" => false,
        _ => return None,
    };
    (!id.is_empty()).then_some((id, Record { solved, review }))
}

/// A [`PuzzleLog`] together with the file it is kept in.
pub type LogFile = ProgressFile<PuzzleLog>;

#[cfg(test)]
#[path = "puzzle_log_tests.rs"]
mod tests;
