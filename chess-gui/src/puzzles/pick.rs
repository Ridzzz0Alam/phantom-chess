//! Chooses which puzzle comes next.

use super::{Filter, PuzzleTrainer};
use chess_core::puzzle::{Puzzle, Theme};

/// New puzzles are drawn from this many whose rating is closest to the player's.
const CHOICES: usize = 25;

impl PuzzleTrainer {
    /// Entries of the filter: everything, each theme, and the player's own mistakes.
    pub fn filter_names() -> Vec<String> {
        std::iter::once("All themes".to_string())
            .chain(Theme::ALL.iter().map(Theme::to_string))
            .chain(["My mistakes".to_string()])
            .collect()
    }

    /// Index of the chosen filter in [`PuzzleTrainer::filter_names`].
    pub fn filter_index(&self) -> usize {
        match self.filter {
            Filter::All => 0,
            Filter::Theme(theme) => {
                let index = Theme::ALL.iter().position(|&t| t == theme);
                index.map_or(0, |i| i + 1)
            }
            Filter::Own => Theme::ALL.len() + 1,
        }
    }

    /// Chooses a filter by index and shows a matching puzzle.
    pub fn set_filter(&mut self, index: usize) {
        self.queue.clear();
        self.filter = match index.checked_sub(1) {
            None => Filter::All,
            Some(i) => Theme::ALL.get(i).map_or(Filter::Own, |&t| Filter::Theme(t)),
        };
        if self.filter == Filter::Own && self.own.log.iter().next().is_none() {
            self.filter = Filter::All;
            self.message = "You have no puzzles from your own games yet. Open a game under \
                            Games in the menu; its mistakes become puzzles here."
                .into();
            return;
        }
        self.next();
    }

    fn matches(&self, puzzle: &Puzzle) -> bool {
        match self.filter {
            Filter::All => true,
            Filter::Theme(theme) => puzzle.themes.contains(&theme),
            Filter::Own => self.own.log.get(&puzzle.id).is_some(),
        }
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

    /// The next puzzle: one asked for, a review if one is due, otherwise a new one
    /// near the player's rating, otherwise (all tried) any near it.
    pub(super) fn pick(&mut self) -> usize {
        if let Some(asked) = self.queue.pop_front() {
            return asked;
        }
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
