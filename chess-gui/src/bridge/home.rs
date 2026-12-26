//! The first page's half of the bridge: progress in each course, what comes next and
//! what is due for review.

use super::{Course, Home, MainWindow, Screen, Shared, State, learn, lessons, refresh};
use crate::lessons::{Part, Teacher};
use crate::trainer::Trainer;
use slint::ComponentHandle;
use std::rc::Rc;

/// Connects the page's callbacks.
pub(super) fn connect(ui: &MainWindow, state: &Shared) {
    let page = ui.global::<Home>();
    let (weak, shared) = (ui.as_weak(), Rc::clone(state));
    page.on_open(move || {
        if let (Some(ui), Ok(mut st)) = (weak.upgrade(), shared.try_borrow_mut()) {
            open(&mut st);
            refresh(&ui, &st);
        }
    });

    let (weak, shared) = (ui.as_weak(), Rc::clone(state));
    page.on_go_on(move || {
        if let Some(ui) = weak.upgrade() {
            lessons::enter(&ui, &shared, Teacher::go_on);
        }
    });

    let (weak, shared) = (ui.as_weak(), Rc::clone(state));
    page.on_review(move || {
        let Some(ui) = weak.upgrade() else { return };
        let lesson_due = shared
            .try_borrow()
            .is_ok_and(|st| st.teacher.as_ref().is_some_and(|t| t.due_count() > 0));
        if lesson_due {
            return lessons::enter(&ui, &shared, Teacher::review);
        }
        if let Ok(mut st) = shared.try_borrow_mut() {
            learn::open(&mut st);
        }
        learn::update(&ui, &shared, Trainer::review);
    });
}

/// Shows the page, with everything it reports on up to date.
pub(super) fn open(st: &mut State) {
    lessons::load(st);
    learn::load(st);
    st.screen = Screen::Home;
}

/// Copies the progress into the page.
pub(super) fn show(ui: &MainWindow, st: &State) {
    let page = ui.global::<Home>();
    let number = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
    let course = |(done, all)| Course {
        done: number(done),
        all: number(all),
    };
    let (mut lessons_due, mut lines_due) = (0, 0);
    let mut warnings = Vec::new();
    if let Some(t) = &st.teacher {
        page.set_attack(course(t.progress(Part::Attack)));
        page.set_defence(course(t.progress(Part::Defence)));
        page.set_started(t.any_finished());
        let next = t.up_next().map(|(part, title)| match part {
            Part::Attack => format!("Attack: {title}"),
            Part::Defence => format!("Defence: {title}"),
        });
        page.set_next_title(next.unwrap_or_default().into());
        lessons_due = t.due_count();
        warnings.push(t.warning());
    }
    if let Some(t) = &st.trainer {
        page.set_openings(course(t.learned_total()));
        lines_due = t.due_count();
        warnings.push(t.warning());
    }
    warnings.retain(|w| !w.is_empty());
    page.set_warning(warnings.join("\n").into());
    page.set_due(due_words(lessons_due, lines_due).into());
}

/// `"2 lessons and 1 opening line"`, or empty.
fn due_words(lessons: usize, lines: usize) -> String {
    let count = |n: usize, what: &str| {
        (n > 0).then(|| format!("{n} {what}{}", if n == 1 { "" } else { "s" }))
    };
    let parts = [count(lessons, "lesson"), count(lines, "opening line")];
    parts
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" and ")
}

#[cfg(test)]
mod tests {
    use super::due_words;

    #[test]
    fn what_is_due_is_told_in_words() {
        assert_eq!(due_words(0, 0), "");
        assert_eq!(due_words(1, 0), "1 lesson");
        assert_eq!(due_words(2, 1), "2 lessons and 1 opening line");
    }
}
