//! Best Puzzle Rush scores, kept in a small text file:
//!
//! ```text
//! phantom-chess rush 1
//! 3min 14 6
//! 5min 21 2
//! end 2
//! ```
//!
//! After the mode's name: the best score and the number of runs.

use crate::progress_file::{Progress, ProgressFile};
use std::collections::BTreeMap;
use std::fmt::Write as _;

const HEADER: &str = "phantom-chess rush 1";

/// Best score and number of runs, by mode.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RushLog {
    records: BTreeMap<String, (u32, u32)>,
}

/// A [`RushLog`] together with the file it is kept in.
pub type RushFile = ProgressFile<RushLog>;

impl RushLog {
    /// The best score of a mode; 0 if it was never played.
    pub fn best(&self, mode: &str) -> u32 {
        self.records.get(mode).map_or(0, |r| r.0)
    }

    /// Notes a finished run; true if it beats every earlier one.
    pub fn record(&mut self, mode: &str, score: u32) -> bool {
        let (best, runs) = self.records.entry(mode.to_string()).or_default();
        let beaten = score > *best;
        *best = score.max(*best);
        *runs = runs.saturating_add(1);
        beaten
    }
}

impl Progress for RushLog {
    const WHAT: &str = "Puzzle Rush";

    fn to_text(&self) -> String {
        let mut text = format!("{HEADER}\n");
        for (mode, (best, runs)) in &self.records {
            let _ = writeln!(text, "{mode} {best} {runs}");
        }
        let _ = writeln!(text, "end {}", self.records.len());
        text
    }

    fn parse(text: &str) -> Result<RushLog, usize> {
        let rows: Vec<&str> = text.lines().collect();
        if rows.first() != Some(&HEADER) {
            return Err(1);
        }
        let mut records = BTreeMap::new();
        for (i, row) in rows.iter().enumerate().skip(1) {
            let fields: Vec<&str> = row.split(' ').collect();
            match fields[..] {
                ["end", count] => {
                    let complete = count.parse() == Ok(records.len()) && i + 1 == rows.len();
                    return complete.then_some(RushLog { records }).ok_or(i + 1);
                }
                [mode, best, runs] if !mode.is_empty() => {
                    let (Ok(best), Ok(runs)) = (best.parse(), runs.parse()) else {
                        return Err(i + 1);
                    };
                    if records.insert(mode.to_string(), (best, runs)).is_some() {
                        return Err(i + 1); // the same mode twice
                    }
                }
                _ => return Err(i + 1),
            }
        }
        Err(rows.len() + 1) // no `end`: the file was cut off
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn best_scores_survive_writing_and_reading() {
        let mut log = RushLog::default();
        assert!(log.record("3min", 5));
        assert!(!log.record("3min", 5));
        assert!(!log.record("5min", 0));
        assert_eq!((log.best("3min"), log.best("5min")), (5, 0));
        assert_eq!(RushLog::parse(&log.to_text()), Ok(log));
    }

    #[test]
    fn damaged_files_are_noticed() {
        for (text, line) in [
            ("nonsense", 1),
            ("phantom-chess rush 1\n3min 5 1\n", 3),
            ("phantom-chess rush 1\n3min five 1\nend 1\n", 2),
            ("phantom-chess rush 1\n3min 5 1\n3min 5 1\nend 2\n", 3),
            ("phantom-chess rush 1\n3min 5 1\nend 2\n", 3),
        ] {
            assert_eq!(RushLog::parse(text), Err(line), "{text}");
        }
    }
}
