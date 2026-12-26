//! What the learner remembers of the opening lines, and when each line is due
//! for review. Kept in a small text file, one row per line of the book:
//!
//! ```text
//! phantom-chess openings 1
//! white:e4,e5,Nf3,Nc6 clean 5 3 4 1798300000 1797976000
//! black:e4,e5,Qh5 missed 1 0 1 1798040800 1797976000
//! end 2
//! ```
//!
//! After the side and moves: the latest result, all runs, clean runs, the wait in
//! days, when the line is due and when it was last practised (Unix times).
//! A line is known by its moves, so renaming it in the book keeps its progress.
//!
//! [`ReviewLog`] is the general form: other lessons keep their results the same way.

use crate::progress_file::{Progress, ProgressFile, due_after};
use chess_core::Color;
use chess_core::book::Line;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::marker::PhantomData;

/// The wait stops doubling here, so no line disappears for good.
const LONGEST_WAIT_DAYS: u32 = 64;

/// Results of one line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineRecord {
    /// Whether the latest run had no mistakes or hints: the line counts as learned.
    pub learned: bool,
    /// How often the line was practised.
    pub runs: u32,
    /// How many of those runs had no mistakes or hints.
    pub clean_runs: u32,
    /// Days between the last review and the next.
    pub wait_days: u32,
    /// When the line comes back (Unix time in seconds).
    pub due: u64,
    /// When it was last practised (Unix time in seconds).
    pub last: u64,
}

/// What a [`ReviewLog`] is about. Only a marker, so that results of different kinds
/// cannot be mixed up.
pub trait Subject: Default {
    /// First line of the file.
    const HEADER: &str;
    /// See [`Progress::WHAT`].
    const WHAT: &str;
    /// Whether `key` can name something of this kind.
    fn valid(key: &str) -> bool;
}

/// Marks results of opening lines.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Openings;

impl Subject for Openings {
    const HEADER: &str = "phantom-chess openings 1";
    const WHAT: &str = "opening";

    fn valid(key: &str) -> bool {
        key.strip_prefix("white:")
            .or_else(|| key.strip_prefix("black:"))
            .is_some_and(|moves| !moves.is_empty())
    }
}

/// Results of everything practised so far, by name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReviewLog<S> {
    records: BTreeMap<String, LineRecord>,
    subject: PhantomData<S>,
}

/// Results of the opening lines, by [`key`].
pub type LineLog = ReviewLog<Openings>;

/// A [`LineLog`] together with the file it is kept in.
pub type LineFile = ProgressFile<LineLog>;

/// What identifies a line: the learner's side and the moves.
pub fn key(side: Color, line: &Line) -> String {
    let side = match side {
        Color::White => "white",
        Color::Black => "black",
    };
    let moves: Vec<&str> = line.steps.iter().map(|s| s.san.as_str()).collect();
    format!("{side}:{}", moves.join(","))
}

impl<S> ReviewLog<S> {
    /// The results of a line, if it was ever practised.
    pub fn get(&self, key: &str) -> Option<&LineRecord> {
        self.records.get(key)
    }

    /// Notes a practice run. A mistake or hint brings the line back after 1 day. A
    /// clean run starts with 1 day too and doubles the wait at every review; between
    /// reviews it changes nothing, as repeating a line at once proves little.
    pub fn record(&mut self, key: &str, clean: bool, now: u64) {
        let before = self.records.get(key).copied();
        let (wait_days, due) = match before {
            Some(r) if clean && r.due > now => (r.wait_days, r.due),
            Some(r) if clean => {
                let days = (r.wait_days * 2).min(LONGEST_WAIT_DAYS);
                (days, due_after(days, now))
            }
            _ => (1, due_after(1, now)),
        };
        let (runs, clean_runs) = before.map_or((0, 0), |r| (r.runs, r.clean_runs));
        let record = LineRecord {
            learned: clean,
            runs: runs.saturating_add(1),
            clean_runs: clean_runs.saturating_add(u32::from(clean)),
            wait_days,
            due,
            last: now,
        };
        self.records.insert(key.to_string(), record);
    }
}

impl<S: Subject> Progress for ReviewLog<S> {
    const WHAT: &str = S::WHAT;

    fn to_text(&self) -> String {
        let mut text = format!("{}\n", S::HEADER);
        for (key, r) in &self.records {
            let result = if r.learned { "clean" } else { "missed" };
            let _ = writeln!(
                text,
                "{key} {result} {} {} {} {} {}",
                r.runs, r.clean_runs, r.wait_days, r.due, r.last
            );
        }
        let _ = writeln!(text, "end {}", self.records.len());
        text
    }

    fn parse(text: &str) -> Result<ReviewLog<S>, usize> {
        let rows: Vec<&str> = text.lines().collect();
        if rows.first() != Some(&S::HEADER) {
            return Err(1);
        }
        let mut records = BTreeMap::new();
        for (i, row) in rows.iter().enumerate().skip(1) {
            if let Some(count) = row.strip_prefix("end ") {
                let complete = count.parse() == Ok(records.len()) && i + 1 == rows.len();
                return if complete {
                    Ok(ReviewLog {
                        records,
                        subject: PhantomData,
                    })
                } else {
                    Err(i + 1)
                };
            }
            let (key, record) = parse_record(row)
                .filter(|(key, _)| S::valid(key))
                .ok_or(i + 1)?;
            if records.insert(key.to_string(), record).is_some() {
                return Err(i + 1); // the same line twice
            }
        }
        Err(rows.len() + 1) // no `end`: the file was cut off
    }
}

fn parse_record(row: &str) -> Option<(&str, LineRecord)> {
    let fields: Vec<&str> = row.split(' ').collect();
    let [key, result, runs, clean_runs, wait_days, due, last] = fields[..] else {
        return None;
    };
    let record = LineRecord {
        learned: match result {
            "clean" => true,
            "missed" => false,
            _ => return None,
        },
        runs: runs.parse().ok()?,
        clean_runs: clean_runs.parse().ok()?,
        wait_days: wait_days.parse().ok()?,
        due: due.parse().ok()?,
        last: last.parse().ok()?,
    };
    let sensible = record.clean_runs <= record.runs
        && record.runs > 0
        && (record.clean_runs > 0 || !record.learned)
        && record.wait_days.is_power_of_two()
        && record.wait_days <= LONGEST_WAIT_DAYS;
    sensible.then_some((key, record))
}

#[cfg(test)]
#[path = "line_log_tests.rs"]
mod tests;
