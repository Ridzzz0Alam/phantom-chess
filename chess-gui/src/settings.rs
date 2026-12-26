//! What the player chose for the look, the sound and the engine, kept in a small text file:
//!
//! ```text
//! phantom-chess settings 2
//! board 0
//! pieces 0
//! 3d off
//! sound on
//! engine built-in
//! end 5
//! ```
//!
//! Version 1 had no `pieces` and `engine` rows; it is still read.

use crate::progress_file::{Progress, ProgressFile};

const HEADER: &str = "phantom-chess settings 2";
const OLD_HEADER: &str = "phantom-chess settings 1";
const BUILT_IN: &str = "built-in";
/// Number of colours for the flat board (see `ui/widgets.slint`).
pub const BOARDS: u32 = 4;
/// Number of piece sets, flat and 3D alike (see `ui/pieces.slint`).
pub const PIECES: u32 = 3;

/// The choices.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Colours of the flat board.
    pub board: u32,
    /// The piece set.
    pub pieces: u32,
    pub board_3d: bool,
    pub sound: bool,
    /// Path of the engine that reviews games; `None` for the built-in one.
    pub engine: Option<String>,
}

/// [`Settings`] together with the file they are kept in.
pub type SettingsFile = ProgressFile<Settings>;

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            board: 0,
            pieces: 0,
            board_3d: false,
            sound: true,
            engine: None,
        }
    }
}

impl Progress for Settings {
    const WHAT: &str = "settings";

    fn to_text(&self) -> String {
        let switch = |on| if on { "on" } else { "off" };
        format!(
            "{HEADER}\nboard {}\npieces {}\n3d {}\nsound {}\nengine {}\nend 5\n",
            self.board,
            self.pieces,
            switch(self.board_3d),
            switch(self.sound),
            self.engine.as_deref().unwrap_or(BUILT_IN)
        )
    }

    fn parse(text: &str) -> Result<Settings, usize> {
        let rows: Vec<&str> = text.lines().collect();
        let value = |line: usize, name: &str| {
            let row = rows.get(line - 1).ok_or(line)?;
            row.strip_prefix(name).map(str::trim).ok_or(line)
        };
        let switch = |line, name| match value(line, name)? {
            "on" => Ok(true),
            "off" => Ok(false),
            _ => Err(line),
        };
        let choice = |line, name, count| {
            let number = value(line, name)?.parse().ok();
            number.filter(|n| *n < count).ok_or(line)
        };
        let old = rows.first() == Some(&OLD_HEADER);
        if old {
            let settings = Settings {
                board: choice(2, "board ", BOARDS)?,
                board_3d: switch(3, "3d ")?,
                sound: switch(4, "sound ")?,
                ..Settings::default()
            };
            value(5, "end 3")?;
            return Ok(settings);
        }
        value(1, HEADER)?;
        let settings = Settings {
            board: choice(2, "board ", BOARDS)?,
            pieces: choice(3, "pieces ", PIECES)?,
            board_3d: switch(4, "3d ")?,
            sound: switch(5, "sound ")?,
            engine: match value(6, "engine ")? {
                "" => return Err(6),
                BUILT_IN => None,
                path => Some(path.to_string()),
            },
        };
        value(7, "end 5")?;
        Ok(settings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_survive_and_damage_is_noticed() {
        let settings = Settings {
            board: 3,
            pieces: 2,
            board_3d: true,
            sound: false,
            engine: Some(r"C:\My programs\stockfish.exe".into()),
        };
        let text = settings.to_text();
        assert_eq!(Settings::parse(&text), Ok(settings));
        assert_eq!(Settings::parse(&text.replace("board 3", "board 9")), Err(2));
        assert_eq!(
            Settings::parse(&text.replace("pieces 2", "pieces 3")),
            Err(3)
        );
        assert_eq!(Settings::parse(&text.replace("end 5\n", "")), Err(7));
        assert_eq!(Settings::parse(""), Err(1));
        let usual = Settings::default();
        assert_eq!(Settings::parse(&usual.to_text()), Ok(usual));
    }

    #[test]
    fn settings_of_the_first_version_are_kept() {
        let old = "phantom-chess settings 1\nboard 2\n3d on\nsound off\nend 3\n";
        let settings = Settings {
            board: 2,
            board_3d: true,
            sound: false,
            ..Settings::default()
        };
        assert_eq!(Settings::parse(old), Ok(settings));
        assert_eq!(Settings::parse(&old.replace("end 3\n", "")), Err(5));
    }
}
