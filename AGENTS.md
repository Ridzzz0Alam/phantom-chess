# AGENTS.md — phantom-chess

Instructions for any coding agent working in this repo (GLM, DeepSeek, Claude, etc.).
The full roadmap is in **PLAN.md**. Read only the phase you are working on, not the whole file.
**Start every session by reading PROGRESS.md** (where we left off), and update it before you finish.

## Project in one paragraph
A complete chess game in Rust. It began as a university project (finished and graded) and is now the
owner's personal chess trainer; new work follows PLAN.md. `chess-core` is a library with the rules engine;
the turn order is enforced with **phantom types** (`Game<WhiteToMove>` / `Game<BlackToMove>`).
`chess-tui` is the terminal front-end (Ratatui). `chess-gui` is the Slint GUI. `chess-trainer` is what both share: the board state and Learn mode.

## Commands
```bash
cargo build --workspace
cargo test --workspace                       # fast tests
cargo test -p chess-core --release -- --ignored   # slow perft tests
cargo test -p chess-gui --release -- --ignored    # slow: how well the engine finds mistakes
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
cargo run -p chess-tui
cargo run --release -p chess-gui             # includes Learn mode
```
Before saying a task is done, **all four must pass**: build, test, clippy, fmt.

## Picking a task
- Tasks in PLAN.md are tagged **[Light]** or **[Claude]**.
- If you are not Claude: **only do [Light] tasks.** If a [Light] task turns out to need changes
  to `movegen.rs`, `game.rs`, or any public signature in `chess-core`, stop and write the reason
  in the PLAN.md Progress Log instead of improvising.
- Do one task per session/request. Keep diffs small.

## Hard rules
1. **No chess crates** (`chess`, `shakmaty`, `pleco`, …). The engine is hand-written.
2. **No `thiserror` / `anyhow` in `chess-core`.** Errors are hand-written enums with `Display` + `std::error::Error`.
3. **No `unwrap()` / `expect()` / `panic!` in non-test `chess-core` code.** Return `Result`/`Option`.
4. `#![forbid(unsafe_code)]` stays in `chess-core`.
5. Never make `Game<S>`'s fields public or add a way to change `side_to_move` from outside. That would break the typestate guarantee.
6. Add dependencies with `cargo add`, not by hand-editing versions.
7. Don't refactor code outside the task's scope. Don't rename public items.
8. Don't delete or weaken existing tests to make them pass. Perft numbers in `chess-core/tests/perft.rs` are ground truth.

## Code conventions
- Edition 2024, `rustfmt` defaults.
- One concept per module (see the table below). Files under ~400 lines.
- `Square(u8)`: 0 = a1, 7 = h1, 56 = a8, 63 = h8. Use `Square::new(file, rank)` / `offset(df, dr)`, never raw index arithmetic outside `square.rs`.
- Public items get a `///` doc comment; one-line is fine.
- Tests: unit tests in a `#[cfg(test)] mod tests` at the bottom of the file; scenario tests in `chess-core/tests/`.
- Test names describe behaviour: `castling_through_attacked_square_is_illegal`.
- TUI: never panic on user input; show errors in the status bar.

## Where things are
| What | File |
|---|---|
| Square / piece / move types + `TryFrom` | `chess-core/src/{square,piece,mv}.rs` |
| Errors | `chess-core/src/error.rs` |
| FEN parse/print | `chess-core/src/fen.rs` |
| Move generation, legality, perft | `chess-core/src/movegen.rs` |
| Phantom-type game API, `AnyGame` | `chess-core/src/game.rs`, `chess-core/src/game/any_game.rs` |
| Game results, draw rules | `chess-core/src/outcome.rs` |
| Standard notation (`Nf3`) | `chess-core/src/san.rs` |
| Opening book: text, parser | `chess-core/data/openings.txt`, `chess-core/src/book.rs` |
| Puzzles: text, parser; picking script | `chess-core/data/puzzles.txt` (generated), `chess-core/src/puzzle.rs`; `scripts/pick-puzzles.sh` |
| Learn mode logic; reviews; results file | `chess-trainer/src/trainer.rs`; `chess-trainer/src/trainer/review.rs`; `chess-trainer/src/line_log.rs` |
| Board that takes clicks; GUI's FEN saves | `chess-trainer/src/controller.rs`; `chess-trainer/src/save.rs` |
| Attack and defence lessons: text; logic, parser; screen | `chess-gui/data/lessons.txt`; `chess-gui/src/lessons.rs`, `chess-gui/src/lessons/text.rs`; `chess-gui/ui/lessons.slint`, `chess-gui/src/bridge/lessons.rs` |
| Learn page (opens first) | `chess-gui/ui/home.slint`, `chess-gui/src/bridge/home.rs` |
| Learn mode in the terminal | `chess-tui/src/learn.rs`, `chess-tui/src/ui/lesson.rs` |
| Stockfish (optional, UCI) | `chess-gui/src/uci.rs`, used by `chess-gui/src/ai_worker.rs` and `chess-gui/src/bridge/games.rs` |
| Piece sets | `chess-gui/ui/pieces.slint`; flat ones drawn by `scripts/draw-pieces.sh` |
| Safe saving of progress files (shared) | `chess-trainer/src/progress_file.rs` |
| PGN reader | `chess-core/src/pgn.rs` |
| Coach for games against the computer; engine and buttons | `chess-gui/src/coach.rs`; `chess-gui/src/bridge/coach.rs` |
| Endgame table (K+Q/R/P v K); drills, their positions, results | `chess-core/src/endgame.rs`; `chess-gui/src/drills.rs`, `chess-gui/src/drills/*.rs`, `chess-gui/src/drill_log.rs` |
| Puzzle Rush; best scores | `chess-gui/src/rush.rs`; `chess-gui/src/rush_log.rs` |
| Move labels, comments, accuracy; famous games | `chess-gui/src/games/rating.rs`; `chess-gui/src/games/famous.rs`, `chess-gui/data/famous-games.pgn` |
| Progress page, achievements; accuracy per game | `chess-gui/src/overview.rs`, `chess-gui/ui/stats.slint`; `chess-gui/src/game_log.rs` |
| Bots; sounds; settings | `chess-gui/src/{bots,sounds,settings}.rs` |
| Copying state into the window | `chess-gui/src/bridge/view.rs` |
| Opening names (CC0 list) | `chess-core/src/opening_names.rs`, `chess-core/data/opening-names.tsv` |
| Game review: state, engine jobs, explanations, book departure | `chess-gui/src/games.rs`, `chess-gui/src/games/*.rs`, `chess-gui/src/bridge/games.rs` |
| Puzzles from own games: file; trainer part | `chess-gui/src/own_puzzles.rs`; `chess-gui/src/puzzles/own.rs` |
| Puzzle trainer logic; rating, reviews, results file | `chess-gui/src/puzzles.rs`; `chess-gui/src/puzzle_log.rs` |
| Macros `sq!`, `perft_tests!`, `pst!` | `chess-core/src/macros.rs` |
| README link checker (run after moving code) | `scripts/check-readme-links.sh` |
| TUI state / prompts / drawing / keys / save / errors | `chess-tui/src/{app,prompt,ui,input,save,error}.rs` |
| GUI | `chess-gui/ui/board.slint` (window), `chess-gui/ui/boards.slint` (3D/2D boards), `chess-gui/ui/{play,learn,puzzles}.slint` (one card per screen), `chess-gui/ui/widgets.slint` (buttons, colours); pieces: `scripts/draw-pieces.sh`, `chess-gui/src/*.rs`, `chess-gui/src/bridge/{learn,puzzles}.rs` |

## Git & GitHub
- Remote: `origin` = `git@github.com:Ridzzz0Alam/phantom-chess.git`, branch `main`.
- Commit or push only when the user asks. Run the four checks (build, test, clippy, fmt) before committing.
- Commits are authored **only** by the repo owner's own git identity (`git config user.name` / `user.email`).
  Never change that identity and never pass `--author`.
- **No AI attribution anywhere:** no `Co-Authored-By:` trailers, no "Generated with …" lines, no model
  names in commit messages, PR titles or PR descriptions. AI agents must not show up as co-authors or in
  the repository's Contributors list.
- Never commit secrets or local tool settings (`.env`, `.claude/settings.local.json`, …).

## When you finish
1. Tick the task's checkbox in PLAN.md.
2. Add one line to PLAN.md → Progress Log: `YYYY-MM-DD | <model> | <phase.task> | <short note>`.
3. Summarise what changed in ≤5 bullet points. Do not paste whole files back.
