//! Reads the lessons in `data/lessons.txt` (format described there).

use chess_core::puzzle::Theme;
use chess_core::{Color, Move, Position, Square};

const LESSONS: &str = include_str!("../../data/lessons.txt");

/// The two courses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Attack,
    Defence,
}

/// One lesson: pages to go through in order.
#[derive(Clone, Debug)]
pub struct Lesson {
    /// Name in the results file.
    pub id: String,
    pub part: Part,
    pub title: String,
    pub idea: String,
    /// Puzzles that practise the same idea.
    pub theme: Option<Theme>,
    pub pages: Vec<Page>,
}

/// A position with a text, and perhaps a question.
#[derive(Clone, Debug)]
pub struct Page {
    /// Where the scene began (FEN), and the moves from there to this page.
    pub start: String,
    pub moves: Vec<Move>,
    /// The side at the bottom of the board, which the learner plays.
    pub side: Color,
    pub text: String,
    pub marks: Vec<Square>,
    pub question: Option<Question>,
}

/// What the learner must find on a page.
#[derive(Clone, Debug, Default)]
pub struct Question {
    /// The accepted moves; the first is the one the lesson goes on with.
    pub answers: Vec<Move>,
    /// Tempting mistakes with their explanations.
    pub wrong: Vec<(Move, String)>,
    /// The text asks for one kind of move, so others may be just as good.
    pub guided: bool,
}

/// The built-in lessons, or the number of the first line that makes no sense
/// (the tests rule this out).
pub fn lessons() -> Result<Vec<Lesson>, usize> {
    parse(LESSONS)
}

/// The position being described while reading.
struct Scene {
    start: String,
    moves: Vec<Move>,
    position: Position,
    side: Color,
}

impl Scene {
    fn page(&self, text: &str, question: Option<Question>) -> Page {
        Page {
            start: self.start.clone(),
            moves: self.moves.clone(),
            side: self.side,
            text: text.to_string(),
            marks: Vec::new(),
            question,
        }
    }

    fn play(&mut self, mv: Move) -> Option<()> {
        self.position.make_move(mv).ok()?;
        self.moves.push(mv);
        Some(())
    }
}

fn parse(text: &str) -> Result<Vec<Lesson>, usize> {
    let mut lessons: Vec<Lesson> = Vec::new();
    let mut scene = None;
    for (i, row) in text.lines().enumerate() {
        let row = row.trim();
        if row.is_empty() || row.starts_with('#') {
            continue;
        }
        if let Some(id) = row.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
            lessons.push(Lesson {
                id: id.to_string(),
                part: Part::Attack,
                title: String::new(),
                idea: String::new(),
                theme: None,
                pages: Vec::new(),
            });
            scene = None;
            continue;
        }
        lessons
            .last_mut()
            .and_then(|lesson| read_row(row, lesson, &mut scene))
            .ok_or(i + 1)?;
    }
    Ok(lessons)
}

/// Reads one `key = value` row into `lesson`; `None` if it makes no sense.
fn read_row(row: &str, lesson: &mut Lesson, scene: &mut Option<Scene>) -> Option<()> {
    let (key, value) = row.split_once(" = ")?;
    match key {
        "part" => {
            lesson.part = match value {
                "attack" => Part::Attack,
                "defence" => Part::Defence,
                _ => return None,
            }
        }
        "title" => lesson.title = value.to_string(),
        "idea" => lesson.idea = value.to_string(),
        "theme" => lesson.theme = Some(Theme::try_from(value).ok()?),
        "at white" | "at black" => {
            let start = format!("{value} - 0 1");
            *scene = Some(Scene {
                position: Position::try_from(start.as_str()).ok()?,
                start,
                moves: Vec::new(),
                side: if key == "at white" {
                    Color::White
                } else {
                    Color::Black
                },
            });
        }
        "say" => lesson.pages.push(scene.as_ref()?.page(value, None)),
        "ask" | "task" => {
            let question = Question {
                guided: key == "task",
                ..Question::default()
            };
            lesson
                .pages
                .push(scene.as_ref()?.page(value, Some(question)));
        }
        "play" => {
            let scene = scene.as_mut()?;
            let (san, comment) = value.split_once(' ')?;
            scene.play(scene.position.parse_san(san).ok()?)?;
            lesson.pages.push(scene.page(comment, None));
        }
        "wrong" => {
            let (san, why) = value.split_once(" : ")?;
            let mv = scene.as_ref()?.position.parse_san(san).ok()?;
            let question = lesson.pages.last_mut()?.question.as_mut()?;
            question.wrong.push((mv, why.to_string()));
        }
        "answer" => {
            let scene = scene.as_mut()?;
            let (sans, praise) = value.split_once(" : ")?;
            let answers: Option<Vec<Move>> = sans
                .split(' ')
                .map(|san| scene.position.parse_san(san).ok())
                .collect();
            let answers = answers?;
            let first = *answers.first()?;
            lesson.pages.last_mut()?.question.as_mut()?.answers = answers;
            scene.play(first)?;
            lesson.pages.push(scene.page(praise, None));
        }
        "mark" => {
            let squares: Option<Vec<Square>> = value
                .split(' ')
                .map(|name| Square::try_from(name).ok())
                .collect();
            lesson.pages.last_mut()?.marks = squares?;
        }
        _ => return None,
    }
    Some(())
}

#[cfg(test)]
#[path = "text_tests.rs"]
mod tests;
