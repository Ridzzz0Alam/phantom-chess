# PROGRESS.md: where we left off

> **Read this first when resuming.** It is the short handoff note between work sessions.
> PLAN.md is the full roadmap (checkboxes + Progress Log); this file says *what state the code is in
> right now* and *what to do next*. Update the "Current state" and "Next steps" sections at the end
> of every session.

_Last updated: 2026-12-26 (session 8: attack and defence lessons)_

## Current state
- **Phase 10 is done** (committed and pushed to `main`): 17 attack and defence lessons and a Learn page that opens first. The owner does not
  want to play games here; tutorials to learn from and review come first. Results are in `saves/lessons.txt`.
- New lessons only need text in `chess-gui/data/lessons.txt`; then run `cargo test -p chess-gui --release lessons -- --ignored`
  (about a minute): the engine reports bad answers and good moves the lesson would reject.
- **The university project is finished and graded.** The project is now the owner's personal chess trainer;
  the roadmap is the new PLAN.md. The idea of replacing chess with a space shooter (PLAN2.md) is dropped.
- **Phase 1 (Learn openings) is done** in the GUI and the terminal: 18 openings, 80 lines, study and practice modes.
- **Phase 3 (puzzles) is done**: 4,579 puzzles rated 400–1200, own puzzle rating, hints, solutions, theme filter; missed
  puzzles come back after 1, 2, 4, 8 days. Results are in `saves/puzzles.txt` (relative to the start folder).
- **Phase 2 (remember openings) is done**: results per line in `saves/training.txt`, reviews after 1, 2, 4… 64 days,
  "Due today" button, lines learned per opening. Both trainers save through `progress_file.rs`.
- **Phase 4 (my own games) is done**: Games screen opens a PGN file, shows where the book ended, explains mistakes,
  and turns them into puzzles (`saves/my-mistakes.txt`, results in `saves/puzzles.txt`).
- Tried only with hand-written files in chess.com's format so far, not with a real download from chess.com.
- **Phase 5 (coach) is done**: Play → Coach. Warns before the computer answers, "Take it back" / "Play it anyway",
  two-step hints, opening names.
- **Phases 6 to 9 are done** (committed and pushed to `main`): Endgames (7 drills against perfect play), Rush,
  full game review with accuracy, Progress page, six bots, board colours, sounds, famous games.
- **Every item in PLAN.md is ticked.** The last ones (Stockfish support, piece sets, game-over overlay, Learn mode in the terminal, five
  openings) are committed and pushed to `main` too.
- The crate `chess-trainer` holds what both front-ends share; `chess-gui/src/main.rs` imports its modules, so `crate::controller`
  still works there.
- New files in `saves/`: `endgames.txt`, `rush.txt`, `games.txt`, `settings.txt`. An older version of the app cannot read a
  `puzzles.txt` written by this one (new `day` and `rush` rows); it would move it aside.
- The GUI follows chess.com's layout: menu (Learn / Openings / Attack / Defence / Endgames / Puzzles / Rush / My games / Progress / Play), board with player rows, one card per screen.
  Shared widgets and colours are in `ui/widgets.slint`. Flat board by default, 3D from the menu; always dark.
- Session 5's work (puzzles, new window) is committed and pushed to `main`. Session 6's work
  (saved opening progress, Phase 4, Phase 5) is too.
- The repository is `Ridzzz0Alam/phantom-chess` (public). The old address, `Phantom-Chess-Game-Rust`, now leads to the
  unrelated `codeforces` project: never push chess there.

### How to run
- `cargo run --release -p chess-gui`, then choose a screen in the menu.
- `cargo run -p chess-tui` for the terminal version (press `L` for Learn mode). Press `?` for keys.

## Next steps
1. **Owner:** go through the attack and defence lessons for a few days, and note anything confusing, too easy or missing.
2. **Owner:** open a real PGN download from chess.com in Games; report any game or explanation that looks wrong.
3. **Owner:** play a few games against the coach; note warnings that come too often, too late or not at all.
4. **Not tried in the real window yet:** playing the rook, escort, opposition and corner drills to the end;
   Learn mode in a real terminal. Unit tests cover them.
5. **Owner:** listen to the sounds (nobody has yet), and say which bot feels right.
6. **Owner:** optional: install Stockfish and choose it under Games → Engine.
7. The plan is finished; new ideas need new entries in PLAN.md.

## Session log
- **2026-11-20**: Phases 1–7 in one session. Engine, FEN, move generation (perft-verified),
  phantom-type `Game<S>` + `AnyGame`, Ratatui TUI with save/load/undo, README with techniques table,
  three `macro_rules!` macros. Repo pushed to GitHub; PROGRESS.md handoff file created.
- **2026-11-28**: Phase 8. `chess-core/src/ai.rs` + `ai/eval.rs` (alpha-beta, iterative deepening, MVV-LVA,
  quiescence, `pst!` tables) and `chess-gui/src/ai_worker.rs` (thread, two channels, Arc stop flag, Arc<Mutex> progress).
  Then Phase 9: Slint GUI (`ui/board.slint`, `controller.rs`, `bridge.rs`, `save.rs`), checked in the real window.
  Then Phase 10: final review (try_lock progress, try_borrow_mut), README for A2, GUI screenshots.
- **2026-12-02**: No code changes. Recap, then reviewed PLAN2.md (possible replacement project); notes in
  "Project switch discussion" above. Waiting on the owner's answers before doing anything.
- **2026-12-26**: Project graded. New PLAN.md, PLAN2.md removed. Built Learn mode: `san.rs`, `book.rs` + `data/openings.txt`
  (chess-core), `trainer.rs`, `bridge/learn.rs` (chess-gui). Checked in the real window.
- **2026-12-26 (session 5)**: Phase 3, and a chess.com-style 2D board at the owner's request (the 3D one looked fake to them).
  Then the whole window was rebuilt after looking at chess.com with the owner's go-ahead. All checks green, tested in the real window.
- **2026-12-26 (session 6)**: Phase 2: `line_log.rs`, `trainer/review.rs`, and `progress_file.rs` (taken out of `puzzle_log.rs`).
  Tested in the real window, including a killed app, a cut-off file and an unreadable file.

- **2026-12-26 (session 6, second part)**: Phase 4: `pgn.rs` (chess-core), `games.rs` + `games/`, `own_puzzles.rs`,
  `puzzles/own.rs`, `bridge/games.rs`, `ui/games.slint`. New dependency `rfd` (file dialog). Tested in the real window.

- **2026-12-26 (session 6, third part)**: Phase 5: `coach.rs`, `bridge/coach.rs`, `opening_names.rs` (chess-core). PLAN.md
  has new phases 5 to 9 after comparing with chess.com's Diamond membership. Tested in the real window.
- **2026-12-26 (session 7)**: Phase 5 committed. Phases 6 to 9 built. New dependency `rodio` (sound; on Linux it needs the
  ALSA development package to build).
- **2026-12-26 (session 7, second part)**: Phases 6 to 9 committed. Then the rest of PLAN.md, see its Progress Log.
- **2026-12-26 (session 8)**: Phase 10: `lessons.rs`, `lessons/text.rs`, `data/lessons.txt`, `bridge/{home,lessons}.rs`, `ui/{home,lessons}.slint`.

## Decisions worth remembering
- Only Stockfish may call a move brilliant: the built-in engine calls real sacrifices blunders.
- Both front-ends write `saves/training.txt`; running them at the same time can lose results.
- A sleeping, wrong or missing outside engine is dropped for good (setting back to built-in) with a message, never retried silently.
- Endgame drills use the exact table, never the search. The player always has White. A draw by repetition in a drill that
  should be won is not saved as a run.
- Pip and Nell may allow mate in one: they look too short a way ahead to see it, and beginners should be able to win.
- Accuracy is a plain average of the per-move formula (Lichess weights its game accuracy differently), without book and
  forced moves. Famous games are never analysed or logged.
- The progress page reads the results files each time it is opened; achievements are calculated, not stored.
- The coach uses the same judgement and texts as the game review (`games/analysis.rs`, `games/explain.rs`: `warn` never
  names the better move, `explain` does). It has its own engine thread and starts thinking during the player's turn.
- The computer waits while `Coach::holds_computer()`. `State::sync` runs the coach first, then the computer.
- Coached mistakes are not saved as puzzles yet.
- Game review never uses the network and never sends or stores player names; fetching games by username needs the
  owner's explicit go-ahead first.
- The player is the name found in most games of the file (at least two); with a single game the owner picks the side.
- A move is a mistake if it costs 1.5 pawns or more *and* 12% winning chances, or misses mate in 1 or 2. So slips in
  games that are already decided are not flagged. The thresholds are in `games/analysis.rs`; the slow GUI test guards them.
- Own puzzles have ids starting with `my-`: no rating, not in the totals, due the day after they are added. Every move
  about as good as the best one solves them; the opening book's move is preferred as "better move".
- Solving any puzzle before it is due does not lengthen its wait (as with openings).
- While the engine works, the bridge refreshes only what it found; refilling the game list broke its open drop-down.
- `chess-core` is optimised in debug builds too (root `Cargo.toml`), otherwise the engine tests take a minute.
- `Position::make_move` is **checked** (returns `Result<(), MoveError>`); the unchecked `apply` is `pub(crate)`.
- FEN parsing is strict (one king each, no back-rank pawns, castling/ep must be consistent,
  side not to move can't be in check).
- Threefold repetition and the 50-move rule end the game automatically (no "claim" step).
- `compile_fail,E0xxx` codes are **not** checked by stable rustdoc; they were verified manually.
- TUI undo stack stores whole `AnyGame` snapshots (not FEN strings) so history and repetition
  counts survive undo. Load key is `o` because `l` is cursor-right (hjkl).
- `sq!(z9)` is a compile error (E0080, const-eval panic); `perft_tests!` lines accept attributes such as
  `#[ignore = "..."]`; `pst!` rows are written rank 8 first.
- AI stop flag is a fresh `Arc<AtomicBool>` per request (no reset race); replies carry a `RequestId`.
  The progress Mutex is locked only to copy a finished iteration, never during search.
- `AiWorker::progress()` returns `Option` (try_lock): `None` just means "try again next tick".
- GUI: `controller.rs` is Slint-free (unit-tested); `bridge.rs` only maps it to Slint. Computer plays the side
  at the top of the board; human clicks are ignored while it thinks.
- Git: commits authored only by the owner; no AI co-author lines (see AGENTS.md → Git & GitHub).

- Puzzles: only the first try changes the rating; a hint or the solution counts as missed; any checkmate is accepted.
  "1 day" is 18 hours, so practising a bit earlier the next day still finds the reviews ready.
- Board art must be freely licensed (public repo): never copy chess.com's piece images. The flat
  pieces come from `scripts/draw-pieces.sh`; edit that, not the SVG files.
- Openings: a line is "learned" if its latest run had no mistakes or hints. A slip is saved at once, so closing the app
  does not hide it. Practising before the due date never changes the date, except that a slip resets it to 1 day.
- `training.txt` knows a line by side + moves, so titles can change freely; changing a line's moves in the book starts it
  afresh (the old result stays in the file).
- Learn mode has its own `Controller` for its board, so the game in progress is never touched.
- The opening book allows one answer per position for the learner; only the opponent branches.
- Opening frequencies come from the Lichess monthly archive: the live explorer API now needs a login.

## Open questions for the owner
- Strict FEN validation vs. silently fixing sloppy castling/ep fields: currently strict.
- README links point at line numbers; after moving code run `sh scripts/check-readme-links.sh` and fix
  any link whose printed line is wrong.

## How to resume
```bash
git pull
cargo test --workspace            # should be all green
cargo run -p chess-tui            # play in the terminal
```
Then tell the agent: "read PROGRESS.md and continue".
