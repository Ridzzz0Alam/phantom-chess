//! The coach's half of the bridge: its engine thread, its buttons and what it says.

use super::{Coaching, MainWindow, Shared, State, refresh};
use crate::ai_worker::{AiWorker, RequestId};
use crate::coach::Coach;
use chess_core::{Position, book};
use slint::ComponentHandle;
use std::rc::Rc;

/// The coach together with an engine thread of its own, so it can look at the
/// position while the player thinks.
pub(super) struct CoachDesk {
    coach: Coach,
    /// Whether the current game is coached.
    on: bool,
    worker: AiWorker,
    /// The search whose result we wait for, and its position.
    pending: Option<(RequestId, Position)>,
}

impl CoachDesk {
    /// Gives the engine its next position, unless it is already on it.
    fn keep_searching(&mut self) {
        let job = self.coach.job();
        if let (Some((_, searching)), Some((wanted, _))) = (&self.pending, &job)
            && searching == wanted
        {
            return;
        }
        if self.pending.take().is_some() {
            self.worker.stop();
        }
        self.pending =
            job.map(|(position, depth)| (self.worker.start(position.clone(), depth), position));
    }

    /// Takes in finished searches; replies to older requests are dropped.
    fn collect(&mut self) {
        while let Some(reply) = self.worker.try_reply() {
            if self.pending.as_ref().is_some_and(|(id, _)| *id == reply.id) {
                self.pending = None;
                self.coach.answer(reply.info);
            }
        }
    }
}

impl State {
    /// The coach, if this game is coached.
    fn coach(&mut self) -> Option<&mut CoachDesk> {
        self.coach.as_mut().filter(|desk| desk.on)
    }

    /// Whether the computer has to wait for the coach.
    pub(super) fn coach_holds(&self) -> bool {
        let desk = self.coach.as_ref().filter(|desk| desk.on);
        desk.is_some_and(|desk| desk.coach.holds_computer())
    }

    /// Shows the coach the current game.
    pub(super) fn sync_coach(&mut self) {
        let Some(desk) = self.coach.as_mut().filter(|desk| desk.on) else {
            return;
        };
        if let (Some(game), Some(computer)) = (self.ctl.game(), self.ctl.computer_side()) {
            desk.coach.follow(game, computer.opposite());
        }
        desk.keep_searching();
    }

    /// Sends the coach away.
    pub(super) fn stop_coach(&mut self) {
        if let Some(desk) = self.coach() {
            desk.on = false;
            desk.coach.stop();
            desk.keep_searching();
        }
    }

    /// Plays against the computer with the coach, who is created the first time.
    fn start_coach(&mut self, ui: &MainWindow) {
        if self.coach.is_none() {
            let openings = match book::openings() {
                Ok(openings) => openings,
                Err(e) => return self.ctl.set_status(e.to_string()),
            };
            let weak = ui.as_weak();
            let worker = AiWorker::spawn_with_notify(move || {
                // Runs on the engine thread: only schedule work on the GUI thread.
                let _ = weak.upgrade_in_event_loop(|ui| ui.global::<Coaching>().invoke_finished());
            });
            self.coach = Some(CoachDesk {
                coach: Coach::new(openings),
                on: false,
                worker,
                pending: None,
            });
        }
        let Some(desk) = &mut self.coach else { return };
        // Pressed again: the computer takes the side now at the top of the board,
        // as with the "Computer" button.
        let again = std::mem::replace(&mut desk.on, true);
        if again || self.ctl.computer_side().is_none() {
            self.ctl.set_vs_computer(true);
        }
    }
}

/// Connects the coach's callbacks.
pub(super) fn connect(ui: &MainWindow, state: &Shared) {
    let coaching = ui.global::<Coaching>();
    coaching.on_start(action(ui, state, |ui, st| st.start_coach(ui)));
    coaching.on_hint(action(ui, state, |_, st| {
        if let Some(desk) = st.coach() {
            desk.coach.hint();
        }
    }));
    coaching.on_take_back(action(ui, state, |_, st| {
        if st.coach().is_some_and(|desk| desk.coach.take_back()) {
            st.ctl.undo();
        }
    }));
    coaching.on_play_on(action(ui, state, |_, st| {
        if let Some(desk) = st.coach() {
            desk.coach.play_on();
        }
    }));

    let (weak, shared) = (ui.as_weak(), Rc::clone(state));
    coaching.on_finished(move || {
        let (Some(ui), Ok(mut st)) = (weak.upgrade(), shared.try_borrow_mut()) else {
            return;
        };
        if let Some(desk) = st.coach() {
            desk.collect();
        }
        st.sync();
        // The board has not changed, and redrawing it would cut off a sliding piece.
        ui.set_status(st.ctl.status().into());
        show(&ui, &st);
    });
}

/// Wraps something the player does with the coach as a Slint callback.
fn action(
    ui: &MainWindow,
    state: &Shared,
    act: fn(&MainWindow, &mut State),
) -> impl Fn() + 'static {
    let (weak, state) = (ui.as_weak(), Rc::clone(state));
    move || {
        let (Some(ui), Ok(mut st)) = (weak.upgrade(), state.try_borrow_mut()) else {
            return;
        };
        act(&ui, &mut st);
        st.sync();
        refresh(&ui, &st);
    }
}

/// Copies what the coach says into the window.
pub(super) fn show(ui: &MainWindow, st: &State) {
    let coaching = ui.global::<Coaching>();
    let desk = st.coach.as_ref().filter(|desk| desk.on);
    coaching.set_active(desk.is_some());
    if let Some(CoachDesk { coach, .. }) = desk {
        coaching.set_message(coach.message().into());
        coaching.set_warned(coach.warned());
        coaching.set_can_hint(coach.can_hint());
    }
}
