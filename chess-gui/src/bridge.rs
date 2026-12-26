//! Glue between the Slint window (`ui/board.slint`) and the Rust side:
//! [`Controller`] for the game, [`AiWorker`] for the computer, and (in
//! `bridge/`) [`Trainer`] for Learn mode, [`PuzzleTrainer`] for puzzles and
//! [`GameReview`](crate::games::GameReview) for the player's own games.
//!
//! Threading: everything here runs on the GUI thread. The AI thread never
//! touches the window; when a search ends, its notify closure posts
//! `ai-finished` into the event loop (`upgrade_in_event_loop`), and that
//! handler collects the reply with the non-blocking `try_reply`.

mod coach;
mod games;
mod learn;
mod puzzles;

use crate::ai_worker::{AiWorker, RequestId};
use crate::controller::{Controller, SquareView};
use crate::puzzles::PuzzleTrainer;
use crate::save::SAVE_DIR;
use crate::trainer::Trainer;
use chess_core::ai::{MATE, SearchInfo};
use chess_core::{AnyGame, Color, Move, PieceKind, Square};
use slint::{ComponentHandle, ModelRc, SharedString, Timer, TimerMode, VecModel};
use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

slint::include_modules!();

/// What the window shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Screen {
    Game,
    Learn,
    Puzzles,
    Games,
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
    /// Tactics trainer, created on first use; it keeps its own board too.
    puzzles: Option<PuzzleTrainer>,
    /// Game review, created on first use, with its own board and engine thread.
    games: Option<games::Desk>,
    /// The coach for games against the computer, created on first use.
    coach: Option<coach::CoachDesk>,
    screen: Screen,
    /// What the board last showed: the screen, and how many moves.
    shown: Cell<(Screen, usize)>,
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
            self.pending = Some(self.worker.start(position, self.ctl.depth()));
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
        puzzles: None,
        games: None,
        coach: None,
        screen: Screen::Game,
        shown: Cell::new((Screen::Game, 0)),
        squares: Rc::new(VecModel::default()),
        moves: Rc::new(VecModel::default()),
    }));
    {
        let st = state.borrow();
        ui.set_squares(ModelRc::from(Rc::clone(&st.squares)));
        ui.set_moves(ModelRc::from(Rc::clone(&st.moves)));
        refresh(&ui, &st);
    }

    learn::connect(&ui, &state);
    puzzles::connect(&ui, &state);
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
                Ok(Screen::Puzzles) => puzzles::update(&ui, &s, |t| t.click(square)),
                Ok(Screen::Games) => {} // games are only looked at
                Err(_) => {}            // re-entrant callback: ignore rather than panic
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

/// Copies the controller's state into the window's properties and models.
fn refresh(ui: &MainWindow, st: &State) {
    let trainer = st.trainer.as_ref().filter(|_| st.screen == Screen::Learn);
    let puzzles = st.puzzles.as_ref().filter(|_| st.screen == Screen::Puzzles);
    let desk = st.games.as_ref().filter(|_| st.screen == Screen::Games);
    let review = desk.map(|d| &d.review);
    let (squares, moves, last) = match (trainer, puzzles, review) {
        (Some(t), _, _) => (t.squares(), t.move_list(), t.last_move()),
        (_, Some(p), _) => (p.squares(), p.move_list(), p.last_move()),
        // The whole game, so the list is filled in `games::show`.
        (_, _, Some(g)) => (g.squares(), Vec::new(), g.last_move()),
        _ => (st.ctl.squares(), st.ctl.move_list(), st.ctl.last_move()),
    };
    let played = last.map_or(0, |(_, count)| count);
    let (screen_before, played_before) = st.shown.replace((st.screen, played));
    let is_new = screen_before == st.screen && played > played_before;
    let slide = last
        .filter(|_| is_new)
        .and_then(|(mv, _)| slide_from(&squares, mv));
    let white_at_bottom = squares.first().is_some_and(|v| v.square.rank() == 7);
    let squares: Vec<SquareData> = squares
        .iter()
        .map(|v| SquareData {
            slide_cols: slide.filter(|s| s.0 == v.square).map_or(0, |s| s.1),
            slide_rows: slide.filter(|s| s.0 == v.square).map_or(0, |s| s.2),
            ..square_data(v)
        })
        .collect();
    st.squares.set_vec(squares);
    let moves: Vec<MoveRow> = moves.iter().map(|m| move_row(m)).collect();
    st.moves.set_vec(moves);
    ui.set_learning(trainer.is_some());
    if let Some(t) = trainer {
        learn::show(ui, t);
    }
    ui.set_puzzling(puzzles.is_some());
    if let Some(p) = puzzles {
        puzzles::show(ui, p);
    }
    ui.set_reviewing(review.is_some());
    if let Some(g) = review {
        games::show(ui, g);
    }
    coach::show(ui, st);
    ui.set_opening(st.ctl.opening().unwrap_or_default().into());
    ui.set_status(st.ctl.status().into());
    ui.set_promoting(match st.screen {
        Screen::Game => st.ctl.promotion_pending(),
        Screen::Learn | Screen::Games => false, // never wait for a promotion
        Screen::Puzzles => puzzles.is_some_and(PuzzleTrainer::promotion_pending),
    });
    let to_move = match (puzzles, review) {
        (Some(p), _) => Some(p.solver()),
        (_, Some(g)) => g.side_to_move(),
        _ => st.ctl.game().and_then(AnyGame::side_to_move),
    };
    ui.set_white_to_move(to_move == Some(Color::White));
    ui.set_white_at_bottom(white_at_bottom);
    ui.set_vs_ai(st.ctl.computer_side().is_some());
    ui.set_computer_white(st.ctl.computer_side() == Some(Color::White));
    ui.set_depth(i32::from(st.ctl.depth()));
}

/// Where the piece that just moved slides in from: its square now, and how many
/// columns and rows away it started on the board as displayed.
fn slide_from(squares: &[SquareView], mv: Move) -> Option<(Square, i32, i32)> {
    let from = squares.iter().find(|v| v.square == mv.from)?;
    let to = squares.iter().find(|v| v.square == mv.to)?;
    Some((
        mv.to,
        i32::from(from.col) - i32::from(to.col),
        i32::from(from.row) - i32::from(to.row),
    ))
}

/// Splits a move list line such as `"1. e4  e5"` into its columns.
fn move_row(line: &str) -> MoveRow {
    let (number, moves) = line.split_once(' ').unwrap_or((line, ""));
    let (white, black) = moves.split_once("  ").unwrap_or((moves, ""));
    MoveRow {
        number: number.into(),
        white: white.into(),
        black: black.into(),
        ..MoveRow::default()
    }
}

/// The Unix time; the trainers use it to schedule reviews.
fn since_1970() -> Duration {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
}

/// A Slint model holding `items`.
fn string_model(items: Vec<String>) -> ModelRc<SharedString> {
    let items: Vec<SharedString> = items.into_iter().map(Into::into).collect();
    ModelRc::from(Rc::new(VecModel::from(items)))
}

/// Converts the Slint-free [`SquareView`] into the generated `SquareData` struct.
fn square_data(v: &SquareView) -> SquareData {
    let label = |c: Option<char>| c.map(String::from).unwrap_or_default().into();
    SquareData {
        index: i32::from(u8::from(v.square)),
        row: i32::from(v.row),
        col: i32::from(v.col),
        kind: v
            .piece
            .map(|p| SharedString::from(p.kind.to_char().to_string()))
            .unwrap_or_default(),
        white_piece: v.piece.is_some_and(|p| p.color == Color::White),
        light: v.light,
        selected: v.selected,
        target: v.target,
        last_move: v.last_move,
        check: v.check,
        file_label: label(v.file_label),
        rank_label: label(v.rank_label),
        slide_cols: 0,
        slide_rows: 0,
    }
}

/// "Thinking: depth 4, best e2e4 (+0.35), 12345 nodes".
fn describe_search(what: &str, info: &SearchInfo) -> String {
    let best = info
        .best_move
        .map_or_else(|| "—".to_string(), |m| m.to_string());
    let score = if info.is_mate_score() {
        let plies = MATE - info.score.abs();
        let sign = if info.score > 0 { "" } else { "-" };
        format!("{sign}M{}", (plies + 1) / 2)
    } else {
        format!("{:+.2}", f64::from(info.score) / 100.0)
    };
    format!(
        "{what}: {best} ({score}), depth {}, {} nodes",
        info.depth, info.nodes
    )
}
