use super::*;
use std::fs;

const DAY: u64 = 24 * 3600;
const NOW: u64 = 1_800_000_000;

/// A teacher with its own results file, removed first.
fn teacher(name: &str) -> (Teacher, PathBuf) {
    let path =
        std::env::temp_dir().join(format!("phantom-lessons-{name}-{}.txt", std::process::id()));
    let _ = fs::remove_file(&path);
    (Teacher::new(path.clone(), NOW).unwrap(), path)
}

fn answer(t: &mut Teacher) {
    let mv = t.question().unwrap().answers[0];
    t.click(mv.from);
    t.click(mv.to);
}

/// Goes through the rest of the lesson; the number of questions answered.
fn play_through(t: &mut Teacher) -> usize {
    let mut asked = 0;
    while !t.finished() {
        if t.asking() {
            answer(t);
            asked += 1;
        } else {
            t.next();
        }
    }
    asked
}

#[test]
fn every_lesson_can_be_played_to_the_end() {
    let (mut t, path) = teacher("all");
    for part in [Part::Attack, Part::Defence] {
        t.open(part);
        for i in 0..t.titles().len() {
            t.choose(i);
            play_through(&mut t);
            assert!(
                t.message().contains("without a mistake"),
                "{}",
                t.current().title
            );
        }
        let (done, all) = t.progress(part);
        assert_eq!(done, all);
    }
    assert_eq!(t.up_next(), None);
    fs::remove_file(path).unwrap();
}

#[test]
fn a_question_cannot_be_skipped_and_a_wrong_move_is_taken_back() {
    let (mut t, path) = teacher("wrong");
    while !t.asking() {
        t.next();
    }
    let (page, fen) = (t.step(), t.board.fen());
    t.next();
    assert_eq!(t.step(), page);
    // Any legal move that is not an answer.
    let position = t.board.game().unwrap().position().clone();
    let answers = t.question().unwrap().answers.clone();
    let wrong = position
        .legal_moves()
        .into_iter()
        .find(|m| !answers.contains(m))
        .unwrap();
    t.click(wrong.from);
    t.click(wrong.to);
    assert_eq!((t.step(), t.board.fen()), (page, fen));
    assert!(t.message().contains("not the best"), "{}", t.message());
    play_through(&mut t);
    assert!(t.message().contains("tomorrow"));
    let _ = fs::remove_file(path);
}

#[test]
fn hints_show_the_piece_and_then_the_move() {
    let (mut t, path) = teacher("hint");
    while !t.asking() {
        t.next();
    }
    t.hint();
    assert!(t.squares().iter().any(|v| v.selected));
    assert!(!t.message().contains("Rxd5"));
    t.hint();
    assert!(t.message().contains("Rxd5"));
    assert!(!t.clean);
    let _ = fs::remove_file(path);
}

#[test]
fn finished_lessons_are_remembered_and_come_back_as_questions_only() {
    let (mut t, path) = teacher("review");
    let first = t.current().title.to_string();
    let asked = play_through(&mut t);
    assert_eq!(t.due_count(), 0);

    let mut t = Teacher::new(path.clone(), NOW + DAY).unwrap();
    assert_ne!(t.current().title, first, "opens the next lesson");
    assert_eq!(t.due_count(), 1);
    t.review();
    assert_eq!(t.current().title, first);
    assert!(t.asking() && t.marks().is_empty());
    assert_eq!(play_through(&mut t), asked);
    assert_eq!(t.due_count(), 0);
    t.next_lesson();
    assert!(!t.reviewing());
    fs::remove_file(path).unwrap();
}

#[test]
fn opening_a_course_keeps_the_lesson_on_the_board() {
    let (mut t, _) = teacher("open");
    t.choose(2);
    t.next();
    t.open(Part::Attack);
    assert_eq!((t.index(), t.step().0), (2, 2));
    t.open(Part::Defence);
    assert_eq!((t.part(), t.index()), (Part::Defence, 0));
}
