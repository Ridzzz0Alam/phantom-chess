//! Game review's half of the bridge: the file dialog, the engine thread that looks
//! for mistakes, and view updates for [`GameReview`].

use super::{Games, MainWindow, Screen, Shared, State, move_row, puzzles, refresh};
use super::{since_1970, string_model};
use crate::ai_worker::{AiWorker, RequestId};
use crate::game_log::GameFile;
use crate::games::GameReview;
use crate::save::SAVE_DIR;
use crate::uci::installed_stockfish;
use chess_core::{Color, book};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// The review together with its engine. It has a thread of its own, so a game
/// against the computer can go on meanwhile.
pub(super) struct Desk {
    pub(super) review: GameReview,
    worker: AiWorker,
    /// The search whose result we wait for, and the game it belongs to.
    pending: Option<(RequestId, (usize, Option<Color>))>,
    /// Accuracy of all games reviewed so far.
    log: GameFile,
    /// A problem with that file, or empty.
    warning: String,
    /// The engine to use instead of the built-in one.
    engine: Option<PathBuf>,
    /// Why that engine is not used any more, or empty.
    engine_problem: String,
}

impl Desk {
    /// Gives the engine its next position, if it is not busy with this game.
    fn keep_searching(&mut self) {
        let key = self.review.key();
        if self.pending.is_some_and(|(_, k)| k == key) {
            return;
        }
        self.pending = self.review.job().map(|(position, depth)| {
            let id = match &self.engine {
                Some(path) => self.worker.start_outside(position, path.clone(), depth),
                None => self.worker.start(position, depth),
            };
            (id, key)
        });
        if self.pending.is_none() {
            self.worker.stop();
        }
    }

    /// Reviews with another engine from now on, or with the built-in one.
    fn use_engine(&mut self, engine: Option<PathBuf>) {
        self.pending = None;
        self.review.change_engine(engine.is_some());
        self.engine = engine;
    }

    /// What is wrong at the moment, or empty.
    fn problems(&self) -> String {
        let all = [self.engine_problem.as_str(), self.warning.as_str()];
        all.join(" ").trim().to_string()
    }

    /// Saves the accuracy of the game once it is known.
    fn save_accuracy(&mut self) {
        if let Some((id, record)) = self.review.record(since_1970().as_secs())
            && self.log.log.record(id, record)
        {
            self.warning = match self.log.save() {
                Ok(()) => String::new(),
                Err(e) => format!("The accuracy could not be saved: {e}."),
            };
        }
    }

    /// Takes in finished searches; true if one was still wanted.
    fn collect(&mut self) -> bool {
        let mut wanted = false;
        while let Some(reply) = self.worker.try_reply() {
            if self.pending == Some((reply.id, self.review.key())) {
                self.pending = None;
                if reply.failed {
                    self.use_engine(None);
                    self.engine_problem =
                        "The chosen program could not be used as a chess engine. The \
                                           built-in engine continues."
                            .into();
                } else {
                    self.review.answer(reply.info);
                }
                wanted = true;
            }
        }
        wanted
    }
}

/// Connects the Games panel's callbacks.
pub(super) fn connect(ui: &MainWindow, state: &Shared) {
    let panel = ui.global::<Games>();
    let (weak, shared) = (ui.as_weak(), Rc::clone(state));
    panel.on_open(move || {
        let (Some(ui), Ok(mut st)) = (weak.upgrade(), shared.try_borrow_mut()) else {
            return;
        };
        open(&ui, &mut st);
        refresh(&ui, &st);
    });

    let (weak, shared) = (ui.as_weak(), Rc::clone(state));
    panel.on_open_file(move || {
        let Some(ui) = weak.upgrade() else { return };
        // The dialog blocks the window, but not its event loop.
        let dialog = rfd::AsyncFileDialog::new()
            .set_title("Open games")
            .add_filter("Chess games (PGN)", &["pgn", "txt"])
            .set_parent(&ui.window().window_handle())
            .pick_file();
        let (weak, shared) = (weak.clone(), Rc::clone(&shared));
        // Fails only if there is no event loop, and then there are no clicks either.
        let _ = slint::spawn_local(async move {
            let path: Option<PathBuf> = dialog.await.map(|file| file.path().to_path_buf());
            if let (Some(ui), Some(path)) = (weak.upgrade(), path) {
                update(&ui, &shared, |g| g.open(&path));
            }
        });
    });

    let (weak, shared) = (ui.as_weak(), Rc::clone(state));
    panel.on_change_engine(move || {
        let Some(ui) = weak.upgrade() else { return };
        let outside = shared
            .try_borrow()
            .is_ok_and(|st| st.settings.log.engine.is_some());
        if outside {
            return choose_engine(&ui, &shared, None);
        }
        if let Some(path) = installed_stockfish() {
            return choose_engine(&ui, &shared, Some(path));
        }
        let dialog = rfd::AsyncFileDialog::new()
            .set_title("Where is Stockfish? (Free at stockfishchess.org/download)")
            .set_parent(&ui.window().window_handle())
            .pick_file();
        let (weak, shared) = (weak.clone(), Rc::clone(&shared));
        let _ = slint::spawn_local(async move {
            let path = dialog.await.map(|file| file.path().to_path_buf());
            if let (Some(ui), Some(path)) = (weak.upgrade(), path) {
                choose_engine(&ui, &shared, Some(path));
            }
        });
    });

    panel.on_open_famous(action(ui, state, GameReview::open_famous));
    panel.on_back(action(ui, state, GameReview::back));
    panel.on_next(action(ui, state, GameReview::next));
    panel.on_next_mistake(action(ui, state, GameReview::next_mistake));
    panel.on_game_chosen(with_index(ui, state, GameReview::choose));
    panel.on_cell_chosen(with_index(ui, state, GameReview::go_to_cell));

    let (weak, shared) = (ui.as_weak(), Rc::clone(state));
    panel.on_side_chosen(move |white| {
        let side = if white { Color::White } else { Color::Black };
        if let Some(ui) = weak.upgrade() {
            update(&ui, &shared, |g| g.choose_side(side));
        }
    });

    let (weak, shared) = (ui.as_weak(), Rc::clone(state));
    panel.on_practise(move || {
        let (Some(ui), Ok(mut st)) = (weak.upgrade(), shared.try_borrow_mut()) else {
            return;
        };
        let mistakes = st.games.as_ref().map(|d| d.review.puzzles());
        puzzles::practise_own(&mut st, mistakes.unwrap_or_default());
        refresh(&ui, &st);
    });

    let (weak, shared) = (ui.as_weak(), Rc::clone(state));
    ui.on_review_finished(move || {
        let (Some(ui), Ok(mut st)) = (weak.upgrade(), shared.try_borrow_mut()) else {
            return;
        };
        let st = &mut *st;
        let Some(desk) = &mut st.games else { return };
        let known = desk.review.cells();
        let wanted = desk.collect();
        desk.keep_searching();
        desk.save_accuracy();
        ui.global::<Games>().set_warning(desk.problems().into());
        if desk.engine.is_none() && st.settings.log.engine.take().is_some() {
            let _ = st.settings.save(); // the engine has failed
            ui.global::<Games>().set_outside_engine(false);
        }
        // Only what can have changed: redrawing the board would cut off a sliding piece,
        // and refilling the list of games would disturb the open drop-down.
        if wanted {
            show_findings(&ui, &desk.review);
            if desk.review.cells() != known {
                show_moves(&ui, &desk.review);
            }
        }
    });
}

/// Enters game review, starting its engine thread the first time.
fn open(ui: &MainWindow, st: &mut State) {
    if st.games.is_none() {
        let openings = match book::openings() {
            Ok(openings) => openings,
            Err(e) => return st.ctl.set_status(e.to_string()),
        };
        let weak = ui.as_weak();
        let worker = AiWorker::spawn_with_notify(move || {
            // Runs on the engine thread: only schedule work on the GUI thread.
            let _ = weak.upgrade_in_event_loop(|ui| ui.invoke_review_finished());
        });
        let path = Path::new(SAVE_DIR).join("games.txt");
        let (log, warning) = GameFile::open(path, since_1970().as_secs());
        let warning = warning.unwrap_or_default();
        let engine = st.settings.log.engine.as_ref().map(PathBuf::from);
        let mut review = GameReview::new(openings);
        review.change_engine(engine.is_some());
        ui.global::<Games>().set_warning(warning.as_str().into());
        ui.global::<Games>().set_outside_engine(engine.is_some());
        st.games = Some(Desk {
            review,
            worker,
            pending: None,
            log,
            warning,
            engine,
            engine_problem: String::new(),
        });
    }
    st.screen = Screen::Games;
}

/// Switches to the engine at `path`, or to the built-in one, and remembers it.
fn choose_engine(ui: &MainWindow, state: &Shared, path: Option<PathBuf>) {
    let Ok(mut st) = state.try_borrow_mut() else {
        return;
    };
    let st = &mut *st;
    let Some(desk) = &mut st.games else { return };
    st.settings.log.engine = path.as_ref().map(|p| p.to_string_lossy().into_owned());
    // If it cannot be saved, the choice still holds until the app is closed.
    let _ = st.settings.save();
    ui.global::<Games>().set_outside_engine(path.is_some());
    desk.engine_problem.clear();
    desk.use_engine(path);
    desk.keep_searching();
    ui.global::<Games>().set_warning(desk.problems().into());
    refresh(ui, st);
}

/// Runs `f` on the review, keeps the engine busy with the right game, and redraws.
fn update(ui: &MainWindow, state: &Shared, f: impl FnOnce(&mut GameReview)) {
    let Ok(mut st) = state.try_borrow_mut() else {
        return; // re-entrant callback: ignore rather than panic
    };
    if let Some(desk) = &mut st.games {
        f(&mut desk.review);
        desk.keep_searching();
    }
    refresh(ui, &st);
}

/// Wraps a review method as a no-argument Slint callback.
fn action(ui: &MainWindow, state: &Shared, act: fn(&mut GameReview)) -> impl Fn() + 'static {
    let (weak, state) = (ui.as_weak(), Rc::clone(state));
    move || {
        if let Some(ui) = weak.upgrade() {
            update(&ui, &state, act);
        }
    }
}

/// Like [`action`], for callbacks that pass an index.
fn with_index(
    ui: &MainWindow,
    state: &Shared,
    act: fn(&mut GameReview, usize),
) -> impl Fn(i32) + 'static {
    let (weak, state) = (ui.as_weak(), Rc::clone(state));
    move |index| {
        if let (Some(ui), Ok(index)) = (weak.upgrade(), usize::try_from(index)) {
            update(&ui, &state, |g| act(g, index));
        }
    }
}

fn number(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

/// Copies the review's state into the panel.
pub(super) fn show(ui: &MainWindow, g: &GameReview) {
    let panel = ui.global::<Games>();
    // Model before index: replacing a model resets the drop-down's index.
    panel.set_titles(string_model(g.titles()));
    panel.set_selected(number(g.selected()));
    show_moves(ui, g);
    panel.set_famous(g.famous());
    panel.set_loaded(g.has_game());
    panel.set_white_name(g.name(Color::White).into());
    panel.set_black_name(g.name(Color::Black).into());
    panel.set_side_known(g.side().is_some());
    panel.set_played_white(g.side() == Some(Color::White));
    let (ply, plies) = g.ply();
    panel.set_at_start(ply == 0);
    panel.set_at_end(ply == plies);
    show_findings(ui, g);
}

/// The move table, where mistakes are marked.
fn show_moves(ui: &MainWindow, g: &GameReview) {
    let panel = ui.global::<Games>();
    let rows: Vec<_> = g
        .cells()
        .chunks(2)
        .enumerate()
        .map(|(i, pair)| {
            let mark = |cell: Option<&String>| {
                cell.map_or(0, |c| match () {
                    () if c.ends_with("??") => 2,
                    () if c.ends_with('?') => 1,
                    () if c.ends_with("?!") => 3,
                    () if c.ends_with("!!") => 4,
                    () => 0,
                })
            };
            let mut row = move_row(&format!("{}. {}", i + 1, pair.join("  ")));
            row.white_mistake = mark(pair.first());
            row.black_mistake = mark(pair.get(1));
            row
        })
        .collect();
    panel.set_moves(ModelRc::from(Rc::new(VecModel::from(rows))));
    panel.set_current(g.current_cell().map_or(-1, number));
}

/// What the engine has found so far.
fn show_findings(ui: &MainWindow, g: &GameReview) {
    let panel = ui.global::<Games>();
    panel.set_message(g.message().into());
    panel.set_summary(g.summary().into());
    let percent = |a: Option<f64>| a.map_or_else(|| "…".into(), |a| format!("{a:.1}").into());
    let (mine, theirs) = g.accuracy();
    panel.set_accuracy(percent(mine));
    panel.set_opponent_accuracy(percent(theirs));
    panel.set_mistakes(number(g.mistakes().len()));
    let progress = g.analysing();
    panel.set_analysing(progress.is_some());
    if let Some((done, all)) = progress {
        panel.set_analysis_progress(format!("Checking {done} / {all}").into());
    }
}
