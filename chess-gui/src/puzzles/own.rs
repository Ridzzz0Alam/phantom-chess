//! Puzzles from the player's own games inside the trainer.

use super::{Filter, PuzzleTrainer};
use crate::own_puzzles::OwnPuzzle;

impl PuzzleTrainer {
    /// Adds mistakes from a game and starts practising them. They count as missed (in
    /// the game), so each comes back tomorrow, and later until it is known.
    pub fn practise_own(&mut self, puzzles: Vec<OwnPuzzle>) {
        let ids: Vec<String> = puzzles.iter().map(|p| p.id.clone()).collect();
        for puzzle in puzzles {
            let (id, entry) = (puzzle.id.clone(), puzzle.puzzle());
            if self.own.log.add(puzzle) {
                self.pool.push(entry);
                if !self.file.log.tried(&id) {
                    self.file.log.record(&id, 0, false, self.now);
                }
            }
        }
        self.warning = match self.own.save().and_then(|()| self.file.save()) {
            Ok(()) => String::new(),
            Err(e) => format!("Your puzzles could not be saved: {e}."),
        };
        self.queue = ids
            .iter()
            .filter_map(|id| self.pool.iter().position(|p| p.id == *id))
            .collect();
        if !self.queue.is_empty() {
            self.filter = Filter::Own;
            self.next();
        }
    }

    /// The current puzzle's story, if it is from the player's own game.
    pub(super) fn own_puzzle(&self) -> Option<&OwnPuzzle> {
        self.own.log.get(&self.puzzle().id)
    }

    /// The introduction to an own puzzle, given the opponent's last move.
    pub(super) fn own_intro(&self, opponent_san: &str) -> Option<String> {
        let own = self.own_puzzle()?;
        let played = self.board.game()?.position().to_san(own.played)?;
        Some(format!(
            "From your own game. After {opponent_san} you played {played}, a mistake. \
             Find a better move."
        ))
    }
}
