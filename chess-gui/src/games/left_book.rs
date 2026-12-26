//! Finds where a game left the opening book of Learn mode.

use super::explain::san;
use chess_core::book::{Opening, Step};
use chess_core::pgn::Replay;
use chess_core::{Color, Move, Position};
use std::collections::HashMap;

/// Where the game and the book part.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Departure {
    /// Moves of the game that end in a position of the book.
    pub plies: usize,
    /// The book's moves in the last of those positions.
    pub options: Vec<Move>,
    /// The first move outside the book, e.g. `"4. d4"`, or empty.
    pub at: String,
    /// What happened, in simple words.
    pub text: String,
    /// The same in a few words, for a move that needs other explanations too.
    pub short: String,
}

/// Position -> the openings that reach it, with the book's next move.
type Known<'a> = HashMap<u64, Vec<(&'a Opening, Option<&'a Step>)>>;

/// Every position in the openings taught for `player`'s side.
fn known_positions(book: &[Opening], player: Color) -> Option<Known<'_>> {
    let mut known = Known::new();
    for opening in book.iter().filter(|o| o.side == player) {
        for line in &opening.lines {
            let mut position = Position::startpos();
            for step in line.steps.iter().map(Some).chain([None]) {
                let key = position.repetition_key();
                known.entry(key).or_default().push((opening, step));
                if let Some(step) = step {
                    // The book's moves are legal (checked when it is parsed).
                    position.make_move(step.mv).ok()?;
                }
            }
        }
    }
    Some(known)
}

/// The moves the book teaches the side to move in `position`.
pub fn taught<'a>(book: &'a [Opening], position: &Position) -> Vec<&'a Step> {
    let known = known_positions(book, position.side_to_move());
    let here = known.and_then(|mut k| k.remove(&position.repetition_key()));
    let mut steps: Vec<&Step> = Vec::new();
    for step in here.into_iter().flatten().filter_map(|(_, step)| step) {
        if !steps.iter().any(|s| s.mv == step.mv) {
            steps.push(step);
        }
    }
    steps
}

/// Compares the game with every opening taught for `player`'s side. Positions are
/// compared, not moves, so the same position in another move order counts.
pub fn find(book: &[Opening], game: &Replay, player: Color) -> Option<Departure> {
    let known = known_positions(book, player)?;
    let (plies, here) = game
        .positions
        .iter()
        .enumerate()
        .rev()
        .find_map(|(i, p)| Some((i, known.get(&p.repetition_key())?)))?;

    let mut names: Vec<&str> = here.iter().map(|(o, _)| o.name.as_str()).collect();
    names.dedup();
    let opening = match names[..] {
        [name] => Some(name),
        _ => None, // several openings start like this
    };
    let mut next: Vec<&Step> = Vec::new();
    for step in here.iter().filter_map(|(_, step)| *step) {
        if !next.iter().any(|s| s.mv == step.mv) {
            next.push(step);
        }
    }
    let position = &game.positions[plies];
    let by_player = position.side_to_move() == player;
    let played = game.moves.get(plies).map(|&mv| san(position, mv));
    let at = played.as_ref().map_or(String::new(), |played| {
        format!("{} {played}", position.move_number())
    });
    let options: Vec<&str> = next.iter().map(|s| s.san.as_str()).collect();
    let options = options.join(" or ");
    let named = opening.map_or(String::new(), |name| format!(" ({name})"));
    let short = if by_player && !next.is_empty() {
        format!("Here you also left your opening book; its move is {options}.")
    } else {
        String::new()
    };
    let text = match played {
        None => format!("The whole game followed your opening book{named}."),
        Some(_) if next.is_empty() => format!(
            "You know this opening{named} to the end of its lesson. From here on you were on \
             your own. Well done!"
        ),
        Some(played) if by_player => {
            let why = match next[..] {
                [step] if !step.comment.is_empty() => format!(" {}", step.comment),
                _ => String::new(),
            };
            format!(
                "Here you left your opening book{named}. You played {played}; the book's move \
                 is {options}.{why}"
            )
        }
        Some(played) => {
            let plan = here.first().filter(|_| opening.is_some());
            let plan = plan.map_or(
                "Take the centre, bring out your pieces and castle.",
                |(o, _)| o.idea.as_str(),
            );
            format!(
                "Your opponent left the opening book{named} with {played}; the book expects \
                 {options}. Do not worry, follow the plan: {plan}"
            )
        }
    };
    Some(Departure {
        plies,
        options: next.iter().map(|s| s.mv).collect(),
        at,
        text,
        short,
    })
}
