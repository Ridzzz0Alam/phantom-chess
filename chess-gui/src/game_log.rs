//! Accuracy of the player's reviewed games, for the progress page. Kept in a small
//! text file without anybody's name:
//!
//! ```text
//! phantom-chess games 1
//! 9f86d081884c7d65 2026.12.20 734 lost 1798300000
//! end 1
//! ```
//!
//! After a number made from the moves: the date of the game (`-` if unknown), the
//! accuracy in tenths of a percent, the result, and when it was reviewed (Unix time).

use crate::progress_file::{Progress, ProgressFile};
use std::collections::BTreeMap;
use std::fmt::Write as _;

const HEADER: &str = "phantom-chess games 1";

/// What is kept about a reviewed game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameRecord {
    /// When it was played, such as `2026.12.20`; empty if unknown.
    pub date: String,
    /// Accuracy in tenths of a percent.
    pub accuracy: u32,
    /// `won`, `lost`, `draw` or `unfinished`.
    pub result: String,
    /// When it was reviewed (Unix time in seconds).
    pub reviewed: u64,
}

/// All reviewed games.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GameLog {
    records: BTreeMap<u64, GameRecord>,
}

/// A [`GameLog`] together with the file it is kept in.
pub type GameFile = ProgressFile<GameLog>;

/// A number that stands for a game: the same moves on the same date give the same
/// one (FNV-1a, which will never change, unlike the standard library's hash).
pub fn game_id(date: &str, moves: &str) -> u64 {
    let bytes = date.bytes().chain(*b" ").chain(moves.bytes());
    bytes.fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

impl GameLog {
    /// Notes a game. False if exactly that is known already.
    pub fn record(&mut self, id: u64, record: GameRecord) -> bool {
        let old = self.records.get(&id);
        if old.is_some_and(|o| o.accuracy == record.accuracy && o.result == record.result) {
            return false;
        }
        self.records.insert(id, record);
        true
    }

    /// All games, oldest first.
    pub fn games(&self) -> Vec<&GameRecord> {
        let mut games: Vec<&GameRecord> = self.records.values().collect();
        games.sort_by_key(|g| (&g.date, g.reviewed));
        games
    }
}

impl Progress for GameLog {
    const WHAT: &str = "game review";

    fn to_text(&self) -> String {
        let mut text = format!("{HEADER}\n");
        for (id, r) in &self.records {
            let date = if r.date.is_empty() { "-" } else { &r.date };
            let _ = writeln!(
                text,
                "{id:016x} {date} {} {} {}",
                r.accuracy, r.result, r.reviewed
            );
        }
        let _ = writeln!(text, "end {}", self.records.len());
        text
    }

    fn parse(text: &str) -> Result<GameLog, usize> {
        let rows: Vec<&str> = text.lines().collect();
        if rows.first() != Some(&HEADER) {
            return Err(1);
        }
        let mut records = BTreeMap::new();
        for (i, row) in rows.iter().enumerate().skip(1) {
            if let Some(count) = row.strip_prefix("end ") {
                let complete = count.parse() == Ok(records.len()) && i + 1 == rows.len();
                return complete.then_some(GameLog { records }).ok_or(i + 1);
            }
            let (id, record) = parse_record(row).ok_or(i + 1)?;
            if records.insert(id, record).is_some() {
                return Err(i + 1); // the same game twice
            }
        }
        Err(rows.len() + 1) // no `end`: the file was cut off
    }
}

fn parse_record(row: &str) -> Option<(u64, GameRecord)> {
    let fields: Vec<&str> = row.split(' ').collect();
    let [id, date, accuracy, result, reviewed] = fields[..] else {
        return None;
    };
    let record = GameRecord {
        date: if date == "-" { "" } else { date }.to_string(),
        accuracy: accuracy.parse().ok().filter(|a| *a <= 1000)?,
        result: result.to_string(),
        reviewed: reviewed.parse().ok()?,
    };
    let known = ["won", "lost", "draw", "unfinished"].contains(&result);
    known.then_some((u64::from_str_radix(id, 16).ok()?, record))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(date: &str, accuracy: u32, reviewed: u64) -> GameRecord {
        GameRecord {
            date: date.into(),
            accuracy,
            result: "won".into(),
            reviewed,
        }
    }

    #[test]
    fn games_are_kept_in_order_and_only_once() {
        let mut log = GameLog::default();
        assert!(log.record(game_id("b", "e4"), game("2026.12.20", 800, 5)));
        assert!(log.record(game_id("a", "e4"), game("2026.12.10", 700, 9)));
        assert!(!log.record(game_id("a", "e4"), game("2026.12.10", 700, 99)));
        assert!(log.record(game_id("a", "e4 e5"), game("", 500, 1)));
        let accuracies: Vec<u32> = log.games().iter().map(|g| g.accuracy).collect();
        assert_eq!(accuracies, [500, 700, 800]);
        assert_eq!(GameLog::parse(&log.to_text()), Ok(log));
    }

    #[test]
    fn damaged_files_are_noticed() {
        let row = "00ff 2026.12.20 734 lost 9";
        for (text, line) in [
            ("".to_string(), 1),
            (format!("{HEADER}\n{row}\n"), 3),
            (format!("{HEADER}\n{row}\nend 3\n"), 3),
            (format!("{HEADER}\n{row}\n{row}\nend 2\n"), 3),
            (format!("{HEADER}\n00ff - 1001 lost 9\nend 1\n"), 2),
            (format!("{HEADER}\n00ff - 100 maybe 9\nend 1\n"), 2),
        ] {
            assert_eq!(GameLog::parse(&text), Err(line), "{text}");
        }
    }
}
