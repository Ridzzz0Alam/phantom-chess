//! Attack and defence lessons: explained positions, with moves the learner has to
//! find. Finished lessons come back for review like opening lines do. Slint-free
//! like [`Controller`], which it reuses for the board.

mod text;

use crate::controller::{Controller, SquareView};
use crate::games::explain::san;
use crate::line_log::{ReviewLog, Subject};
use crate::progress_file::ProgressFile;
use chess_core::puzzle::Theme;
use chess_core::{AnyGame, Color, Move, Square};
use std::path::PathBuf;
pub use text::Part;
use text::{Lesson, Page, Question};

/// Marks results of lessons.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lessons;

impl Subject for Lessons {
    const HEADER: &str = "phantom-chess lessons 1";
    const WHAT: &str = "lesson";

    fn valid(key: &str) -> bool {
        !key.is_empty()
    }
}

/// Results of the lessons with their file.
type LessonFile = ProgressFile<ReviewLog<Lessons>>;

/// State of the lessons.
pub struct Teacher {
    lessons: Vec<Lesson>,
    lesson: usize,
    page: usize,
    board: Controller,
    message: String,
    /// No slip and no hint so far in this run.
    clean: bool,
    /// Hints asked for on this page: first the piece, then the move.
    hints: u32,
    /// Only the questions are asked, not the explanations.
    reviewing: bool,
    /// The run has been written down.
    noted: bool,
    file: LessonFile,
    warning: String,
    now: u64,
    /// Grows with every move shown, so that the view slides new moves only.
    shown: usize,
}

impl Teacher {
    /// Loads the results from `path` and opens the first lesson not yet finished.
    /// On a mistake in the built-in lessons, its line number.
    pub fn new(path: PathBuf, now: u64) -> Result<Teacher, usize> {
        let lessons = text::lessons()?;
        let (file, warning) = LessonFile::open(path, now);
        let mut teacher = Teacher {
            lessons,
            lesson: 0,
            page: 0,
            board: Controller::default(),
            message: String::new(),
            clean: true,
            hints: 0,
            reviewing: false,
            noted: false,
            file,
            warning: warning.unwrap_or_default(),
            now,
            shown: 0,
        };
        teacher.start(teacher.next_new().unwrap_or(0), false);
        Ok(teacher)
    }

    /// Tells the time, which decides which reviews are due.
    pub fn set_now(&mut self, now: u64) {
        self.now = now;
    }

    /// The board as the view draws it.
    pub fn squares(&self) -> Vec<SquareView> {
        self.board.squares()
    }

    /// Squares the text is about. Hidden while a question of a review is open, as
    /// they would give the answer away.
    pub fn marks(&self) -> &[Square] {
        if self.reviewing && self.asking() {
            &[]
        } else {
            &self.page().marks
        }
    }

    /// The latest move and a number that grows with every move shown.
    pub fn last_move(&self) -> Option<(Move, usize)> {
        let (mv, _) = self.board.last_move()?;
        Some((mv, self.shown))
    }

    /// The side to move.
    pub fn side_to_move(&self) -> Option<Color> {
        self.board.game().and_then(AnyGame::side_to_move)
    }

    /// The course of the current lesson.
    pub fn part(&self) -> Part {
        self.current().part
    }

    /// Lessons of the current course; a tick marks those finished at least once.
    pub fn titles(&self) -> Vec<String> {
        self.of_part(self.part())
            .enumerate()
            .map(|(n, i)| {
                let tick = if self.finished_before(i) { "✓ " } else { "" };
                format!("{tick}{}. {}", n + 1, self.lessons[i].title)
            })
            .collect()
    }

    /// Index of the current lesson in [`Teacher::titles`].
    pub fn index(&self) -> usize {
        self.of_part(self.part())
            .position(|i| i == self.lesson)
            .unwrap_or(0)
    }

    /// The current lesson in a sentence or two.
    pub fn idea(&self) -> &str {
        &self.current().idea
    }

    /// Puzzles on the current lesson's idea.
    pub fn theme(&self) -> Option<Theme> {
        self.current().theme
    }

    /// The text of the page, or feedback on the latest action.
    pub fn message(&self) -> &str {
        &self.message
    }

    /// A problem with the results file, or empty.
    pub fn warning(&self) -> &str {
        &self.warning
    }

    /// Page number from 1, and how many there are.
    pub fn step(&self) -> (usize, usize) {
        (self.page + 1, self.current().pages.len())
    }

    /// Whether the learner has to find a move now.
    pub fn asking(&self) -> bool {
        self.page().question.is_some()
    }

    /// Whether this is a review of a finished lesson.
    pub fn reviewing(&self) -> bool {
        self.reviewing
    }

    /// Whether the run is over.
    pub fn finished(&self) -> bool {
        self.noted && self.next_page().is_none()
    }

    /// Finished lessons of a course, and how many it has.
    pub fn progress(&self, part: Part) -> (usize, usize) {
        let done = self.of_part(part).filter(|&i| self.finished_before(i));
        (done.count(), self.of_part(part).count())
    }

    /// How many lessons are ready to be reviewed.
    pub fn due_count(&self) -> usize {
        self.due().count()
    }

    /// Whether anything was ever finished.
    pub fn any_finished(&self) -> bool {
        (0..self.lessons.len()).any(|i| self.finished_before(i))
    }

    /// Course and title of the lesson to go on with, unless all are finished.
    pub fn up_next(&self) -> Option<(Part, &str)> {
        let lesson = &self.lessons[self.next_new()?];
        Some((lesson.part, &lesson.title))
    }

    /// Opens a course where the learner left off. The lesson on the board stays if it
    /// belongs to it.
    pub fn open(&mut self, part: Part) {
        if self.part() != part {
            let new = self.of_part(part).find(|&i| !self.finished_before(i));
            let lesson = new.or_else(|| self.of_part(part).next());
            if let Some(lesson) = lesson {
                self.start(lesson, false);
            }
        }
    }

    /// Goes on with the first unfinished lesson of all.
    pub fn go_on(&mut self) {
        if let Some(lesson) = self.next_new()
            && lesson != self.lesson
        {
            self.start(lesson, false);
        }
    }

    /// Opens a lesson of the current course by index.
    pub fn choose(&mut self, index: usize) {
        let lesson = self.of_part(self.part()).nth(index);
        if let Some(lesson) = lesson {
            self.start(lesson, false);
        }
    }

    /// Starts the lesson again from the first page.
    pub fn restart(&mut self) {
        self.start(self.lesson, self.reviewing);
    }

    /// Asks the questions of a lesson that is due, the longest waiting first.
    pub fn review(&mut self) {
        let next = self.due().min_by_key(|&(_, due)| due);
        if let Some((lesson, _)) = next {
            self.start(lesson, true);
        }
    }

    /// After a finished lesson: the next review, or the next lesson.
    pub fn next_lesson(&mut self) {
        if self.reviewing && self.due_count() > 0 {
            return self.review();
        }
        let after = (self.lesson + 1..self.lessons.len()).find(|&i| !self.finished_before(i));
        let next = after.or_else(|| self.next_new());
        self.start(
            next.unwrap_or((self.lesson + 1) % self.lessons.len()),
            false,
        );
    }

    /// Turns the page. A question must be answered first.
    pub fn next(&mut self) {
        if let (false, Some(page)) = (self.asking(), self.next_page()) {
            self.show(page);
        }
    }

    /// Goes back a page.
    pub fn back(&mut self) {
        if let Some(page) = self.page.checked_sub(1) {
            self.show(page);
        }
    }

    /// Helps: first which piece, then which move. The run no longer counts as clean.
    pub fn hint(&mut self) {
        let Some(&mv) = self.question().and_then(|q| q.answers.first()) else {
            return;
        };
        self.clean = false;
        self.hints += 1;
        self.set_board();
        self.board.click(mv.from);
        let text = &self.page().text;
        self.message = if self.hints == 1 {
            format!("{text}\n\nHint: move the highlighted piece.")
        } else {
            format!("{text}\n\nThe move is {}.", self.san(mv))
        };
    }

    /// A click on the board: selects a piece or answers the question.
    pub fn click(&mut self, square: Square) {
        if !self.asking() {
            self.message = format!("{}\n\nPress Next to go on.", self.page().text);
            return;
        }
        let before = self.board.game().map_or(0, |g| g.history().len());
        self.board.click(square);
        let Some((mv, count)) = self.board.last_move() else {
            return;
        };
        if count > before {
            self.board.undo();
            self.judge(mv);
        }
    }

    fn judge(&mut self, mv: Move) {
        let Some(question) = self.question() else {
            return;
        };
        let played = self.san(mv);
        if let Some(first) = question.answers.first()
            && question.answers.contains(&mv)
        {
            let other = (mv != *first).then(|| {
                format!(
                    "{played} is fine too. The lesson goes on with {}. ",
                    self.san(*first)
                )
            });
            self.show(self.page + 1);
            if let Some(other) = other {
                self.message.insert_str(0, &other);
            }
            return;
        }
        let why = question.wrong.iter().find(|(wrong, _)| *wrong == mv);
        self.message = match why {
            Some((_, why)) => format!("{played}? {why}"),
            None if question.guided => {
                format!(
                    "{played} is not what this task asks for. {}",
                    self.page().text
                )
            }
            None => format!("{played} is not the best here. {}", self.page().text),
        };
        self.clean = false;
    }

    fn start(&mut self, lesson: usize, reviewing: bool) {
        self.lesson = lesson;
        self.reviewing = reviewing;
        self.clean = true;
        self.noted = false;
        let asked = self
            .current()
            .pages
            .iter()
            .position(|p| p.question.is_some());
        self.show(asked.filter(|_| reviewing).unwrap_or(0));
    }

    fn show(&mut self, page: usize) {
        let moves = |i: usize| {
            let page = &self.current().pages[i];
            (&page.start, page.moves.len())
        };
        // Only a page that plays a move slides a piece.
        if page > 0 && moves(page).0 == moves(page - 1).0 && moves(page).1 > moves(page - 1).1 {
            self.shown += usize::from(page == self.page + 1);
        }
        self.page = page;
        self.hints = 0;
        self.set_board();
        self.message = self.page().text.clone();
        if self.next_page().is_none() && !self.asking() {
            self.finish();
        }
    }

    /// Sets up the page's position, without any selection.
    fn set_board(&mut self) {
        let page = &self.lessons[self.lesson].pages[self.page];
        // The positions are all valid (checked by the tests).
        self.board = Controller::with_game(AnyGame::from_fen(&page.start).unwrap_or_default());
        if page.side == Color::Black {
            self.board.flip();
        }
        for &mv in &page.moves {
            self.board.play(mv);
        }
    }

    /// Notes the run, once, and says so.
    fn finish(&mut self) {
        if !self.noted {
            self.noted = true;
            let id = self.lessons[self.lesson].id.clone();
            self.file.log.record(&id, self.clean, self.now);
            self.warning = match self.file.save() {
                Ok(()) => String::new(),
                Err(e) => format!("Your progress could not be saved: {e}."),
            };
        }
        let done = if self.clean {
            "✓ Lesson finished without a mistake!"
        } else {
            "✓ Lesson finished. It comes back for review tomorrow."
        };
        self.message = format!("{}\n\n{done}", self.message);
    }

    /// The page after this one; a review jumps from question to question, but shows
    /// what each answer led to.
    fn next_page(&self) -> Option<usize> {
        let pages = &self.current().pages;
        let next = self.page + 1;
        if self.reviewing && !self.asking() {
            return (next..pages.len()).find(|&i| pages[i].question.is_some());
        }
        (next < pages.len()).then_some(next)
    }

    fn of_part(&self, part: Part) -> impl Iterator<Item = usize> {
        (0..self.lessons.len()).filter(move |&i| self.lessons[i].part == part)
    }

    /// The first lesson never finished.
    fn next_new(&self) -> Option<usize> {
        (0..self.lessons.len()).find(|&i| !self.finished_before(i))
    }

    fn finished_before(&self, lesson: usize) -> bool {
        self.file.log.get(&self.lessons[lesson].id).is_some()
    }

    /// Lessons to review, with the time since when.
    fn due(&self) -> impl Iterator<Item = (usize, u64)> {
        self.lessons.iter().enumerate().filter_map(|(i, lesson)| {
            let due = self.file.log.get(&lesson.id)?.due;
            (due <= self.now).then_some((i, due))
        })
    }

    fn current(&self) -> &Lesson {
        &self.lessons[self.lesson]
    }

    fn page(&self) -> &Page {
        &self.current().pages[self.page]
    }

    fn question(&self) -> Option<&Question> {
        self.page().question.as_ref()
    }

    fn san(&self, mv: Move) -> String {
        self.board
            .game()
            .map_or_else(|| mv.to_string(), |game| san(game.position(), mv))
    }
}

#[cfg(test)]
#[path = "lessons_tests.rs"]
mod tests;
