//! Glue between the Slint window (`ui/board.slint`) and the Rust side:
//! [`Controller`] for the game, [`AiWorker`] for the computer, and (in
//! `bridge/`) [`Trainer`] for the openings, [`Teacher`] for
//! the attack and defence lessons, [`PuzzleTrainer`] for puzzles and
//! [`GameReview`] for the player's own games.
//!
//! Threading: everything here runs on the GUI thread. The AI thread never
//! touches the window; when a search ends, its notify closure posts
//! `ai-finished` into the event loop (`upgrade_in_event_loop`), and that
//! handler collects the reply with the non-blocking `try_reply`.

mod coach;
mod drills;
mod games;
mod home;
mod learn;
mod lessons;
mod overview;
mod puzzles;
mod rush;
mod settings;
mod view;

use crate::ai_worker::{AiWorker, RequestId};
use crate::bots::BOTS;
use crate::controller::{Controller, SquareView};
use crate::drills::DrillTrainer;
use crate::games::GameReview;
use crate::lessons::Teacher;
use crate::puzzles::PuzzleTrainer;
use crate::rush::Rush;
use crate::save::SAVE_DIR;
use crate::settings::SettingsFile;
use crate::sounds::{Sound, Sounds};
use crate::trainer::Trainer;
use chess_core::ai::{MATE, SearchInfo};
use chess_core::{AnyGame, Color, GameResult, Move, PieceKind, Square};
use slint::{ComponentHandle, ModelRc, SharedString, Timer, TimerMode, VecModel};
use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

slint::include_modules!();
use view::*;

/// What the window shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Screen {
    Home,
    Game,
    /// The openings.
    Learn,
    /// Attack and defence.
    Lesson,
    Puzzles,
    Rush,
    Drills,
    Games,
    Progress,
}

/// GUI-thread state shared by all callbacks.
struct State {
    ctl: Controller,
    worker: AiWorker,
    /// Id of the search whose reply we are waiting for; other replies are stale.
    pending: Option<RequestId>,
    /// FEN of the position the "Computer played …" line describes.
    ai_note_fen: Option<String>,
    /// Learn mode, created on first use; it keeps its own board.
    trainer: Option<Trainer>,
    /// Attack and defence lessons, with their own board.
    teacher: Option<Teacher>,
    /// Tactics trainer, created on first use; it keeps its own board too.
    puzzles: Option<PuzzleTrainer>,
    /// Puzzle Rush, created on first use, with its own board.
    rush: Option<Rush>,
    /// Endgame drills, created on first use, with their own board.
    drills: Option<DrillTrainer>,
    /// Game review, created on first use, with its own board and engine thread.
    games: Option<games::Desk>,
    /// The coach for games against the computer, created on first use.
    coach: Option<coach::CoachDesk>,
    screen: Screen,
    /// What the board last showed: the screen, how many moves and pieces.
    shown: Cell<(Screen, usize, usize)>,
    settings: SettingsFile,
    sounds: Sounds,
    squares: Rc<VecModel<SquareData>>,
    moves: Rc<VecModel<MoveRow>>,
}

type Shared = Rc<RefCell<State>>;

impl State {
    /// Brings the coach and the computer up to date after any change of the game.
    fn sync(&mut self) {
        self.sync_coach();
        self.sync_ai();
    }

    /// Starts or cancels the computer's search to match the controller.
    fn sync_ai(&mut self) {
        if !self.ctl.thinking() && self.pending.take().is_some() {
            // The game changed under the search (undo, new game, AI off...).
            self.worker.stop();
        }
        if self.pending.is_none()
            && !self.coach_holds()
            && let Some(position) = self.ctl.computer_to_move()
        {
            let now = since_1970();
            let seed = now.as_secs() ^ u64::from(now.subsec_nanos()) << 20;
            self.pending = Some(self.worker.start_bot(position, self.ctl.depth(), seed));
            self.ctl.set_thinking(true);
        }
    }

    /// Collects finished searches; plays the move if it answers the latest request.
    fn collect_ai_replies(&mut self) -> Option<SearchInfo> {
        let mut played = None;
        while let Some(reply) = self.worker.try_reply() {
            if Some(reply.id) == self.pending {
                self.pending = None;
                self.ctl.play_computer_move(reply.info.best_move);
                played = Some(reply.info);
            }
        }
        played
    }
}

/// Opens the window and runs the event loop until it is closed.
pub fn run() -> Result<(), slint::PlatformError> {
    let ui = MainWindow::new()?;

    let weak = ui.as_weak();
    let worker = AiWorker::spawn_with_notify(move || {
        // Runs on the AI thread: only schedule work on the GUI thread.
        let _ = weak.upgrade_in_event_loop(|ui| ui.invoke_ai_finished());
    });

    let state: Shared = Rc::new(RefCell::new(State {
        ctl: Controller::default(),
        worker,
        pending: None,
        ai_note_fen: None,
        trainer: None,
        teacher: None,
        puzzles: None,
        rush: None,
        drills: None,
        games: None,
        coach: None,
        screen: Screen::Home,
        shown: Cell::new((Screen::Home, 0, 32)),
        settings: settings::load(&ui),
        sounds: Sounds::new(),
        squares: Rc::new(VecModel::default()),
        moves: Rc::new(VecModel::default()),
    }));
    {
        let mut st = state.borrow_mut();
        home::open(&mut st);
        ui.set_squares(ModelRc::from(Rc::clone(&st.squares)));
        ui.set_moves(ModelRc::from(Rc::clone(&st.moves)));
        refresh(&ui, &st);
    }

    settings::connect(&ui, &state);
    let names = BOTS.iter().map(|b| b.name.to_string());
    ui.global::<Bots>().set_names(string_model(names.collect()));
    home::connect(&ui, &state);
    learn::connect(&ui, &state);
    lessons::connect(&ui, &state);
    puzzles::connect(&ui, &state);
    let _rush_clock = rush::connect(&ui, &state);
    drills::connect(&ui, &state);
    overview::connect(&ui, &state);
    games::connect(&ui, &state);
    coach::connect(&ui, &state);
    ui.on_new_game(action(&ui, &state, Controller::new_game));
    ui.on_undo(action(&ui, &state, Controller::undo));
    ui.on_flip(action(&ui, &state, Controller::flip));
    ui.on_save(with_name(&ui, &state, Controller::save));
    ui.on_load(with_name(&ui, &state, Controller::load));

    let (w, s) = (ui.as_weak(), Rc::clone(&state));
    ui.on_square_clicked(move |index| {
        let square = u8::try_from(index).ok().and_then(|i| i.try_into().ok());
        if let (Some(ui), Some(square)) = (w.upgrade(), square) {
            let screen = s.try_borrow().map(|st| st.screen);
            match screen {
                Ok(Screen::Game) => update(&ui, &s, |ctl| ctl.click(square)),
                Ok(Screen::Learn) => learn::update(&ui, &s, |t| t.click(square)),
                Ok(Screen::Lesson) => lessons::update(&ui, &s, |t| t.click(square)),
                Ok(Screen::Puzzles) => puzzles::update(&ui, &s, |t| t.click(square)),
                Ok(Screen::Rush) => rush::update(&ui, &s, |r| r.click(square, Instant::now())),
                Ok(Screen::Drills) => drills::update(&ui, &s, |t| t.click(square)),
                Ok(Screen::Home | Screen::Games | Screen::Progress) => {} // only looked at
                Err(_) => {} // re-entrant callback: ignore rather than panic
            }
        }
    });

    let (w, s) = (ui.as_weak(), Rc::clone(&state));
    ui.on_promote(move |letter| {
        let Some(ui) = w.upgrade() else { return };
        let kind = letter
            .chars()
            .next()
            .and_then(|c| PieceKind::try_from(c).ok());
        if ui.get_puzzling() {
            return puzzles::update(&ui, &s, |t| t.promote(kind));
        }
        if ui.get_rushing() {
            return rush::update(&ui, &s, |r| r.promote(kind, Instant::now()));
        }
        if ui.get_drilling() {
            return drills::update(&ui, &s, |t| t.promote(kind));
        }
        update(&ui, &s, |ctl| match kind {
            Some(kind) => ctl.promote(kind),
            None => ctl.cancel_promotion(),
        });
    });

    let (w, s) = (ui.as_weak(), Rc::clone(&state));
    ui.on_vs_ai_toggled(move |on| {
        if let Some(ui) = w.upgrade() {
            if let Ok(mut st) = s.try_borrow_mut() {
                st.stop_coach();
            }
            update(&ui, &s, |ctl| ctl.set_vs_computer(on));
        }
    });

    let (w, s) = (ui.as_weak(), Rc::clone(&state));
    ui.on_depth_changed(move |depth| {
        let depth = u8::try_from(depth).unwrap_or(u8::MAX);
        if let Some(ui) = w.upgrade() {
            update(&ui, &s, |ctl| ctl.set_depth(depth));
        }
    });

    let (w, s) = (ui.as_weak(), Rc::clone(&state));
    ui.on_play_open(move || {
        if let (Some(ui), Ok(mut st)) = (w.upgrade(), s.try_borrow_mut()) {
            st.screen = Screen::Game;
            refresh(&ui, &st);
        }
    });

    let (w, s) = (ui.as_weak(), Rc::clone(&state));
    ui.on_ai_finished(move || {
        let (Some(ui), Ok(mut st)) = (w.upgrade(), s.try_borrow_mut()) else {
            return;
        };
        if let Some(info) = st.collect_ai_replies() {
            ui.set_ai_info(describe_search("Computer played", &info).into());
            st.ai_note_fen = Some(st.ctl.fen());
        }
        st.sync();
        refresh(&ui, &st);
    });

    // While the computer thinks, show its progress (read from the shared Mutex).
    let progress_timer = Timer::default();
    let (w, s) = (ui.as_weak(), Rc::clone(&state));
    progress_timer.start(TimerMode::Repeated, Duration::from_millis(150), move || {
        let (Some(ui), Ok(st)) = (w.upgrade(), s.try_borrow()) else {
            return;
        };
        if st.pending.is_some()
            && let Some(info) = st.worker.progress()
        {
            ui.set_ai_info(describe_search("Thinking", &info).into());
        }
    });

    ui.run()
}

/// Wraps a controller method as a no-argument Slint callback that also
/// refreshes the window afterwards (a higher-order function over actions).
fn action(ui: &MainWindow, state: &Shared, act: fn(&mut Controller)) -> impl Fn() + 'static {
    let (weak, state) = (ui.as_weak(), Rc::clone(state));
    move || {
        if let Some(ui) = weak.upgrade() {
            update(&ui, &state, act);
        }
    }
}

/// Like [`action`], for Save/Load which also need the directory and the name field.
fn with_name(
    ui: &MainWindow,
    state: &Shared,
    act: fn(&mut Controller, &Path, &str),
) -> impl Fn() + 'static {
    let (weak, state) = (ui.as_weak(), Rc::clone(state));
    move || {
        if let Some(ui) = weak.upgrade() {
            let name = ui.get_save_name();
            update(&ui, &state, |ctl| {
                act(ctl, Path::new(SAVE_DIR), name.trim())
            });
        }
    }
}

/// Runs `f` on the controller, starts/stops the AI as needed, and redraws.
fn update(ui: &MainWindow, state: &Shared, f: impl FnOnce(&mut Controller)) {
    let Ok(mut st) = state.try_borrow_mut() else {
        return; // re-entrant callback: ignore rather than panic
    };
    f(&mut st.ctl);
    st.sync();
    let fen = st.ctl.fen();
    if st.pending.is_none() && st.ai_note_fen.as_ref() != Some(&fen) {
        // The position changed since the computer's last move: its info is stale.
        st.ai_note_fen = None;
        ui.set_ai_info(SharedString::new());
    }
    refresh(ui, &st);
}
