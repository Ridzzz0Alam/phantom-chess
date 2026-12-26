//! Puzzle Rush's half of the bridge: callbacks, the clock and view updates for
//! [`Rush`].

use super::{MainWindow, RushPlay, Screen, Shared, State, puzzles, refresh, since_1970};
use crate::rush::Rush;
use crate::save::SAVE_DIR;
use chess_core::{Color, puzzle};
use slint::{ComponentHandle, Timer, TimerMode};
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// Connects the panel's callbacks. The clock stops when the timer is dropped.
pub(super) fn connect(ui: &MainWindow, state: &Shared) -> Timer {
    let panel = ui.global::<RushPlay>();
    let (weak, shared) = (ui.as_weak(), Rc::clone(state));
    panel.on_open(move || {
        let (Some(ui), Ok(mut st)) = (weak.upgrade(), shared.try_borrow_mut()) else {
            return;
        };
        open(&mut st);
        refresh(&ui, &st);
    });

    let (weak, shared) = (ui.as_weak(), Rc::clone(state));
    panel.on_start(move |mode| {
        if let (Some(ui), Ok(mode)) = (weak.upgrade(), usize::try_from(mode)) {
            update(&ui, &shared, |r| r.start(mode, Instant::now()));
        }
    });

    let (weak, shared) = (ui.as_weak(), Rc::clone(state));
    panel.on_give_up(move || {
        if let Some(ui) = weak.upgrade() {
            update(&ui, &shared, Rush::give_up);
        }
    });

    let (weak, shared) = (ui.as_weak(), Rc::clone(state));
    panel.on_practise(move || {
        let (Some(ui), Ok(mut st)) = (weak.upgrade(), shared.try_borrow_mut()) else {
            return;
        };
        let missed = st.rush.as_ref().map(Rush::missed).unwrap_or_default();
        puzzles::practise(&mut st, &missed);
        refresh(&ui, &st);
    });

    let clock = Timer::default();
    let (weak, shared) = (ui.as_weak(), Rc::clone(state));
    clock.start(TimerMode::Repeated, Duration::from_millis(200), move || {
        let (Some(ui), Ok(st)) = (weak.upgrade(), shared.try_borrow()) else {
            return;
        };
        let Some(rush) = st.rush.as_ref().filter(|r| r.running()) else {
            return;
        };
        ui.global::<RushPlay>()
            .set_clock(rush.clock(Instant::now()).into());
        drop(st);
        tick(&ui, &shared);
    });
    clock
}

/// Ends the run when its time is up. Redraws only then: refreshing all the time
/// would cut off a sliding piece.
fn tick(ui: &MainWindow, state: &Shared) {
    let Ok(mut st) = state.try_borrow_mut() else {
        return;
    };
    if st.rush.as_mut().is_some_and(|r| r.tick(Instant::now())) {
        save_misses(&mut st);
        refresh(ui, &st);
    }
}

fn open(st: &mut State) {
    if st.rush.is_none() {
        let now = since_1970();
        let seed = now.as_secs() ^ u64::from(now.subsec_nanos()) << 20;
        let path = Path::new(SAVE_DIR).join("rush.txt");
        match puzzle::puzzles() {
            Ok(pool) => st.rush = Rush::new(pool, path, now.as_secs(), seed),
            Err(e) => return st.ctl.set_status(e.to_string()),
        }
    }
    if st.rush.is_some() {
        st.screen = Screen::Rush;
    }
}

/// Runs `f` on the rush and redraws.
pub(super) fn update(ui: &MainWindow, state: &Shared, f: impl FnOnce(&mut Rush)) {
    let Ok(mut st) = state.try_borrow_mut() else {
        return; // re-entrant callback: ignore rather than panic
    };
    if let Some(rush) = &mut st.rush {
        let was_running = rush.running();
        f(rush);
        if was_running && !rush.running() {
            save_misses(&mut st);
        }
    }
    refresh(ui, &st);
}

/// Hands the misses of a finished run to the puzzle trainer.
fn save_misses(st: &mut State) {
    let missed = st.rush.as_ref().map(Rush::missed).unwrap_or_default();
    if !missed.is_empty() {
        puzzles::add_missed(st, &missed);
    }
}

/// Copies the state of the run into the panel.
pub(super) fn show(ui: &MainWindow, r: &Rush) {
    let panel = ui.global::<RushPlay>();
    let number = |n: u32| i32::try_from(n).unwrap_or(i32::MAX);
    panel.set_clock(r.clock(Instant::now()).into());
    panel.set_running(r.running());
    panel.set_score(number(r.score()));
    panel.set_strikes(i32::try_from(r.strikes()).unwrap_or(0));
    panel.set_best_3(number(r.best(0)));
    panel.set_best_5(number(r.best(1)));
    panel.set_message(r.message().into());
    panel.set_warning(r.warning().into());
    panel.set_solver_white(r.solver() == Color::White);
}
