//! What the player chose for the look and sound, kept in a small text file:
//!
//! ```text
//! phantom-chess settings 1
//! board 0
//! 3d off
//! sound on
//! end 3
//! ```

use crate::progress_file::{Progress, ProgressFile};

const HEADER: &str = "phantom-chess settings 1";
/// Number of colours for the flat board (see `ui/widgets.slint`).
pub const BOARDS: u32 = 4;

/// The choices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Colours of the flat board.
    pub board: u32,
    pub board_3d: bool,
    pub sound: bool,
}

/// [`Settings`] together with the file they are kept in.
pub type SettingsFile = ProgressFile<Settings>;

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            board: 0,
            board_3d: false,
            sound: true,
        }
    }
}

impl Progress for Settings {
    const WHAT: &str = "settings";

    fn to_text(&self) -> String {
        let switch = |on| if on { "on" } else { "off" };
        format!(
            "{HEADER}\nboard {}\n3d {}\nsound {}\nend 3\n",
            self.board,
            switch(self.board_3d),
            switch(self.sound)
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
        value(1, HEADER)?;
        let board = value(2, "board ")?.parse().ok().filter(|b| *b < BOARDS);
        let settings = Settings {
            board: board.ok_or(2usize)?,
            board_3d: switch(3, "3d ")?,
            sound: switch(4, "sound ")?,
        };
        value(5, "end 3")?;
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
            board_3d: true,
            sound: false,
        };
        let text = settings.to_text();
        assert_eq!(Settings::parse(&text), Ok(settings));
        assert_eq!(Settings::parse(&text.replace("board 3", "board 9")), Err(2));
        assert_eq!(Settings::parse(&text.replace("end 3\n", "")), Err(5));
        assert_eq!(Settings::parse(""), Err(1));
    }
}
