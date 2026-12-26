//! What the Games screen says: titles, the summary line and the coach's messages.

use super::analysis::{Mistake, Verdict};
use super::{GameReview, date_of, explain};
use chess_core::Color;
use chess_core::pgn::PgnGame;

impl GameReview {
    /// Entries for the list of games, e.g. `"2026.12.20  vs opponent, won"`.
    pub fn titles(&self) -> Vec<String> {
        if self.famous {
            return self.famous_titles();
        }
        self.games.iter().map(|g| self.title(g)).collect()
    }

    fn title(&self, game: &PgnGame) -> String {
        let date = date_of(game).map_or(String::new(), |d| format!("{d}  "));
        let (white, black) = (game.tag("White"), game.tag("Black"));
        let (white, black) = (white.unwrap_or("White"), black.unwrap_or("Black"));
        let (opponent, side) = match self.me.as_deref() {
            Some(me) if me == white => (black, Color::White),
            Some(me) if me == black => (white, Color::Black),
            _ => return format!("{date}{white} - {black}, {}", game.result),
        };
        format!("{date}vs {opponent}, {}", outcome(&game.result, side))
    }

    /// One line such as `"Left the book: 4. d4 · 2 blunders · 1 mistake"`.
    pub fn summary(&self) -> String {
        let Some(review) = self.review() else {
            return String::new();
        };
        let count = |verdict| {
            let mistakes = self.mistakes().iter();
            mistakes.filter(|m| m.verdict == verdict).count()
        };
        let several = |n: usize, what: &str| format!("{n} {what}{}", if n == 1 { "" } else { "s" });
        let book = match &review.departure {
            Some(d) if !d.at.is_empty() => format!("Left the book: {} · ", d.at),
            _ => String::new(),
        };
        format!(
            "{book}{} · {}",
            several(count(Verdict::Blunder), "blunder"),
            several(count(Verdict::Mistake), "mistake")
        )
    }

    /// What there is to say about the position on the board.
    pub fn message(&self) -> String {
        if !self.problem.is_empty() {
            return self.problem.clone();
        }
        let Some(game) = &self.game else {
            return String::new();
        };
        if self.famous {
            return self.famous_message();
        }
        if self.side.is_none() {
            return "Which side did you play? Choose it below the list, and I will look for \
                    your mistakes."
                .into();
        }
        let Some(last) = self.ply.checked_sub(1) else {
            return self.introduction();
        };
        let (position, mv) = (&game.positions[last], game.moves[last]);
        let played = explain::san(position, mv);
        let mut parts = Vec::new();
        if let Some(mistake) = self.mistakes().iter().find(|m| m.ply == last) {
            parts.push(headline(&played, mistake));
            parts.push(explain::explain(position, mv, mistake));
        }
        match self.review().and_then(|r| r.departure.as_ref()) {
            Some(d) if last == d.plies => parts.push(if parts.is_empty() {
                d.text.clone()
            } else {
                d.short.clone()
            }),
            Some(d) if last < d.plies => {
                let whole_game = d.at.is_empty() && self.ply == d.plies;
                if whole_game {
                    parts.push(d.text.clone());
                }
            }
            _ => {}
        }
        if parts.is_empty() {
            parts.extend(self.comment(last));
        }
        parts.extend(self.balance(last));
        parts.join("\n")
    }

    fn introduction(&self) -> String {
        if self.analysing().is_some() {
            return "I am looking for your mistakes. You can already step through the game with \
                    Next, or click a move in the list."
                .into();
        }
        match self.mistakes().len() {
            0 => "I found no big mistakes in this game. Well played! Step through it with Next to \
                  see where it left your opening book."
                .into(),
            n => format!(
                "I found {} in this game. Press Next mistake to see why it was wrong. Then press \
                 Practise: each one becomes a puzzle that comes back until you know it.",
                if n == 1 {
                    "1 mistake".into()
                } else {
                    format!("{n} mistakes")
                }
            ),
        }
    }
}

/// How a game with this result ended for `side`.
pub(super) fn outcome(result: &str, side: Color) -> &'static str {
    match (result, side) {
        ("*", _) => "unfinished",
        ("1/2-1/2", _) => "draw",
        ("1-0", Color::White) | ("0-1", Color::Black) => "won",
        _ => "lost",
    }
}

pub(super) fn headline(played: &str, mistake: &Mistake) -> String {
    let what = match mistake.verdict {
        Verdict::Blunder => "a blunder",
        Verdict::Mistake => "a mistake",
    };
    format!("{played}{} is {what}.", mark(mistake.verdict))
}

pub(super) fn mark(verdict: Verdict) -> &'static str {
    match verdict {
        Verdict::Blunder => "??",
        Verdict::Mistake => "?",
    }
}
