//! Chooses which puzzle comes next.

use super::PuzzleTrainer;
use chess_core::puzzle::Puzzle;

/// New puzzles are drawn from this many whose rating is closest to the player's.
const CHOICES: usize = 25;

impl PuzzleTrainer {
    fn matches(&self, puzzle: &Puzzle) -> bool {
        self.filter.is_none_or(|t| puzzle.themes.contains(&t))
    }

    /// Missed puzzles that are ready to come back, longest overdue first.
    pub(super) fn due(&self) -> Vec<usize> {
        let mut due: Vec<(u64, usize)> = self
            .pool
            .iter()
            .enumerate()
            .filter(|(_, p)| self.matches(p))
            .filter_map(|(i, p)| Some((self.file.log.due_since(&p.id, self.now)?, i)))
            .collect();
        due.sort_unstable();
        due.into_iter().map(|(_, i)| i).collect()
    }

    /// The next puzzle: a review if one is due, otherwise a new one near the
    /// player's rating, otherwise (all tried) any near it.
    pub(super) fn pick(&mut self) -> usize {
        let current = self.current;
        if let Some(review) = self.due().into_iter().find(|&i| i != current) {
            return review;
        }
        let rating = self.file.log.rating();
        let nearest = |new_only: bool| {
            let mut near: Vec<(u32, usize)> = self
                .pool
                .iter()
                .enumerate()
                .filter(|&(i, p)| i != current && self.matches(p))
                .filter(|(_, p)| !new_only || !self.file.log.tried(&p.id))
                .map(|(i, p)| (p.rating.abs_diff(rating), i))
                .collect();
            near.sort_unstable();
            near.truncate(CHOICES);
            near
        };
        let mut near = nearest(true);
        if near.is_empty() {
            near = nearest(false);
        }
        if near.is_empty() {
            return current;
        }
        let roll = self.random() % near.len() as u64;
        near[roll as usize].1
    }

    /// Xorshift: plenty for choosing puzzles, and needs no dependency.
    fn random(&mut self) -> u64 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        self.rng >> 16
    }
}
