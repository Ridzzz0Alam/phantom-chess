//! The tactics trainer's half of the bridge: callbacks and view updates for
//! [`PuzzleTrainer`].

use super::{MainWindow, Puzzles, Screen, Shared, State, refresh, since_1970, string_model};
use crate::own_puzzles::OwnPuzzle;
use crate::puzzles::PuzzleTrainer;
use crate::save::SAVE_DIR;
use chess_core::puzzle::Theme;
use chess_core::{Color, puzzle};
use slint::ComponentHandle;
use std::path::Path;
use std::rc::Rc;

/// Connects the puzzle panel's callbacks.
pub(super) fn connect(ui: &MainWindow, state: &Shared) {
    let panel = ui.global::<Puzzles>();
    panel.set_filters(string_model(PuzzleTrainer::filter_names()));

    let (weak, shared) = (ui.as_weak(), Rc::clone(state));
    panel.on_open(move || {
        let (Some(ui), Ok(mut st)) = (weak.upgrade(), shared.try_borrow_mut()) else {
            return;
        };
        open(&mut st);
        refresh(&ui, &st);
    });

    panel.on_hint(action(ui, state, PuzzleTrainer::hint));
    panel.on_solution(action(ui, state, PuzzleTrainer::show_solution));
    panel.on_retry(action(ui, state, PuzzleTrainer::retry));
    panel.on_back(action(ui, state, PuzzleTrainer::back));
    panel.on_forward(action(ui, state, PuzzleTrainer::forward));
    panel.on_next(action(ui, state, PuzzleTrainer::next));

    let (weak, shared) = (ui.as_weak(), Rc::clone(state));
    panel.on_filter_chosen(move |index| {
        if let (Some(ui), Ok(index)) = (weak.upgrade(), usize::try_from(index)) {
            update(&ui, &shared, |t| t.set_filter(index));
        }
    });
}

/// Turns mistakes from a game into puzzles and shows the first one.
pub(super) fn practise_own(st: &mut State, mistakes: Vec<OwnPuzzle>) {
    open(st);
    if let Some(trainer) = &mut st.puzzles {
        trainer.set_now(since_1970().as_secs());
        trainer.practise_own(mistakes);
    }
}

/// Schedules puzzles missed in Puzzle Rush for review, whatever the screen.
pub(super) fn add_missed(st: &mut State, ids: &[String]) {
    load(st);
    if let Some(trainer) = &mut st.puzzles {
        trainer.set_now(since_1970().as_secs());
        trainer.add_missed(ids);
    }
}

/// Shows these puzzles, one after the other.
pub(super) fn practise(st: &mut State, ids: &[String]) {
    open(st);
    if let Some(trainer) = &mut st.puzzles {
        trainer.set_now(since_1970().as_secs());
        trainer.practise(ids);
    }
}

/// Shows puzzles on one theme.
pub(super) fn practise_theme(st: &mut State, theme: Theme) {
    open(st);
    let index = Theme::ALL.iter().position(|&t| t == theme);
    if let (Some(trainer), Some(index)) = (&mut st.puzzles, index) {
        trainer.set_now(since_1970().as_secs());
        trainer.set_filter(index + 1); // the first entry is "All themes"
    }
}

/// Enters the tactics trainer.
fn open(st: &mut State) {
    load(st);
    if st.puzzles.is_some() {
        st.screen = Screen::Puzzles;
    }
}

/// Loads puzzles and results, unless that was done before.
fn load(st: &mut State) {
    if st.puzzles.is_none() {
        let now = since_1970();
        let seed = now.as_secs() ^ u64::from(now.subsec_nanos()) << 20;
        let path = Path::new(SAVE_DIR).join("puzzles.txt");
        match puzzle::puzzles() {
            Ok(pool) => st.puzzles = PuzzleTrainer::new(pool, path, now.as_secs(), seed),
            Err(e) => st.ctl.set_status(e.to_string()),
        }
    }
}

/// Runs `f` on the tactics trainer and redraws.
pub(super) fn update(ui: &MainWindow, state: &Shared, f: impl FnOnce(&mut PuzzleTrainer)) {
    let Ok(mut st) = state.try_borrow_mut() else {
        return; // re-entrant callback: ignore rather than panic
    };
    if let Some(trainer) = &mut st.puzzles {
        trainer.set_now(since_1970().as_secs());
        f(trainer);
    }
    refresh(ui, &st);
}

/// Wraps a trainer method as a no-argument Slint callback.
fn action(ui: &MainWindow, state: &Shared, act: fn(&mut PuzzleTrainer)) -> impl Fn() + 'static {
    let (weak, state) = (ui.as_weak(), Rc::clone(state));
    move || {
        if let Some(ui) = weak.upgrade() {
            update(&ui, &state, act);
        }
    }
}

/// Copies the trainer's state into the panel.
pub(super) fn show(ui: &MainWindow, t: &PuzzleTrainer) {
    let panel = ui.global::<Puzzles>();
    let (back, forward) = t.can_step();
    panel.set_filter(i32::try_from(t.filter_index()).unwrap_or(0));
    panel.set_message(t.message().into());
    panel.set_warning(t.warning().into());
    let (tried, solved) = t.totals();
    let number = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
    panel.set_rating(i32::try_from(t.rating()).unwrap_or(i32::MAX));
    panel.set_tried(number(tried));
    panel.set_solved(number(solved));
    panel.set_due(number(t.due_count()));
    panel.set_solver_white(t.solver() == Color::White);
    panel.set_solving(t.solving());
    panel.set_can_back(back);
    panel.set_can_forward(forward);
}
