//! Results of the endgame drills, kept in a small text file:
//!
//! ```text
//! phantom-chess endgames 1
//! queen 5 3 12
//! hold 1 0 -
//! end 2
//! ```
//!
//! After the drill's name: finished runs, runs without a slip or hint, and the
//! fewest moves of a successful clean run (`-` if there is none).

use crate::progress_file::{Progress, ProgressFile};
use std::collections::BTreeMap;
use std::fmt::Write as _;

const HEADER: &str = "phantom-chess endgames 1";

/// Results of one drill.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DrillRecord {
    /// Finished runs.
    pub runs: u32,
    /// Runs without a slip or hint.
    pub clean_runs: u32,
    /// Fewest moves of a clean run.
    pub best: Option<u32>,
}

/// Results by drill name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DrillLog {
    records: BTreeMap<String, DrillRecord>,
}

/// A [`DrillLog`] together with the file it is kept in.
pub type DrillFile = ProgressFile<DrillLog>;

impl DrillLog {
    /// The results of a drill; all zero if it was never finished.
    pub fn get(&self, id: &str) -> DrillRecord {
        self.records.get(id).copied().unwrap_or_default()
    }

    /// Notes a finished run; true if it is a new best.
    pub fn record(&mut self, id: &str, clean: bool, moves: u32) -> bool {
        let record = self.records.entry(id.to_string()).or_default();
        record.runs = record.runs.saturating_add(1);
        if !clean {
            return false;
        }
        record.clean_runs = record.clean_runs.saturating_add(1);
        let better = record.best.is_some_and(|best| moves < best);
        if better || record.best.is_none() {
            record.best = Some(moves);
        }
        better
    }
}

impl Progress for DrillLog {
    const WHAT: &str = "endgame";

    fn to_text(&self) -> String {
        let mut text = format!("{HEADER}\n");
        for (id, r) in &self.records {
            let best = r.best.map_or_else(|| "-".into(), |b| b.to_string());
            let _ = writeln!(text, "{id} {} {} {best}", r.runs, r.clean_runs);
        }
        let _ = writeln!(text, "end {}", self.records.len());
        text
    }

    fn parse(text: &str) -> Result<DrillLog, usize> {
        let rows: Vec<&str> = text.lines().collect();
        if rows.first() != Some(&HEADER) {
            return Err(1);
        }
        let mut records = BTreeMap::new();
        for (i, row) in rows.iter().enumerate().skip(1) {
            if let Some(count) = row.strip_prefix("end ") {
                let complete = count.parse() == Ok(records.len()) && i + 1 == rows.len();
                return complete.then_some(DrillLog { records }).ok_or(i + 1);
            }
            let (id, record) = parse_record(row).ok_or(i + 1)?;
            if records.insert(id.to_string(), record).is_some() {
                return Err(i + 1); // the same drill twice
            }
        }
        Err(rows.len() + 1) // no `end`: the file was cut off
    }
}

fn parse_record(row: &str) -> Option<(&str, DrillRecord)> {
    let fields: Vec<&str> = row.split(' ').collect();
    let [id, runs, clean_runs, best] = fields[..] else {
        return None;
    };
    let record = DrillRecord {
        runs: runs.parse().ok()?,
        clean_runs: clean_runs.parse().ok()?,
        best: match best {
            "-" => None,
            moves => Some(moves.parse().ok()?),
        },
    };
    let sensible = !id.is_empty()
        && record.runs > 0
        && record.clean_runs <= record.runs
        && record.best.is_some() == (record.clean_runs > 0);
    sensible.then_some((id, record))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn results_survive_writing_and_reading() {
        let mut log = DrillLog::default();
        assert!(!log.record("queen", true, 14));
        assert!(!log.record("queen", false, 3));
        assert!(log.record("queen", true, 12));
        assert!(!log.record("queen", true, 13));
        log.record("hold", false, 9);
        let queen = log.get("queen");
        assert_eq!((queen.runs, queen.clean_runs, queen.best), (4, 3, Some(12)));
        assert_eq!(log.get("hold").best, None);
        assert_eq!(log.get("rook"), DrillRecord::default());
        assert_eq!(DrillLog::parse(&log.to_text()), Ok(log));
    }

    #[test]
    fn damaged_files_are_noticed() {
        for (text, line) in [
            ("", 1),
            ("phantom-chess endgames 1\nqueen 5 3 12\n", 3),
            ("phantom-chess endgames 1\nqueen 5 3 12\nend 2\n", 3),
            ("phantom-chess endgames 1\nqueen 3 5 12\nend 1\n", 2),
            ("phantom-chess endgames 1\nqueen 3 1 -\nend 1\n", 2),
            (
                "phantom-chess endgames 1\nqueen 1 1 9\nqueen 1 1 9\nend 2\n",
                3,
            ),
        ] {
            assert_eq!(DrillLog::parse(text), Err(line), "{text}");
        }
    }
}
