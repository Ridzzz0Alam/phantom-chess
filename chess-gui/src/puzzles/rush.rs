//! Puzzles missed in Puzzle Rush join the normal reviews.

use super::{Filter, PuzzleTrainer};

impl PuzzleTrainer {
    /// Schedules missed puzzles for tomorrow. The rating stays as it is.
    pub fn add_missed(&mut self, ids: &[String]) {
        for id in ids {
            self.file.log.miss_in_rush(id, self.now);
        }
        self.warning = match self.file.save() {
            Ok(()) => String::new(),
            Err(e) => format!("Your results could not be saved: {e}."),
        };
    }

    /// Shows these puzzles now, one after the other.
    pub fn practise(&mut self, ids: &[String]) {
        self.queue = ids
            .iter()
            .filter_map(|id| self.pool.iter().position(|p| p.id == *id))
            .collect();
        if !self.queue.is_empty() {
            self.filter = Filter::All;
            self.next();
        }
    }
}
