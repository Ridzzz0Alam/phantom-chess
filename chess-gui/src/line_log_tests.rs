//! Unit tests for `line_log.rs`.

use super::*;
use chess_core::book::openings;
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;

const NOW: u64 = 1_798_000_000;
const DAY: u64 = 24 * 3600;
const A: &str = "white:e4,e5";
const B: &str = "black:d4,Nf6";

fn temp_file(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("phantom-lines-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir.join("training.txt")
}

fn sample() -> LineLog {
    let mut log = LineLog::default();
    log.record(A, true, NOW);
    log.record(B, false, NOW);
    log
}

#[test]
fn clean_reviews_double_the_wait_up_to_a_limit() {
    let mut log = LineLog::default();
    let mut now = NOW;
    for wait in [1, 2, 4, 8, 16, 32, 64, 64] {
        log.record(A, true, now);
        let r = *log.get(A).unwrap();
        assert_eq!(r.wait_days, wait);
        assert!(r.due > now + (u64::from(wait) - 1) * DAY);
        now += u64::from(wait) * DAY; // the same time of day, `wait` days later
        assert!(r.due <= now);
    }
}

#[test]
fn a_mistake_resets_the_wait_to_one_day() {
    let mut log = sample();
    log.record(A, true, NOW + DAY);
    log.record(A, true, NOW + 3 * DAY);
    assert_eq!(log.get(A).unwrap().wait_days, 4);
    log.record(A, false, NOW + 4 * DAY); // even before the line was due
    let r = log.get(A).unwrap();
    assert_eq!((r.wait_days, r.learned), (1, false));
    assert!(r.due <= NOW + 5 * DAY);
    assert_eq!((r.runs, r.clean_runs), (4, 3));
}

#[test]
fn practising_again_before_the_line_is_due_does_not_postpone_it() {
    let mut log = sample();
    let due = log.get(B).unwrap().due;
    for minutes in 1..5 {
        log.record(B, true, NOW + minutes * 60);
    }
    let r = log.get(B).unwrap();
    assert_eq!((r.wait_days, r.due, r.learned), (1, due, true));
    assert_eq!((r.runs, r.last), (5, NOW + 240));
}

#[test]
fn progress_survives_saving_and_reopening() {
    let path = temp_file("reopen");
    let (mut file, warning) = LineFile::open(path.clone(), NOW);
    assert_eq!(warning, None);
    file.log = sample();
    file.save().unwrap();
    file.log.record(A, true, NOW + DAY);
    file.save().unwrap(); // replaces the existing file
    let (again, warning) = LineFile::open(path.clone(), NOW);
    assert_eq!(warning, None);
    assert_eq!(again.log, file.log);
    let _ = fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn damaged_file_is_kept_and_reported() {
    let path = temp_file("damaged");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let cut_off = &sample().to_text()[..60];
    fs::write(&path, cut_off).unwrap();
    let (file, warning) = LineFile::open(path.clone(), NOW);
    let warning = warning.unwrap();
    assert!(warning.contains("damaged") && warning.contains("opening progress"));
    file.save().unwrap();
    let kept = path.with_extension(format!("damaged-{NOW}.txt"));
    assert_eq!(fs::read_to_string(kept).unwrap(), cut_off);
    let _ = fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn every_cut_off_or_edited_file_is_noticed() {
    let text = sample().to_text();
    assert_eq!(LineLog::parse(&text), Ok(sample()));
    // Only the final line break may be missing.
    for end in 0..text.len() - 1 {
        assert!(LineLog::parse(&text[..end]).is_err(), "{end}");
    }
    let edits = [
        ("openings 1", "openings 2"),
        ("clean 1 1 1", "clean 1 0 1"),
        ("clean 1 1 1", "clean 1 2 1"),
        ("clean 1 1 1", "clean 1 1 3"),
        ("clean 1 1 1", "clean 1 1 0"),
        ("clean 1 1 1", "clean 1 1 128"),
        ("clean", "lucky"),
        ("white:", "green:"),
        (B, A),
        ("end 2\n", "end 3\n"),
        ("end 2\n", "end 2\nmore"),
    ];
    for (from, to) in edits {
        let edited = text.replace(from, to);
        assert_ne!(edited, text);
        assert!(LineLog::parse(&edited).is_err(), "{to}");
    }
}

#[test]
fn every_line_of_the_book_has_its_own_key() {
    let mut seen = HashSet::new();
    for opening in openings().unwrap() {
        for line in &opening.lines {
            let key = key(opening.side, line);
            assert!(!key.contains(char::is_whitespace), "{key}");
            assert!(seen.insert(key), "{}: {}", opening.name, line.title);
        }
    }
}
