//! PGN reading: what chess sites export, and what can be wrong with it.

use chess_core::pgn::{PgnError, PgnGame, parse};
use chess_core::{FenError, Position};

/// The shape of a chess.com download: clocks, glued move numbers, two games.
const CHESS_COM: &str = r#"[Event "Live Chess"]
[Site "Chess.com"]
[Date "2026.12.20"]
[White "learner"]
[Black "opponent_1"]
[Result "1-0"]
[Termination "learner won by checkmate"]

1. e4 {[%clk 0:09:58.1]} 1... e5 {[%clk 0:09:55]} 2. Bc4 {[%clk 0:09:50]} 2...
Nc6 {[%clk 0:09:40]} 3. Qh5 {[%clk 0:09:41]} 3... Nf6 {[%clk 0:09:20]} 4. Qxf7# {[%clk 0:09:39]} 1-0

[Event "Live Chess"]
[White "opponent_2"]
[Black "learner"]
[Result "0-1"]

1. f3 e5 2. g4 Qh4# 0-1
"#;

fn one(text: &str) -> PgnGame {
    let games = parse(text).unwrap();
    assert_eq!(games.len(), 1, "{games:?}");
    games.into_iter().next().unwrap()
}

fn moves(text: &str) -> Vec<String> {
    let replay = one(text).replay().unwrap();
    assert_eq!(replay.positions.len(), replay.moves.len() + 1);
    replay.moves.iter().map(ToString::to_string).collect()
}

#[test]
fn reads_every_game_of_a_chess_com_export() {
    for text in [CHESS_COM.to_string(), CHESS_COM.replace('\n', "\r\n")] {
        let games = parse(&text).unwrap();
        assert_eq!(games.len(), 2);
        assert_eq!(games[0].tag("White"), Some("learner"));
        assert_eq!(games[0].tag("Date"), Some("2026.12.20"));
        assert_eq!(
            (games[0].result.as_str(), games[1].result.as_str()),
            ("1-0", "0-1")
        );
        for game in &games {
            let end = game.replay().unwrap().positions.pop().unwrap();
            assert!(end.in_check() && end.legal_moves().is_empty());
        }
        assert_eq!(games[1].replay().unwrap().moves.len(), 4);
    }
}

#[test]
fn skips_comments_variations_and_annotations() {
    let text =
        "% note\n1.e4! $1 (1. d4 d5 (1... Nf6 {a ) b}) 2. c4) e5?! ; the rest\n2.Nf3 !? Nc6 *";
    assert_eq!(moves(text), ["e2e4", "e7e5", "g1f3", "b8c6"]);
}

#[test]
fn accepts_notation_that_is_not_quite_standard() {
    assert_eq!(
        moves("1. e4 d5 2. ed5 Ng8f6 3. Ngf3 Nxd5"),
        ["e2e4", "d7d5", "e4d5", "g8f6", "g1f3", "f6d5"]
    );
    let castle = "[FEN \"4k3/1P6/8/8/8/8/8/4K2R w K - 0 1\"]\n\n1. 0-0 Kd7 2. b8Q";
    assert_eq!(moves(castle), ["e1g1", "e8d7", "b7b8q"]);
}

#[test]
fn games_without_a_result_or_tags_are_still_separate() {
    let games = parse("[White \"a\"]\n\n1. e4 e5\n\n[White \"b\"]\n\n1. d4").unwrap();
    let names: Vec<_> = games.iter().map(|g| g.tag("White").unwrap()).collect();
    assert_eq!(names, ["a", "b"]);
    assert_eq!(games[0].result, "*");
    assert_eq!(parse("1. e4 1-0 1. d4 0-1").unwrap().len(), 2);
    assert!(parse(" \n").unwrap().is_empty());
}

#[test]
fn tags_may_contain_quotes_and_brackets() {
    let game = one("[Event \"The \\\"big\\\" [one]\"]\n\n*");
    assert_eq!(game.tag("Event"), Some("The \"big\" [one]"));
}

#[test]
fn a_bad_game_is_explained_and_does_not_spoil_the_others() {
    let games = parse("1. e4 e5 2. Ke3 * 1. d4 *").unwrap();
    let error = games[0].replay().unwrap_err();
    assert_eq!(error.to_string(), "2. Ke3 is not a legal move");
    assert!(games[1].replay().is_ok());
    let error = one("1. e4 Ke6 *").replay().unwrap_err();
    assert_eq!(error.to_string(), "1... Ke6 is not a legal move");
}

#[test]
fn other_variants_and_bad_positions_are_refused() {
    let variant = one("[Variant \"Chess960\"]\n\n1. e4 *").replay();
    assert_eq!(variant, Err(PgnError::Variant("Chess960".into())));
    let fen = one("[FEN \"8/8 w\"]\n\n*").replay();
    assert!(matches!(
        fen,
        Err(PgnError::BadFen(FenError::WrongFieldCount(_)))
    ));
}

#[test]
fn unclosed_comment_names_its_line() {
    let error = parse("[White \"a\"]\n\n1. e4 {[%clk").unwrap_err();
    assert_eq!(error, PgnError::UnclosedComment(3));
}

#[test]
fn any_cut_off_or_odd_text_is_handled_without_panicking() {
    let odd = format!("{CHESS_COM}\u{feff}é♞ [\" ]) }} 0-0-0-0 1.. =Q x\\");
    for (end, _) in odd.char_indices() {
        if let Ok(games) = parse(&odd[..end]) {
            for game in games {
                let _ = game.replay();
            }
        }
    }
}

#[test]
fn move_number_shows_whose_turn_it_is() {
    let mut position = Position::startpos();
    assert_eq!(position.move_number(), "1.");
    position.make_move("e2e4".try_into().unwrap()).unwrap();
    assert_eq!(position.move_number(), "1...");
}
