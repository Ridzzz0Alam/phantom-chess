//! Game review: load games from a PGN file, step through one, see where it left the
//! opening book and which moves were mistakes. Slint-free; the engine runs elsewhere
//! (see [`GameReview::job`]). Nothing leaves the computer.

pub mod analysis;
pub mod explain;
mod famous;
pub mod left_book;
mod rating;
mod words;

use crate::controller::{Controller, SquareView};
use crate::game_log::{GameRecord, game_id};
use crate::own_puzzles::OwnPuzzle;
use analysis::{Analysis, Mistake};
use chess_core::ai::SearchInfo;
use chess_core::book::Opening;
use chess_core::pgn::{self, PgnGame, Replay};
use chess_core::{AnyGame, Color, Move, Position};
use left_book::Departure;
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use words::headline;

const HOW_TO: &str = "Learn from your own games! On chess.com, open a finished game, choose Share, then \
     PGN, and download it. Or select several games in your game history and download \
     them together. Then press Open PGN file.\nYour games stay on this computer.";

/// What is known about a game once the player's side is known.
#[derive(Clone, Debug)]
struct Review {
    departure: Option<Departure>,
    analysis: Analysis,
    /// The opponent's moves, checked after the player's.
    opponent: Analysis,
}

/// State of the Games screen.
#[derive(Debug)]
pub struct GameReview {
    book: Vec<Opening>,
    games: Vec<PgnGame>,
    selected: usize,
    /// The selected game; `None` without one, or if it has a mistake (see `message`).
    game: Option<Replay>,
    /// The player's name, if it could be told from the file.
    me: Option<String>,
    side: Option<Color>,
    /// Finished and unfinished reviews by game and side, kept while the file is open.
    reviews: HashMap<(usize, Color), Review>,
    /// Moves of the game on the board.
    ply: usize,
    board: Controller,
    /// Whether the games are the built-in famous ones: told, not judged.
    famous: bool,
    /// Whether a strong engine looks at the moves, so that it can tell brilliant ones.
    strong: bool,
    /// Why there is nothing to show.
    problem: String,
}

impl GameReview {
    /// Starts without games.
    pub fn new(book: Vec<Opening>) -> GameReview {
        GameReview {
            book,
            games: Vec::new(),
            selected: 0,
            game: None,
            me: None,
            side: None,
            reviews: HashMap::new(),
            ply: 0,
            board: Controller::default(),
            famous: false,
            strong: false,
            problem: HOW_TO.into(),
        }
    }

    /// Loads a PGN file. The games shown before stay if there is nothing to load.
    pub fn open(&mut self, path: &Path) {
        let file = path.file_name().unwrap_or_default().to_string_lossy();
        let games = fs::read(path)
            .map_err(|e| format!("Cannot read {file}: {e}."))
            // Old files may not be UTF-8; only names can suffer from that.
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
            .and_then(|text| pgn::parse(&text).map_err(|e| format!("{file}: {e}.")));
        match games {
            Ok(games) if !games.iter().any(PgnGame::has_moves) => {
                self.problem = format!("There are no chess games in {file}.");
            }
            Ok(games) => self.show_games(games),
            Err(problem) => self.problem = problem,
        }
    }

    fn show_games(&mut self, games: Vec<PgnGame>) {
        self.famous = false;
        self.me = guess_player(&games, self.me.take());
        self.games = games;
        self.reviews.clear();
        self.choose(0);
    }

    /// Shows another game of the file.
    pub fn choose(&mut self, index: usize) {
        let Some(game) = self.games.get(index) else {
            return;
        };
        self.selected = index;
        self.problem.clear();
        self.side = [Color::White, Color::Black]
            .into_iter()
            .filter(|_| !self.famous)
            .find(|&side| self.me.is_some() && game.tag(tag_of(side)) == self.me.as_deref());
        self.game = match game.replay() {
            Ok(replay) => Some(replay),
            Err(e) => {
                self.problem = format!("This game cannot be shown: {e}.");
                None
            }
        };
        self.prepare_review();
        self.go_to(0);
    }

    /// The player says which side they had.
    pub fn choose_side(&mut self, side: Color) {
        self.side = Some(side);
        let name = self.name(side);
        if !name.is_empty() {
            self.me = Some(name);
        }
        self.prepare_review();
        self.go_to(self.ply);
    }

    /// Starts all reviews again, for another engine.
    pub fn change_engine(&mut self, strong: bool) {
        self.strong = strong;
        self.reviews.clear();
        self.prepare_review();
    }

    fn prepare_review(&mut self) {
        let (Some(game), Some(side)) = (&self.game, self.side) else {
            return;
        };
        self.reviews
            .entry((self.selected, side))
            .or_insert_with(|| {
                let departure = left_book::find(&self.book, game, side);
                // The book's own moves need no checking.
                let (first, taught) = departure
                    .as_ref()
                    .map_or((0, Vec::new()), |d| (d.plies, d.options.clone()));
                Review {
                    departure,
                    analysis: Analysis::new(game.clone(), side, first, taught),
                    opponent: Analysis::of_opponent(game.clone(), side.opposite(), first),
                }
            });
    }

    fn review(&self) -> Option<&Review> {
        self.reviews.get(&(self.selected, self.side?))
    }

    /// What identifies the current analysis; engine results for another are stale.
    pub fn key(&self) -> (usize, Option<Color>) {
        (self.selected, self.side)
    }

    /// The position the engine should search next, and how deep.
    pub fn job(&self) -> Option<(Position, u8)> {
        let review = self.review()?;
        review.analysis.job().or_else(|| review.opponent.job())
    }

    /// Takes in the engine's result for [`GameReview::job`].
    pub fn answer(&mut self, info: SearchInfo) {
        if let Some(side) = self.side
            && let Some(review) = self.reviews.get_mut(&(self.selected, side))
        {
            if review.analysis.done() {
                review.opponent.answer(info);
            } else {
                review.analysis.answer(info);
            }
        }
    }

    /// Index of the chosen game.
    pub fn selected(&self) -> usize {
        self.selected
    }

    /// The side the player had, if known.
    pub fn side(&self) -> Option<Color> {
        self.side
    }

    /// Whether a game is on the board.
    pub fn has_game(&self) -> bool {
        self.game.is_some()
    }

    /// The name of the player of `side`, or empty.
    pub fn name(&self, side: Color) -> String {
        let game = self.games.get(self.selected);
        let name = game.and_then(|g| g.tag(tag_of(side)));
        name.unwrap_or_default().to_string()
    }

    /// Moves of the game on the board, and in all.
    pub fn ply(&self) -> (usize, usize) {
        (self.ply, self.game.as_ref().map_or(0, |g| g.moves.len()))
    }

    /// Whether the engine still has moves of the player to check; how many of how
    /// many it has.
    pub fn analysing(&self) -> Option<(usize, usize)> {
        let analysis = &self.review()?.analysis;
        (!analysis.done()).then(|| analysis.progress())
    }

    /// The game as kept for the progress page, once the player's moves are checked.
    pub fn record(&self, now: u64) -> Option<(u64, GameRecord)> {
        let (game, pgn) = (self.game.as_ref()?, self.games.get(self.selected)?);
        let accuracy = self.accuracy().0?;
        let date = date_of(pgn).unwrap_or_default().replace(' ', "");
        let moves: Vec<String> = game.moves.iter().map(Move::to_string).collect();
        let record = GameRecord {
            accuracy: (accuracy * 10.0).round() as u32,
            result: words::outcome(&pgn.result, self.side?).into(),
            reviewed: now,
            date: date.clone(),
        };
        Some((game_id(&date, &moves.join(" ")), record))
    }

    /// The mistakes found so far.
    pub fn mistakes(&self) -> &[Mistake] {
        self.review().map_or(&[], |r| &r.analysis.mistakes)
    }

    /// Every move in standard notation, with `?!`, `?` and `??` for bad
    /// ones and `!!` for brilliant ones. The first cell
    /// is `"…"` if Black moved first.
    pub fn cells(&self) -> Vec<String> {
        let Some(game) = &self.game else {
            return Vec::new();
        };
        let mut cells: Vec<String> = game
            .moves
            .iter()
            .zip(&game.positions)
            .enumerate()
            .map(|(ply, (&mv, position))| {
                let mark = self.label(ply).map_or("", rating::Label::mark);
                format!("{}{mark}", explain::san(position, mv))
            })
            .collect();
        if self.offset() == 1 {
            cells.insert(0, "…".into());
        }
        cells
    }

    /// The cell of the move just played, or `None` at the start.
    pub fn current_cell(&self) -> Option<usize> {
        self.ply.checked_sub(1).map(|i| i + self.offset())
    }

    /// Shows the position after the move in `cell`.
    pub fn go_to_cell(&mut self, cell: usize) {
        self.go_to((cell + 1).saturating_sub(self.offset()));
    }

    fn offset(&self) -> usize {
        let first = self.game.as_ref().and_then(|g| g.positions.first());
        usize::from(first.is_some_and(|p| p.side_to_move() == Color::Black))
    }

    /// Steps forward.
    pub fn next(&mut self) {
        self.go_to(self.ply + 1);
    }

    /// Steps back.
    pub fn back(&mut self) {
        self.go_to(self.ply.saturating_sub(1));
    }

    /// Jumps to the next mistake; after the last one, to the first again.
    pub fn next_mistake(&mut self) {
        let plies: Vec<usize> = self.mistakes().iter().map(|m| m.ply + 1).collect();
        let next = plies.iter().find(|&&p| p > self.ply).or(plies.first());
        if let Some(&ply) = next {
            self.go_to(ply);
        }
    }

    fn go_to(&mut self, ply: usize) {
        let Some(game) = &self.game else {
            self.ply = 0;
            self.board = Controller::default();
            return;
        };
        // A message about a file that could not be opened has been read by now.
        self.problem.clear();
        self.ply = ply.min(game.moves.len());
        // Set up from the position before, so that the last move is highlighted. The
        // whole game is not replayed: a board ends the game at a third repetition,
        // but some sites play on.
        let from = self.ply.saturating_sub(1);
        let set_up = |i: usize| AnyGame::from_fen(&game.positions[i].to_fen()).unwrap_or_default();
        self.board = Controller::with_game(set_up(from));
        if self.ply > from {
            self.board.play(game.moves[from]);
            if self.board.last_move().is_none() {
                self.board = Controller::with_game(set_up(self.ply));
            }
        }
        if self.side == Some(Color::Black) {
            self.board.flip();
        }
    }

    /// The board as the view draws it.
    pub fn squares(&self) -> Vec<SquareView> {
        self.board.squares()
    }

    /// The latest move and how many moves have been played, if any.
    pub fn last_move(&self) -> Option<(Move, usize)> {
        let (mv, _) = self.board.last_move()?;
        Some((mv, self.ply))
    }

    /// Whose move it is on the board.
    pub fn side_to_move(&self) -> Option<Color> {
        Some(self.game.as_ref()?.positions[self.ply].side_to_move())
    }

    /// The mistakes of this game as puzzles: find a better move than you did.
    pub fn puzzles(&self) -> Vec<OwnPuzzle> {
        let (Some(game), Some(pgn)) = (&self.game, self.games.get(self.selected)) else {
            return Vec::new();
        };
        let date = date_of(pgn).map_or(String::new(), |d| format!(" of {d}"));
        self.mistakes()
            .iter()
            .filter_map(|m| {
                // A puzzle starts with the opponent's move.
                let before = m.ply.checked_sub(1)?;
                let (position, played) = (&game.positions[m.ply], game.moves[m.ply]);
                let note = format!(
                    "Your game{date}: {} {}",
                    headline(&explain::san(position, played), m),
                    explain::explain(position, played, m)
                );
                OwnPuzzle::new(
                    &game.positions[before],
                    game.moves[before],
                    (m.best, played),
                    m.accepted.clone(),
                    &note,
                )
            })
            .collect()
    }
}

fn tag_of(side: Color) -> &'static str {
    match side {
        Color::White => "White",
        Color::Black => "Black",
    }
}

/// The date the game was played, unless it is unknown (`"????.??.??"`).
fn date_of(game: &PgnGame) -> Option<&str> {
    game.tag("Date").filter(|d| !d.contains('?'))
}

/// The one name that is in most of the games, or `before` (the name used so far) if
/// it still occurs. A single game does not tell.
fn guess_player(games: &[PgnGame], before: Option<String>) -> Option<String> {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for game in games {
        for name in [game.tag("White"), game.tag("Black")].into_iter().flatten() {
            *counts.entry(name).or_default() += 1;
        }
    }
    if before.as_deref().is_some_and(|b| counts.contains_key(b)) {
        return before;
    }
    let most = *counts.values().max().filter(|&&n| n > 1)?;
    let mut favourites = counts.iter().filter(|&(_, &n)| n == most);
    let (name, _) = favourites.next()?;
    favourites.next().is_none().then(|| (*name).to_string())
}

#[cfg(test)]
#[path = "games_tests.rs"]
mod tests;
