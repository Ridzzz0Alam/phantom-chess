# PROGRESS.md: where we left off

> **Read this first when resuming.** It is the short handoff note between work sessions.
> PLAN.md is the full roadmap (checkboxes + Progress Log); this file says *what state the code is in
> right now* and *what to do next*. Update the "Current state" and "Next steps" sections at the end
> of every session.

_Last updated: 2026-12-26 (session 6: Phase 2, saved opening progress and reviews)_

## Current state
- **The university project is finished and graded.** The project is now the owner's personal chess trainer;
  the roadmap is the new PLAN.md. The idea of replacing chess with a space shooter (PLAN2.md) is dropped.
- **Phase 1 (Learn openings) is done** in the GUI: 13 openings, 51 lines, study and practice modes.
- **Phase 3 (puzzles) is done**: 3,616 puzzles rated 400–1200, own puzzle rating, hints, solutions, theme filter; missed
  puzzles come back after 1, 2, 4, 8 days. Results are in `saves/puzzles.txt` (relative to the start folder).
- **Phase 2 (remember openings) is done**: results per line in `saves/training.txt`, reviews after 1, 2, 4… 64 days,
  "Due today" button, lines learned per opening. Both trainers save through `progress_file.rs`.
- The GUI follows chess.com's layout: menu (Play / Puzzles / Learn), board with player rows, one card per screen.
  Shared widgets and colours are in `ui/widgets.slint`. Flat board by default, 3D from the menu; always dark.
- Session 5's work (puzzles, new window) is committed and pushed to `main`. Session 6's work
  (saved opening progress) is too.
- The repository is `Ridzzz0Alam/phantom-chess` (public). The old address, `Phantom-Chess-Game-Rust`, now leads to the
  unrelated `codeforces` project: never push chess there.

### How to run
- `cargo run --release -p chess-gui`, then choose Play, Puzzles or Learn in the menu.
- `cargo run -p chess-tui` for the terminal version (no Learn mode there yet). Press `?` for keys.

## Next steps
1. **Owner:** use Learn, "Due today" and the puzzles for a few days, and note
   anything confusing.
2. Phase 4: learn from my own games.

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

## Decisions worth remembering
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
