//! Unit tests for `puzzle_log.rs`.

use super::*;
use std::fs;
use std::path::PathBuf;

const NOW: u64 = 1_798_000_000;
const DAY: u64 = 24 * 3600;

fn temp_file(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("phantom-log-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir.join("puzzles.txt")
}

fn sample() -> PuzzleLog {
    let mut log = PuzzleLog::default();
    log.record("aaa", 600, true, NOW);
    log.record("bbb", 700, false, NOW);
    log
}

#[test]
fn progress_survives_saving_and_reopening() {
    let path = temp_file("reopen");
    let (mut file, warning) = LogFile::open(path.clone(), NOW);
    assert_eq!(warning, None);
    file.log = sample();
    file.save().unwrap();
    file.log.record("ccc", 650, true, NOW);
    file.save().unwrap(); // replaces the existing file
    let (again, warning) = LogFile::open(path.clone(), NOW);
    assert_eq!(warning, None);
    assert_eq!(again.log, file.log);
    let _ = fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn damaged_file_is_kept_and_reported() {
    let path = temp_file("damaged");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    for bad in [&b"rubbish"[..], b"\xff\xfe\x00", b""] {
        fs::write(&path, bad).unwrap();
        let (file, warning) = LogFile::open(path.clone(), NOW);
        assert!(warning.unwrap().contains("damaged"));
        file.save().unwrap();
        // Each damaged file still exists somewhere, byte for byte.
        let kept = fs::read_dir(path.parent().unwrap())
            .unwrap()
            .any(|entry| fs::read(entry.unwrap().path()).unwrap() == bad);
        assert!(kept);
    }
    let _ = fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn unreadable_file_is_never_overwritten() {
    // A directory in the file's place cannot be read as a file.
    let path = temp_file("unreadable");
    fs::create_dir_all(&path).unwrap();
    let (file, warning) = LogFile::open(path.clone(), NOW);
    assert!(warning.unwrap().contains("not be saved"));
    assert!(file.save().is_err());
    assert!(path.is_dir());
    let _ = fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn every_cut_off_or_edited_file_is_noticed() {
    let text = sample().to_text();
    assert_eq!(PuzzleLog::parse(&text), Ok(sample()));
    // Only the final line break may be missing.
    for end in 0..text.len() - 1 {
        assert!(PuzzleLog::parse(&text[..end]).is_err(), "{end}");
    }
    let edits = [
        ("rating", "ratin"),
        ("missed 1", "missed 0"),
        ("solved", "lucky"),
        ("bbb", "aaa"),
        ("end 2\n", "end 2\nmore"),
    ];
    for (from, to) in edits {
        assert!(PuzzleLog::parse(&text.replace(from, to)).is_err(), "{to}");
    }
}

#[test]
fn rating_follows_first_tries_only() {
    let mut log = PuzzleLog::default();
    log.record("even", 600, true, NOW);
    assert_eq!(log.rating(), 620);
    log.record("even", 600, false, NOW);
    assert_eq!(log.rating(), 620);
    log.record("hard", 1200, false, NOW);
    let after_hard = 620 - log.rating();
    log.record("easy", 400, false, NOW);
    assert!(620 - after_hard - log.rating() > after_hard);
    assert_eq!(log.totals(), (3, 1));
}

#[test]
fn missed_puzzles_come_back_after_growing_waits() {
    let mut log = PuzzleLog::default();
    log.record("x", 600, false, NOW);
    assert_eq!(log.due_since("x", NOW), None);
    let mut now = NOW;
    for wait in [1, 2, 4, 8] {
        assert_eq!(log.wait_days("x"), Some(wait));
        assert_eq!(log.due_since("x", now + (u64::from(wait) - 1) * DAY), None);
        now += u64::from(wait) * DAY;
        assert!(log.due_since("x", now).is_some());
        log.record("x", 600, true, now);
    }
    assert_eq!(log.wait_days("x"), None);
}

#[test]
fn missing_a_review_starts_the_waits_again() {
    let mut log = PuzzleLog::default();
    log.record("x", 600, false, NOW);
    log.record("x", 600, true, NOW + DAY);
    assert_eq!(log.wait_days("x"), Some(2));
    log.record("x", 600, false, NOW + 3 * DAY);
    assert_eq!(log.wait_days("x"), Some(1));
}

#[test]
fn own_puzzles_come_back_but_have_no_rating() {
    let mut log = sample();
    let (rating, totals) = (log.rating(), log.totals());
    log.record("my-1", 0, false, NOW);
    assert_eq!((log.rating(), log.totals()), (rating, totals));
    assert!(log.due_since("my-1", NOW + DAY).is_some());
    assert_eq!(PuzzleLog::parse(&log.to_text()), Ok(log));
}

#[test]
fn solving_a_puzzle_before_it_is_due_changes_nothing() {
    let mut log = PuzzleLog::default();
    log.record("x", 600, false, NOW);
    let before = log.clone();
    log.record("x", 600, true, NOW + 60);
    assert_eq!(log, before);
}

#[test]
fn a_miss_in_puzzle_rush_is_reviewed_but_not_rated() {
    let mut log = PuzzleLog::default();
    log.record("solved", 600, true, NOW);
    let (rating, totals) = (log.rating(), log.totals());
    log.miss_in_rush("new", NOW);
    log.miss_in_rush("solved", NOW);
    assert_eq!((log.rating(), log.totals()), (rating, totals));
    assert_eq!(log.wait_days("new"), Some(1));
    assert_eq!(log.wait_days("solved"), Some(1));
    assert_eq!(PuzzleLog::parse(&log.to_text()), Ok(log.clone()));
    log.record("new", 600, true, NOW + 24 * 3600);
    assert_eq!(log.wait_days("new"), Some(2));
    assert_eq!((log.rating(), log.totals()), (rating, totals));
}
