//! Famous games to play through, with a few remarks. The texts are in the tags of
//! `data/famous-games.pgn`: `Story`, and `N<half-move>` for the position after it.

use super::GameReview;
use super::explain::san;
use chess_core::pgn;

const GAMES: &str = include_str!("../../data/famous-games.pgn");

impl GameReview {
    /// Shows the famous games instead of the player's own.
    pub fn open_famous(&mut self) {
        // The tests rule out a mistake in the built-in text.
        if let Ok(games) = pgn::parse(GAMES) {
            self.famous = true;
            self.reviews.clear();
            self.games = games;
            self.choose(0);
        }
    }

    /// Whether the famous games are shown.
    pub fn famous(&self) -> bool {
        self.famous
    }

    pub(super) fn famous_titles(&self) -> Vec<String> {
        let title = |tag: &str, game: &pgn::PgnGame| game.tag(tag).unwrap_or_default().to_string();
        self.games
            .iter()
            .map(|g| format!("{} ({})", title("Event", g), title("Date", g)))
            .collect()
    }

    /// The story, a remark on the move just played, or at least its name.
    pub(super) fn famous_message(&self) -> String {
        let (Some(game), Some(pgn)) = (&self.game, self.games.get(self.selected)) else {
            return String::new();
        };
        let Some(last) = self.ply.checked_sub(1) else {
            let story = pgn.tag("Story").unwrap_or_default();
            return format!("{story}\nPress Next move, and try to guess it first!");
        };
        let played = san(&game.positions[last], game.moves[last]);
        let who = self.name(game.positions[last].side_to_move());
        match pgn.tag(&format!("N{}", self.ply)) {
            Some(note) => format!("{played}: {note}"),
            None => format!("{who}: {played}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chess_core::book::openings;

    #[test]
    fn every_famous_game_is_legal_and_ends_in_checkmate() {
        for game in pgn::parse(GAMES).unwrap() {
            let name = game.tag("Event").unwrap();
            let replay = game.replay().unwrap_or_else(|e| panic!("{name}: {e}"));
            let end = replay.positions.last().unwrap();
            assert!(end.in_check() && end.legal_moves().is_empty(), "{name}");
            assert!(game.tag("Story").is_some(), "{name}");
            let notes = (0..200).filter(|n| game.tag(&format!("N{n}")).is_some());
            let notes: Vec<usize> = notes.collect();
            assert!(notes.len() >= 5, "{name}");
            assert_eq!(notes.last(), Some(&replay.moves.len()), "{name}");
        }
    }

    #[test]
    fn famous_games_are_told_not_judged() {
        let mut g = GameReview::new(openings().unwrap());
        g.open_famous();
        assert_eq!(g.titles()[0], "The Opera Game (1858)");
        assert!(g.message().contains("Paris"));
        g.next();
        assert_eq!(g.message(), "Morphy: e4");
        g.go_to_cell(32);
        assert!(g.message().starts_with("Rd8#: Checkmate"));
        assert!(g.job().is_none() && g.record(0).is_none() && g.side().is_none());
    }
}
