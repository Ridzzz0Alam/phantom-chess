//! Learn mode in the terminal: the same lessons, reviews and results file as the
//! graphical version (see `chess_trainer::trainer`).

use crate::app::App;
use chess_core::book;
use chess_trainer::trainer::Trainer;
use std::time::{SystemTime, UNIX_EPOCH};

fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.unwrap_or_default().as_secs()
}

impl App {
    /// The lesson on the screen; `None` while the normal game is shown.
    pub fn lesson(&self) -> Option<&Trainer> {
        self.trainer.as_ref().filter(|_| self.learning)
    }

    /// Opens Learn mode where it was left, or for the first time.
    pub fn open_learn(&mut self) {
        if self.trainer.is_none() {
            let path = self.save_dir.join("training.txt");
            self.trainer = match book::openings() {
                Ok(book) => Trainer::new(book, path, now(), now()),
                Err(e) => return self.error(e),
            };
        }
        self.selected = None;
        self.message = None;
        self.learning = true;
        self.show_warning();
    }

    /// Back to the normal game.
    pub fn close_learn(&mut self) {
        self.learning = false;
        self.message = None;
    }

    /// Applies `act` to the lesson and reports trouble with the results file.
    pub fn teach(&mut self, act: impl FnOnce(&mut Trainer)) {
        if let Some(trainer) = &mut self.trainer {
            trainer.set_now(now());
            act(trainer);
        }
        self.show_warning();
    }

    fn show_warning(&mut self) {
        self.message = None;
        let warning = self.trainer.as_ref().map(Trainer::warning);
        if let Some(warning) = warning.filter(|w| !w.is_empty()) {
            self.error(warning.to_string());
        }
    }

    /// Enter: selects the piece under the cursor, or moves the selected piece there.
    pub fn click_lesson(&mut self) {
        let cursor = self.cursor;
        self.teach(|t| t.click(cursor));
    }

    /// Whether Black is at the bottom of the board on the screen.
    pub fn black_at_bottom(&self) -> bool {
        match self.lesson() {
            Some(lesson) => lesson
                .squares()
                .first()
                .is_some_and(|v| v.square.rank() == 0),
            None => self.flipped,
        }
    }
}

/// Goes `step` places on in a list of `len`, round the end.
fn around(index: usize, step: isize, len: usize) -> usize {
    (index + len).saturating_add_signed(step) % len.max(1)
}

/// Another opening, `step` places down the list.
pub fn other_opening(step: isize) -> impl Fn(&mut App) {
    move |app| {
        app.teach(|t| t.choose_opening(around(t.opening_index(), step, t.opening_titles().len())));
    }
}

/// Another line of the same opening.
pub fn other_line(step: isize) -> impl Fn(&mut App) {
    move |app| {
        app.teach(|t| t.study(around(t.line_index(), step, t.line_titles().len())));
    }
}

#[cfg(test)]
mod tests {
    use crate::app::App;
    use crate::input::Keymap;
    use chess_core::Square;
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use std::path::PathBuf;

    /// An app in Learn mode with a results folder of its own.
    struct Lesson(App, PathBuf);

    impl Lesson {
        fn new(tag: &str) -> Lesson {
            let name = format!("phantom-tui-learn-{tag}-{}", std::process::id());
            let dir = std::env::temp_dir().join(name);
            let _ = std::fs::remove_dir_all(&dir);
            let mut lesson = Lesson(App::new(), dir.clone());
            lesson.0.save_dir = dir;
            lesson.press(KeyCode::Char('L'));
            lesson
        }

        fn press(&mut self, code: KeyCode) {
            Keymap::new().handle(&mut self.0, KeyEvent::new(code, KeyModifiers::NONE));
        }

        fn click(&mut self, square: &str) {
            self.0.cursor = Square::try_from(square).unwrap();
            self.press(KeyCode::Enter);
        }

        fn message(&self) -> &str {
            self.0.lesson().unwrap().message()
        }
    }

    impl Drop for Lesson {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.1);
        }
    }

    #[test]
    fn stepping_through_a_line_explains_the_moves() {
        let mut l = Lesson::new("study");
        l.press(KeyCode::Char('n'));
        assert!(l.message().starts_with("You play e4"), "{}", l.message());
        l.press(KeyCode::Char('b'));
        assert!(l.message().starts_with("Start of the line"));
        assert!(
            l.0.game().unwrap().history().is_empty(),
            "the game is untouched"
        );
        l.press(KeyCode::Char('q'));
        assert!(
            l.0.lesson().is_none() && l.0.running,
            "q leaves the lesson only"
        );
    }

    #[test]
    fn practising_takes_moves_and_saves_the_result() {
        let mut l = Lesson::new("practise");
        l.press(KeyCode::Char('p'));
        l.click("d2");
        l.click("d4");
        assert!(l.message().contains("not the move"), "{}", l.message());
        l.click("e2");
        l.click("e4");
        assert!(l.message().starts_with("Correct! e4"), "{}", l.message());
        let saved = std::fs::read_to_string(l.1.join("training.txt")).unwrap();
        assert!(saved.contains("missed 1 0 1"), "{saved}");
    }

    #[test]
    fn choosing_openings_goes_round_and_turns_the_board_for_black() {
        let mut l = Lesson::new("choose");
        assert!(!l.0.black_at_bottom());
        l.press(KeyCode::PageUp); // from the first to the last one
        let lesson = l.0.lesson().unwrap();
        assert_eq!(lesson.opening_index() + 1, lesson.opening_titles().len());
        assert!(l.0.black_at_bottom());
        l.press(KeyCode::PageDown);
        l.press(KeyCode::Tab);
        let lesson = l.0.lesson().unwrap();
        assert_eq!((lesson.opening_index(), lesson.line_index()), (0, 1));
    }
}
