//! Learn mode's half of the bridge: callbacks and view updates for [`Trainer`].

use super::{Learn, MainWindow, Screen, Shared, State, refresh, string_model};
use crate::trainer::Trainer;
use chess_core::book;
use slint::ComponentHandle;
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

/// Connects the Learn panel's callbacks.
pub(super) fn connect(ui: &MainWindow, state: &Shared) {
    let panel = ui.global::<Learn>();
    let (weak, shared) = (ui.as_weak(), Rc::clone(state));
    panel.on_open(move || {
        let (Some(ui), Ok(mut st)) = (weak.upgrade(), shared.try_borrow_mut()) else {
            return;
        };
        open(&mut st);
        refresh(&ui, &st);
    });

    panel.on_next(action(ui, state, Trainer::next));
    panel.on_back(action(ui, state, Trainer::back));
    panel.on_practise(action(ui, state, Trainer::practise));
    panel.on_hint(action(ui, state, Trainer::hint));
    panel.on_study(action(ui, state, |t| t.study(t.line_index())));
    panel.on_opening_chosen(with_index(ui, state, Trainer::choose_opening));
    panel.on_line_chosen(with_index(ui, state, Trainer::study));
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
    if st.trainer.is_some() {
        st.screen = Screen::Learn;
    }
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
    let panel = ui.global::<Learn>();
    let index = |i: usize| i32::try_from(i).unwrap_or(0);
    // Models before indices: replacing a model resets the drop-down's index.
    panel.set_openings(string_model(t.opening_names()));
    panel.set_opening(index(t.opening_index()));
    panel.set_lines(string_model(t.line_titles()));
    panel.set_line(index(t.line_index()));
    panel.set_about(t.about().into());
    panel.set_message(t.message().into());
    panel.set_progress(t.progress().into());
    panel.set_practising(t.practising());
    panel.set_finished(t.finished());
}
