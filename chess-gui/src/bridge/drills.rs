//! The endgame drills' half of the bridge: callbacks and view updates for
//! [`DrillTrainer`].

use super::{Drills, MainWindow, Screen, Shared, State, refresh, since_1970, string_model};
use crate::drills::DrillTrainer;
use crate::save::SAVE_DIR;
use chess_core::endgame::EndgameTable;
use slint::ComponentHandle;
use std::path::Path;
use std::rc::Rc;
use std::sync::OnceLock;
use std::thread;

/// Built once, on its own thread: it takes about a second.
static TABLE: OnceLock<EndgameTable> = OnceLock::new();

/// Connects the drill panel's callbacks.
pub(super) fn connect(ui: &MainWindow, state: &Shared) {
    let panel = ui.global::<Drills>();
    let (weak, shared) = (ui.as_weak(), Rc::clone(state));
    panel.on_open(move || {
        let (Some(ui), Ok(mut st)) = (weak.upgrade(), shared.try_borrow_mut()) else {
            return;
        };
        st.screen = Screen::Drills;
        if st.drills.is_none() {
            // Opening the screen twice only makes the second thread wait.
            let weak = ui.as_weak();
            thread::spawn(move || {
                TABLE.get_or_init(EndgameTable::build);
                let _ = weak.upgrade_in_event_loop(|ui| ui.global::<Drills>().invoke_ready());
            });
        }
        refresh(&ui, &st);
    });

    let (weak, shared) = (ui.as_weak(), Rc::clone(state));
    panel.on_ready(move || {
        let (Some(ui), Ok(mut st)) = (weak.upgrade(), shared.try_borrow_mut()) else {
            return;
        };
        if st.drills.is_none()
            && let Some(table) = TABLE.get()
        {
            let path = Path::new(SAVE_DIR).join("endgames.txt");
            st.drills = Some(DrillTrainer::new(table, path, since_1970().as_secs()));
        }
        refresh(&ui, &st);
    });

    panel.on_hint(action(ui, state, DrillTrainer::hint));
    panel.on_restart(action(ui, state, DrillTrainer::restart));
    panel.on_next(action(ui, state, DrillTrainer::next));

    let (weak, shared) = (ui.as_weak(), Rc::clone(state));
    panel.on_chosen(move |index| {
        if let (Some(ui), Ok(index)) = (weak.upgrade(), usize::try_from(index)) {
            update(&ui, &shared, |t| t.choose(index));
        }
    });
}

/// Runs `f` on the drills and redraws.
pub(super) fn update(ui: &MainWindow, state: &Shared, f: impl FnOnce(&mut DrillTrainer)) {
    let Ok(mut st) = state.try_borrow_mut() else {
        return; // re-entrant callback: ignore rather than panic
    };
    if let Some(trainer) = &mut st.drills {
        f(trainer);
    }
    refresh(ui, &st);
}

/// Wraps a trainer method as a no-argument Slint callback.
fn action(ui: &MainWindow, state: &Shared, act: fn(&mut DrillTrainer)) -> impl Fn() + 'static {
    let (weak, state) = (ui.as_weak(), Rc::clone(state));
    move || {
        if let Some(ui) = weak.upgrade() {
            update(&ui, &state, act);
        }
    }
}

/// Copies the drills' state into the panel.
pub(super) fn show(ui: &MainWindow, st: &State) {
    let panel = ui.global::<Drills>();
    panel.set_loaded(st.drills.is_some());
    let Some(t) = &st.drills else { return };
    let number = |n: u32| i32::try_from(n).unwrap_or(i32::MAX);
    let (clean, runs, best) = t.record();
    // The model before the index: replacing a model resets the drop-down's index.
    panel.set_drills(string_model(t.titles()));
    panel.set_drill(i32::try_from(t.index()).unwrap_or(0));
    panel.set_lesson(t.lesson().into());
    panel.set_message(t.message().into());
    panel.set_warning(t.warning().into());
    panel.set_clean(number(clean));
    panel.set_runs(number(runs));
    panel.set_best(best.map_or_else(|| "–".into(), |b| b.to_string().into()));
    panel.set_finished(t.finished());
}
