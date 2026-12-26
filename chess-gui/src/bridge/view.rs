//! Copies the Rust side's state into the window: the board, the moves and the
//! panel of the current screen.

use super::*;
use crate::bots::bot;

/// Copies the controller's state into the window's properties and models.
pub(super) fn refresh(ui: &MainWindow, st: &State) {
    let trainer = st.trainer.as_ref().filter(|_| st.screen == Screen::Learn);
    let teacher = st.teacher.as_ref().filter(|_| st.screen == Screen::Lesson);
    let puzzles = st.puzzles.as_ref().filter(|_| st.screen == Screen::Puzzles);
    let drills = st.drills.as_ref().filter(|_| st.screen == Screen::Drills);
    let rush = st.rush.as_ref().filter(|_| st.screen == Screen::Rush);
    let desk = st.games.as_ref().filter(|_| st.screen == Screen::Games);
    let review = desk.map(|d| &d.review);
    let shown = match st.screen {
        Screen::Home | Screen::Game | Screen::Progress => None,
        Screen::Learn => trainer.map(|t| (t.squares(), t.move_list(), t.last_move())),
        Screen::Lesson => teacher.map(|t| (t.squares(), Vec::new(), t.last_move())),
        Screen::Puzzles => puzzles.map(|p| (p.squares(), p.move_list(), p.last_move())),
        Screen::Rush => rush.map(|r| (r.squares(), Vec::new(), r.last_move())),
        Screen::Drills => drills.map(|d| (d.squares(), d.move_list(), d.last_move())),
        // The whole game, so the list is filled in `games::show`.
        Screen::Games => review.map(|g| (g.squares(), Vec::new(), g.last_move())),
    };
    let (squares, moves, last) =
        shown.unwrap_or_else(|| (st.ctl.squares(), st.ctl.move_list(), st.ctl.last_move()));
    let played = last.map_or(0, |(_, count)| count);
    let pieces = squares.iter().filter(|v| v.piece.is_some()).count();
    let (screen_before, played_before, pieces_before) =
        st.shown.replace((st.screen, played, pieces));
    let is_new = screen_before == st.screen && played > played_before;
    if is_new && st.settings.log.sound {
        let game_over = st.screen == Screen::Game && st.ctl.game().is_some_and(AnyGame::is_over);
        st.sounds.play(if game_over {
            Sound::GameOver
        } else if squares.iter().any(|v| v.check) {
            Sound::Check
        } else if pieces < pieces_before {
            Sound::Capture
        } else {
            Sound::Move
        });
    }
    let slide = last
        .filter(|_| is_new)
        .and_then(|(mv, _)| slide_from(&squares, mv));
    let white_at_bottom = squares.first().is_some_and(|v| v.square.rank() == 7);
    let squares: Vec<SquareData> = squares
        .iter()
        .map(|v| SquareData {
            slide_cols: slide.filter(|s| s.0 == v.square).map_or(0, |s| s.1),
            slide_rows: slide.filter(|s| s.0 == v.square).map_or(0, |s| s.2),
            marked: teacher.is_some_and(|t| t.marks().contains(&v.square)),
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
    ui.set_home(st.screen == Screen::Home);
    if st.screen == Screen::Home {
        home::show(ui, st);
    }
    ui.set_lesson(teacher.is_some());
    if let Some(t) = teacher {
        lessons::show(ui, t);
    }
    ui.set_puzzling(puzzles.is_some());
    if let Some(p) = puzzles {
        puzzles::show(ui, p);
    }
    ui.set_rushing(rush.is_some());
    if let Some(r) = rush {
        rush::show(ui, r);
    }
    ui.set_drilling(st.screen == Screen::Drills);
    if st.screen == Screen::Drills {
        drills::show(ui, st);
    }
    ui.set_progress(st.screen == Screen::Progress);
    ui.set_reviewing(review.is_some());
    if let Some(g) = review {
        games::show(ui, g);
    }
    coach::show(ui, st);
    ui.set_opening(st.ctl.opening().unwrap_or_default().into());
    ui.set_status(st.ctl.status().into());
    ui.set_promoting(match st.screen {
        Screen::Game => st.ctl.promotion_pending(),
        // These never wait for a promotion.
        Screen::Home | Screen::Learn | Screen::Lesson | Screen::Games | Screen::Progress => false,
        Screen::Puzzles => puzzles.is_some_and(PuzzleTrainer::promotion_pending),
        Screen::Rush => rush.is_some_and(Rush::promotion_pending),
        Screen::Drills => drills.is_some_and(DrillTrainer::promotion_pending),
    });
    let to_move = match st.screen {
        Screen::Puzzles => puzzles.map(PuzzleTrainer::solver),
        Screen::Rush => rush.map(Rush::solver),
        Screen::Drills => Some(Color::White), // the player's side
        Screen::Games => review.and_then(GameReview::side_to_move),
        Screen::Lesson => teacher.and_then(Teacher::side_to_move),
        Screen::Home | Screen::Game | Screen::Learn | Screen::Progress => {
            st.ctl.game().and_then(AnyGame::side_to_move)
        }
    };
    show_result(ui, &st.ctl);
    ui.set_white_to_move(to_move == Some(Color::White));
    ui.set_white_at_bottom(white_at_bottom);
    ui.set_vs_ai(st.ctl.computer_side().is_some());
    ui.set_computer_white(st.ctl.computer_side() == Some(Color::White));
    let bots = ui.global::<Bots>();
    bots.set_name(bot(st.ctl.depth()).name.into());
    bots.set_about(bot(st.ctl.depth()).about.into());
    ui.set_depth(i32::from(st.ctl.depth()));
}

/// The result of a finished game, from the player's point of view.
fn show_result(ui: &MainWindow, ctl: &Controller) {
    let result = ctl.game().and_then(AnyGame::result);
    let (title, reason) = result.map_or_else(Default::default, |r| {
        result_words(r, ctl.computer_side(), bot(ctl.depth()).name)
    });
    let winner = result.and_then(GameResult::winner);
    // With two players at the board, every win is a win.
    ui.set_result_won(winner.is_some() && winner != ctl.computer_side());
    ui.set_result_reason(reason.into());
    ui.set_result(title.into());
}

/// `("You won!", "by checkmate")`; `bot` is the name of the computer's character.
pub(super) fn result_words(
    result: GameResult,
    computer: Option<Color>,
    bot: &str,
) -> (String, String) {
    let title = match (result.winner(), computer) {
        (None, _) => "Draw".into(),
        (Some(winner), None) => format!("{winner} won!"),
        (Some(winner), Some(computer)) if winner == computer => format!("{bot} won"),
        (Some(_), Some(_)) => "You won!".into(),
    };
    let reason = match result {
        GameResult::WhiteWins(why) | GameResult::BlackWins(why) => format!("by {why}"),
        GameResult::Draw(why) => format!("by {why}"),
    };
    (title, reason)
}

/// Where the piece that just moved slides in from: its square now, and how many
/// columns and rows away it started on the board as displayed.
pub(super) fn slide_from(squares: &[SquareView], mv: Move) -> Option<(Square, i32, i32)> {
    let from = squares.iter().find(|v| v.square == mv.from)?;
    let to = squares.iter().find(|v| v.square == mv.to)?;
    Some((
        mv.to,
        i32::from(from.col) - i32::from(to.col),
        i32::from(from.row) - i32::from(to.row),
    ))
}

/// Splits a move list line such as `"1. e4  e5"` into its columns.
pub(super) fn move_row(line: &str) -> MoveRow {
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
pub(super) fn since_1970() -> Duration {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
}

/// A Slint model holding `items`.
pub(super) fn string_model(items: Vec<String>) -> ModelRc<SharedString> {
    let items: Vec<SharedString> = items.into_iter().map(Into::into).collect();
    ModelRc::from(Rc::new(VecModel::from(items)))
}

/// Converts the Slint-free [`SquareView`] into the generated `SquareData` struct.
pub(super) fn square_data(v: &SquareView) -> SquareData {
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
        marked: false,
        file_label: label(v.file_label),
        rank_label: label(v.rank_label),
        slide_cols: 0,
        slide_rows: 0,
    }
}

/// "Thinking: depth 4, best e2e4 (+0.35), 12345 nodes".
pub(super) fn describe_search(what: &str, info: &SearchInfo) -> String {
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

#[cfg(test)]
mod tests {
    use super::*;
    use chess_core::{DrawReason, WinReason};

    #[test]
    fn the_result_is_told_from_the_players_side() {
        let white = GameResult::WhiteWins(WinReason::Checkmate);
        let title = |computer| result_words(white, computer, "Pip").0;
        assert_eq!(title(Some(Color::Black)), "You won!");
        assert_eq!(title(Some(Color::White)), "Pip won");
        assert_eq!(title(None), "White won!");
        let draw = GameResult::Draw(DrawReason::FiftyMoveRule);
        let words = ("Draw".to_string(), "by the 50-move rule".to_string());
        assert_eq!(result_words(draw, None, "Pip"), words);
    }
}
