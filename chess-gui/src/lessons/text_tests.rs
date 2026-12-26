use super::*;
use chess_core::ai::{MATE, search};
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;

/// Centipawns the built-in engine gives `mv`, for the side that plays it.
fn score(position: &Position, mv: Move, depth: u8) -> i32 {
    let mut after = position.clone();
    after.make_move(mv).unwrap();
    if after.legal_moves().is_empty() {
        return if after.in_check() { MATE } else { 0 };
    }
    -search(&after, depth, &AtomicBool::new(false)).score
}

fn position_of(page: &Page) -> Position {
    let mut position = Position::try_from(page.start.as_str()).unwrap();
    for &mv in &page.moves {
        position.make_move(mv).unwrap();
    }
    position
}

#[test]
fn every_lesson_is_complete() {
    let lessons = lessons().unwrap();
    let ids: HashSet<&str> = lessons.iter().map(|l| l.id.as_str()).collect();
    assert_eq!(ids.len(), lessons.len());
    for part in [Part::Attack, Part::Defence] {
        assert!(lessons.iter().filter(|l| l.part == part).count() >= 8);
    }
    for lesson in &lessons {
        assert!(!lesson.title.is_empty() && !lesson.idea.is_empty());
        assert!(!lesson.id.contains(' '), "{}", lesson.id);
        let last = lesson.pages.last().unwrap();
        assert!(
            last.question.is_none(),
            "{} ends with a question",
            lesson.id
        );
        let asked = lesson.pages.iter().filter(|p| p.question.is_some());
        assert!(asked.count() >= 2, "{} asks too little", lesson.id);
        for page in &lesson.pages {
            // The speech bubble has room for about this much.
            assert!(page.text.len() <= 260, "{}: {}", lesson.id, page.text);
        }
    }
}

#[test]
fn every_question_can_be_answered_by_the_side_at_the_bottom() {
    for lesson in lessons().unwrap() {
        for page in &lesson.pages {
            let Some(question) = &page.question else {
                continue;
            };
            let place = format!("{}: {}", lesson.id, page.text);
            assert!(!question.answers.is_empty(), "{place}");
            assert_eq!(position_of(page).side_to_move(), page.side, "{place}");
            for (mv, _) in &question.wrong {
                assert!(!question.answers.contains(mv), "{place}: {mv}");
            }
        }
    }
}

#[test]
fn mistakes_in_the_text_are_found() {
    let start = "[x]\npart = attack\nat white = 6k1/5ppp/8/8/8/8/5PPP/3R2K1 w -\n";
    assert!(parse(&format!("{start}ask = Mate!\nanswer = Rd8# : Yes.")).is_ok());
    for bad in [
        "play = Rd9 no",
        "answer = Rd8# : no question",
        "ask = Hm\nanswer = Rxa1 : no",
        "mark = z9",
        "sing = la",
    ] {
        let line = 3 + bad.lines().count();
        let text = format!("{start}{bad}");
        assert_eq!(parse(&text).unwrap_err(), line, "{bad}");
    }
}

/// Moves shown on purpose although this engine, which does not look far, dislikes them:
/// a sacrifice known from opening theory, and checks that only aim for a draw.
const TRUSTED: [&str; 2] = ["f7: Nxf7", "save-a-draw: Qg5+"];

/// Slow: the engine looks for accepted answers and shown moves that are bad, and for
/// good moves the lesson would reject.
#[test]
#[ignore = "slow: run in release mode"]
fn the_engine_agrees_with_every_answer() {
    let lessons = lessons().unwrap();
    let jobs: Vec<(&Lesson, usize)> = lessons
        .iter()
        .flat_map(|lesson| (0..lesson.pages.len()).map(move |page| (lesson, page)))
        .collect();
    let next = AtomicUsize::new(0);
    let work = || {
        let job = || jobs.get(next.fetch_add(1, Ordering::Relaxed));
        std::iter::from_fn(job)
            .flat_map(|&(lesson, page)| problems(lesson, page))
            .collect::<Vec<String>>()
    };
    // One processor stays free for everything else.
    let workers = thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(1).max(1));
    let found: Vec<String> = thread::scope(|scope| {
        let threads: Vec<_> = (0..workers).map(|_| scope.spawn(work)).collect();
        let found = threads.into_iter().flat_map(|t| t.join().unwrap());
        found.collect()
    });
    assert!(found.is_empty(), "\n{}", found.join("\n"));
}

fn problems(lesson: &Lesson, index: usize) -> Vec<String> {
    const DEPTH: u8 = 5;
    let page = &lesson.pages[index];
    let position = position_of(page);
    // The move the lesson goes on with, if it is the learner's.
    let shown = lesson.pages.get(index + 1).and_then(|next| {
        let goes_on = next.start == page.start && next.moves.len() == page.moves.len() + 1;
        let mine = position.side_to_move() == page.side;
        next.moves.last().copied().filter(|_| goes_on && mine)
    });
    if page.question.is_none() && shown.is_none() {
        return Vec::new();
    }
    let mut scores: Vec<(i32, Move)> = position
        .legal_moves()
        .into_iter()
        .map(|mv| (score(&position, mv, DEPTH), mv))
        .collect();
    scores.sort_by_key(|&(score, _)| -score);
    let best = scores[0].0;
    let mut found = Vec::new();
    for (score, mv) in scores {
        let name = format!("{}: {}", lesson.id, position.to_san(mv).unwrap());
        let question = page.question.as_ref();
        let accepted = shown == Some(mv) || question.is_some_and(|q| q.answers.contains(&mv));
        // A guided task or a demonstration need not be the very best move.
        let guided = question.is_none_or(|q| q.guided);
        let allowed = if guided { 150 } else { 100 };
        if accepted && score < best - allowed && !TRUSTED.contains(&name.as_str()) {
            found.push(format!("{name} is bad ({score}, best {best})"));
        }
        let explained = question.is_some_and(|q| q.wrong.iter().any(|(wrong, _)| *wrong == mv));
        // A slower checkmate is no alternative to checkmate at once.
        let as_good = score > best - 60 && best != MATE;
        if !accepted && !guided && !explained && as_good {
            found.push(format!("{name} is good too ({score}, best {best})"));
        }
    }
    found
}
