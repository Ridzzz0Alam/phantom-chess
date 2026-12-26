//! Learn mode's half of the bridge: callbacks and view updates for [`Trainer`].

use super::{MainWindow, Shared, State, refresh, string_model};
use crate::trainer::Trainer;
use chess_core::book;
use slint::ComponentHandle;
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

/// Connects the Learn panel's callbacks.
pub(super) fn connect(ui: &MainWindow, state: &Shared) {
    let (weak, shared) = (ui.as_weak(), Rc::clone(state));
    ui.on_learn_open(move || {
        let (Some(ui), Ok(mut st)) = (weak.upgrade(), shared.try_borrow_mut()) else {
            return;
        };
        open(&mut st);
        refresh(&ui, &st);
    });

    let (weak, shared) = (ui.as_weak(), Rc::clone(state));
    ui.on_learn_close(move || {
        let (Some(ui), Ok(mut st)) = (weak.upgrade(), shared.try_borrow_mut()) else {
            return;
        };
        st.learning = false;
        refresh(&ui, &st);
    });

    ui.on_learn_next(action(ui, state, Trainer::next));
    ui.on_learn_back(action(ui, state, Trainer::back));
    ui.on_learn_practise(action(ui, state, Trainer::practise));
    ui.on_learn_hint(action(ui, state, Trainer::hint));
    ui.on_learn_study(action(ui, state, |t| t.study(t.line_index())));
    ui.on_learn_opening_chosen(with_index(ui, state, Trainer::choose_opening));
    ui.on_learn_line_chosen(with_index(ui, state, Trainer::study));
}

/// Enters Learn mode, loading the book the first time. Later visits resume
/// where the learner left off.
fn open(st: &mut State) {
    if st.trainer.is_none() {
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(1, |d| d.as_secs() ^ u64::from(d.subsec_nanos()) << 20);
        match book::openings() {
            Ok(openings) => st.trainer = Trainer::new(openings, seed),
            Err(e) => return st.ctl.set_status(e.to_string()),
        }
    }
    st.learning = st.trainer.is_some();
}

/// Runs `f` on the trainer and redraws.
pub(super) fn update(ui: &MainWindow, state: &Shared, f: impl FnOnce(&mut Trainer)) {
    let Ok(mut st) = state.try_borrow_mut() else {
        return; // re-entrant callback: ignore rather than panic
    };
    if let Some(trainer) = &mut st.trainer {
        f(trainer);
    }
    refresh(ui, &st);
}

/// Wraps a trainer method as a no-argument Slint callback.
fn action(ui: &MainWindow, state: &Shared, act: fn(&mut Trainer)) -> impl Fn() + 'static {
    let (weak, state) = (ui.as_weak(), Rc::clone(state));
    move || {
        if let Some(ui) = weak.upgrade() {
            update(&ui, &state, act);
        }
    }
}

/// Like [`action`], for the drop-downs, which pass the chosen index.
fn with_index(
    ui: &MainWindow,
    state: &Shared,
    act: fn(&mut Trainer, usize),
) -> impl Fn(i32) + 'static {
    let (weak, state) = (ui.as_weak(), Rc::clone(state));
    move |index| {
        if let (Some(ui), Ok(index)) = (weak.upgrade(), usize::try_from(index)) {
            update(&ui, &state, |t| act(t, index));
        }
    }
}

/// Copies the trainer's state into the Learn panel.
pub(super) fn show(ui: &MainWindow, t: &Trainer) {
    let index = |i: usize| i32::try_from(i).unwrap_or(0);
    // Models before indices: replacing a model resets the drop-down's index.
    ui.set_learn_openings(string_model(t.opening_names()));
    ui.set_learn_opening(index(t.opening_index()));
    ui.set_learn_lines(string_model(t.line_titles()));
    ui.set_learn_line(index(t.line_index()));
    ui.set_learn_about(t.about().into());
    ui.set_learn_message(t.message().into());
    ui.set_learn_progress(t.progress().into());
    ui.set_learn_practising(t.practising());
    ui.set_learn_finished(t.finished());
}
