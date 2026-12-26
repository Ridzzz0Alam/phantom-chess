//! Names of openings, looked up by the moves played.
//!
//! The list (`data/opening-names.tsv`) comes from Lichess and is public domain (CC0).

const NAMES: &str = include_str!("../data/opening-names.tsv");

/// The name of the opening that starts with the most of `moves` (in standard
/// notation, from the starting position), such as `"Italian Game"`.
#[must_use]
pub fn opening_name(moves: &[String]) -> Option<&'static str> {
    NAMES
        .lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split_once('\t'))
        .filter_map(|(name, line)| Some((prefix_len(line, moves)?, name)))
        .max_by_key(|&(length, _)| length)
        .map(|(_, name)| name)
}

/// How many moves `line` has, if the game starts with all of them.
fn prefix_len(line: &str, moves: &[String]) -> Option<usize> {
    let mut played = moves.iter();
    let mut length = 0;
    for mv in line.split_whitespace() {
        if played.next()? != mv {
            return None;
        }
        length += 1;
    }
    Some(length)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Position;

    fn name(moves: &str) -> Option<&'static str> {
        let moves: Vec<String> = moves.split_whitespace().map(str::to_string).collect();
        opening_name(&moves)
    }

    #[test]
    fn the_longest_known_start_gives_the_name() {
        assert_eq!(name(""), None);
        assert_eq!(name("e4"), Some("King's Pawn Game"));
        assert_eq!(name("e4 e5 Nf3 Nc6 Bc4"), Some("Italian Game"));
        // Later moves that are in no list keep the last known name.
        assert_eq!(name("e4 e5 Nf3 Nc6 Bc4 a6 a4 h5"), Some("Italian Game"));
    }

    #[test]
    fn every_line_is_legal_and_written_like_our_own_notation() {
        for (name, line) in NAMES.lines().filter_map(|l| l.split_once('\t')) {
            if name.starts_with('#') {
                continue;
            }
            let mut position = Position::startpos();
            for san in line.split_whitespace() {
                let mv = position.parse_san(san).unwrap();
                assert_eq!(position.to_san(mv).as_deref(), Some(san), "{name}");
                position.make_move(mv).unwrap();
            }
        }
    }
}
