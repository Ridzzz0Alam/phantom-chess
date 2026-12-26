//! The attack and defence lessons' half of the bridge: callbacks and view updates for
//! [`Teacher`].

use super::{
    Lessons, MainWindow, Screen, Shared, State, puzzles, refresh, since_1970, string_model,
};
use crate::lessons::{Part, Teacher};
use crate::save::SAVE_DIR;
use slint::ComponentHandle;
use std::path::Path;
use std::rc::Rc;

/// Connects the lesson card's callbacks.
pub(super) fn connect(ui: &MainWindow, state: &Shared) {
    let panel = ui.global::<Lessons>();
    let (weak, shared) = (ui.as_weak(), Rc::clone(state));
    panel.on_open(move |attack| {
        let part = if attack { Part::Attack } else { Part::Defence };
        if let Some(ui) = weak.upgrade() {
            enter(&ui, &shared, |t| t.open(part));
        }
    });

    panel.on_next(action(ui, state, Teacher::next));
    panel.on_back(action(ui, state, Teacher::back));
    panel.on_hint(action(ui, state, Teacher::hint));
    panel.on_restart(action(ui, state, Teacher::restart));
    panel.on_next_lesson(action(ui, state, Teacher::next_lesson));

    let (weak, shared) = (ui.as_weak(), Rc::clone(state));
    panel.on_chosen(move |index| {
        if let (Some(ui), Ok(index)) = (weak.upgrade(), usize::try_from(index)) {
            update(&ui, &shared, |t| t.choose(index));
        }
    });

    let (weak, shared) = (ui.as_weak(), Rc::clone(state));
    panel.on_puzzles(move || {
        let (Some(ui), Ok(mut st)) = (weak.upgrade(), shared.try_borrow_mut()) else {
            return;
        };
        if let Some(theme) = st.teacher.as_ref().and_then(Teacher::theme) {
            puzzles::practise_theme(&mut st, theme);
        }
        refresh(&ui, &st);
    });
}

/// Loads the lessons and their results, unless that was done before.
pub(super) fn load(st: &mut State) {
    let now = since_1970().as_secs();
    if st.teacher.is_none() {
        match Teacher::new(Path::new(SAVE_DIR).join("lessons.txt"), now) {
            Ok(teacher) => st.teacher = Some(teacher),
            Err(line) => st
                .ctl
                .set_status(format!("lessons, line {line}: not understood")),
        }
    }
    if let Some(teacher) = &mut st.teacher {
        teacher.set_now(now);
    }
}

/// Runs `f` and shows the lesson screen.
pub(super) fn enter(ui: &MainWindow, state: &Shared, f: impl FnOnce(&mut Teacher)) {
    let Ok(mut st) = state.try_borrow_mut() else {
        return; // re-entrant callback: ignore rather than panic
    };
    load(&mut st);
    if let Some(teacher) = &mut st.teacher {
        f(teacher);
        st.screen = Screen::Lesson;
    }
    refresh(ui, &st);
}

/// Runs `f` on the lessons and redraws.
pub(super) fn update(ui: &MainWindow, state: &Shared, f: impl FnOnce(&mut Teacher)) {
    let Ok(mut st) = state.try_borrow_mut() else {
        return; // re-entrant callback: ignore rather than panic
    };
    if let Some(teacher) = &mut st.teacher {
        teacher.set_now(since_1970().as_secs());
        f(teacher);
    }
    refresh(ui, &st);
}

/// Wraps a teacher method as a no-argument Slint callback.
fn action(ui: &MainWindow, state: &Shared, act: fn(&mut Teacher)) -> impl Fn() + 'static {
    let (weak, state) = (ui.as_weak(), Rc::clone(state));
    move || {
        if let Some(ui) = weak.upgrade() {
            update(&ui, &state, act);
        }
    }
}

/// Copies the lesson's state into the card.
pub(super) fn show(ui: &MainWindow, t: &Teacher) {
    let panel = ui.global::<Lessons>();
    let number = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
    let (step, steps) = t.step();
    panel.set_attack(t.part() == Part::Attack);
    // The model before the index: replacing a model resets the drop-down's index.
    panel.set_titles(string_model(t.titles()));
    panel.set_current(number(t.index()));
    panel.set_idea(t.idea().into());
    panel.set_message(t.message().into());
    panel.set_warning(t.warning().into());
    panel.set_step(number(step));
    panel.set_steps(number(steps));
    panel.set_asking(t.asking());
    panel.set_finished(t.finished());
    panel.set_reviewing(t.reviewing());
    panel.set_due(number(t.due_count()));
    panel.set_has_puzzles(t.theme().is_some());
}
