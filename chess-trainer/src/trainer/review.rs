//! The trainer's memory: which lines are learned, when they come back, and
//! which one to ask next.

use super::{Mode, Trainer};
use crate::line_log::{LineRecord, key};

const HOUR: u64 = 3600;

impl Trainer {
    /// Names of all openings with the number of lines learned, e.g. `"Italian Game (2/5)"`.
    pub fn opening_titles(&self) -> Vec<String> {
        self.book
            .iter()
            .enumerate()
            .map(|(i, o)| format!("{} ({}/{})", o.name, self.learned_in(i), o.lines.len()))
            .collect()
    }

    /// How many lines of an opening are learned.
    pub(super) fn learned_in(&self, opening: usize) -> usize {
        let lines = self.book.get(opening).map_or(0, |o| o.lines.len());
        (0..lines).filter(|&l| self.learned(opening, l)).count()
    }

    /// How many lines are learned, and how many there are, in all openings together.
    pub fn learned_total(&self) -> (usize, usize) {
        let learned = (0..self.book.len()).map(|o| self.learned_in(o)).sum();
        (learned, self.book.iter().map(|o| o.lines.len()).sum())
    }

    /// How many lines are due for review, in all openings together.
    pub fn due_count(&self) -> usize {
        self.due().len()
    }

    /// Whether the line on the board came from [`Trainer::review`].
    pub fn reviewing(&self) -> bool {
        self.reviewing
    }

    /// Problem with the results file, or `""`.
    pub fn warning(&self) -> &str {
        &self.warning
    }

    /// Asks a line that is due, from any opening. Without one, says when to come back.
    pub fn review(&mut self) {
        let mut due = self.due();
        if due.is_empty() {
            self.message = self.nothing_due();
            return;
        }
        // Mixing means changing the opening whenever another one is waiting.
        if self.reviewing && due.iter().any(|&(o, _)| o != self.opening) {
            due.retain(|&(o, _)| o != self.opening);
        }
        let pick = self.random() % due.len() as u64;
        (self.opening, self.line) = due[pick as usize];
        self.start(true);
    }

    /// Notes the current run, once: at the first slip, or at the end if it was clean.
    /// Counting slips at once means that leaving the line does not hide them.
    pub(super) fn note_run(&mut self, clean: bool) {
        if self.noted {
            return;
        }
        self.noted = true;
        let key = key(self.current().side, self.current_line());
        self.file.log.record(&key, clean, self.now);
        self.warning = match self.file.save() {
            Ok(()) => String::new(),
            Err(e) => format!("Your progress could not be saved: {e}."),
        };
    }

    /// What to say after a finished line: when it comes back, and what to do next.
    pub(super) fn what_next(&self) -> String {
        let back = self
            .record_of(self.opening, self.line)
            .map_or(String::new(), |r| {
                format!("This line comes back {}. ", self.when(r.due))
            });
        let next = match self.due_count() {
            _ if !self.reviewing => "Press Practise for another.".to_string(),
            0 => "All reviews done, well played!".to_string(),
            1 => "1 more to review.".to_string(),
            n => format!("{n} more to review."),
        };
        back + &next
    }

    /// The current line's place in the schedule, e.g. `"comes back in 4 days"`.
    pub(super) fn schedule(&self) -> String {
        match self.record_of(self.opening, self.line) {
            None => "not practised yet".into(),
            Some(r) if r.due <= self.now => "due for review".into(),
            Some(r) => format!("comes back {}", self.when(r.due)),
        }
    }

    /// The greeting when Learn mode opens with reviews waiting.
    pub(super) fn reviews_waiting(&self) -> Option<String> {
        let lines = match self.due_count() {
            0 => return None,
            1 => "1 line is".to_string(),
            n => format!("{n} lines are"),
        };
        Some(format!(
            "Welcome back! {lines} due today. Press Due today to check that you still \
             remember, or choose an opening to learn something new."
        ))
    }

    pub(super) fn learned(&self, opening: usize, line: usize) -> bool {
        self.record_of(opening, line).is_some_and(|r| r.learned)
    }

    /// Picks a line at random: common replies come up more often, lines already
    /// practised cleanly less often, unless they are due or were missed last time.
    pub(super) fn pick_line(&mut self) -> usize {
        let weights: Vec<u64> = self
            .current()
            .lines
            .iter()
            .enumerate()
            .map(|(i, l)| {
                let clean = self
                    .record_of(self.opening, i)
                    .filter(|r| r.learned && r.due > self.now)
                    .map_or(0, |r| u64::from(r.clean_runs));
                (u64::from(l.weight) * 12 / (1 + clean * 3)).max(1)
            })
            .collect();
        let mut roll = self.random() % weights.iter().sum::<u64>().max(1);
        for (i, &weight) in weights.iter().enumerate() {
            if roll < weight {
                return i;
            }
            roll -= weight;
        }
        0
    }

    fn record_of(&self, opening: usize, line: usize) -> Option<&LineRecord> {
        let opening = self.book.get(opening)?;
        self.file
            .log
            .get(&key(opening.side, opening.lines.get(line)?))
    }

    /// Opening and line of everything practised before.
    fn practised(&self) -> impl Iterator<Item = (usize, usize, &LineRecord)> {
        self.book.iter().enumerate().flat_map(move |(o, opening)| {
            (0..opening.lines.len()).filter_map(move |l| Some((o, l, self.record_of(o, l)?)))
        })
    }

    fn due(&self) -> Vec<(usize, usize)> {
        self.practised()
            .filter(|(_, _, r)| r.due <= self.now)
            .map(|(o, l, _)| (o, l))
            .collect()
    }

    fn nothing_due(&self) -> String {
        let start = match self.practised().map(|(_, _, r)| r.due).min() {
            None => "Nothing to review yet. Practise a line first.".to_string(),
            Some(due) => format!(
                "Nothing to review now. The next line comes back {}.",
                self.when(due)
            ),
        };
        let back = if self.mode == Mode::Practice && !self.finished() {
            "\nYou can go on with the line on the board."
        } else {
            ""
        };
        format!(
            "{start} Lines return after 1, 2, 4, 8... days, just before you would \
             forget them. A mistake brings a line back the next day.{back}"
        )
    }

    /// `due` in words, seen from now.
    fn when(&self, due: u64) -> String {
        let seconds = due.saturating_sub(self.now);
        match seconds.div_ceil(24 * HOUR) {
            _ if seconds < 6 * HOUR => "later today".into(),
            1 => "tomorrow".into(),
            days => format!("in {days} days"),
        }
    }
}
