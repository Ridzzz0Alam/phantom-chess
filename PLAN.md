# PLAN.md — phantom-chess as a personal chess trainer

> The university project is finished and graded. The old roadmap is in the git history
> (`git show 1950662:PLAN.md`). From here on this is the owner's own tool for getting better at chess.

**Owner:** rated about 600 on chess.com (December 2026).
**First goal:** 1000. Openings get you a playable game; at this level most games are then decided by
hanging pieces and short tactics, so Phase 3 matters more for rating than adding more openings.

## 0. How to use this file (for AI agents)
- Work one phase at a time. Tick tasks when done and add a line to the Progress Log.
- **[Claude]** = design-heavy. **[Light]** = mechanical and fully specified.
- The rules in AGENTS.md still apply.

## 1. How Learn mode works

| Piece | File |
|---|---|
| Opening lines, explanations, frequencies | `chess-core/data/openings.txt` (format described at the top) |
| Parser and types (`Opening`, `Line`, `Step`) | `chess-core/src/book.rs` |
| Standard notation (`Nf3`, `exd5`, `O-O`) | `chess-core/src/san.rs` |
| Study / practice logic, no Slint | `chess-gui/src/trainer.rs` |
| Learned lines, "Due today", which line is asked | `chess-gui/src/trainer/review.rs` |
| Results per line, waits, `saves/training.txt` | `chess-gui/src/line_log.rs`, `chess-gui/src/progress_file.rs` |
| Panel and callbacks | `chess-gui/ui/learn.slint`, `chess-gui/src/bridge/learn.rs` |

Rules for the book (enforced by `chess-core/tests/book.rs`):
- Every move by the learner has an explanation.
- The learner has exactly **one** answer per position; only the opponent branches.
- The engine must not consider a taught move a blunder (slow test). It is a shallow engine: a pass means
  "nothing hangs", not "theory approved".
- Frequencies come from real games between players under 1000, never from memory.

## 2. Phases

### Phase 1 — Learn openings ✅
- [x] [Claude] SAN reading and writing.
- [x] [Claude] Opening book: 13 openings, 51 lines, with frequencies from 11,222 Lichess games.
- [x] [Claude] Study mode: Next / Back with an explanation of each move.
- [x] [Claude] Practice mode: simulated opponent weighted by real frequencies, hints, mistakes taken back.
- [x] [Claude] "Learn openings" button in the GUI; the current game is kept.

### Phase 2 — Remember what I learned ✅
- [x] [Claude] Save results per line to `saves/training.txt`: attempts, clean runs, last practised date.
  Hand-written format, errors shown in the panel, a corrupt file must never lose data silently.
- [x] [Claude] Spaced repetition: a clean run doubles the wait before a line is due (1, 2, 4, 8… days); a
  mistake resets it to 1. Only a clean run of a *due* line doubles it; the longest wait is 64 days.
- [x] [Claude] "Due today" button that mixes due lines from all openings.
- [x] [Light] Show "n of m lines learned" next to each opening's name.

**Done when:** closing and reopening the app keeps progress, and the due list matches the dates.

### Phase 3 — Tactics trainer (the biggest rating gain) ✅
- [x] [Claude] Bundle a few thousand puzzles rated 400–1200 from the CC0 Lichess puzzle database, picked by theme:
  hanging piece, fork, pin, skewer, mate in 1, mate in 2, back-rank mate.
- [x] [Claude] Puzzle mode on the existing board: find the move, see the solution, retry.
- [x] [Claude] Own puzzle rating that moves with results, so difficulty follows the player.
- [x] [Light] Filter by theme.

**Done when:** 20 puzzles can be solved in a row without leaving the board, and failed ones come back later.

### Phase 4 — Learn from my own games ✅
- [x] [Claude] PGN reader (SAN parsing already exists).
- [x] [Claude] Load a PGN file exported from chess.com. Fetching games by username is optional and only with the
  owner's go-ahead, because it sends the username to chess.com. (Not built: files only, no network code.)
- [x] [Claude] Show where the game left the opening book and what the book move was.
- [x] [Claude] Find blunders with the engine on a worker thread (`AiWorker`, a second one) and turn them into puzzles.
  The built-in engine is good enough at depth 5 (81% of known mistakes found, 0.5% false alarms); no Stockfish needed.

### Phase 5 — Endgames and progress
- [ ] [Claude] Drills against the engine: K+Q v K, K+R v K, king and pawn endings.
- [ ] [Light] Progress page: openings learned, puzzle rating over time.

### Small extras (any time)
- [ ] [Light] Game-over overlay in the GUI.
- [x] [Light] Use SAN in the normal game's move list (`Position::to_san`).
- [x] [Claude] Realistic 3D board (`chess-gui/ui/boards.slint`), 2D switch, sliding pieces.
- [x] [Claude] Flat board in the style of chess.com (now the default), dark window with a menu and one card per screen.
- [ ] [Light] Remember the 2D/3D choice; choice of board and piece styles (Staunton-Pieces has more).
- [ ] [Light] Move and capture sounds.
- [ ] [Claude] Learn mode in the terminal version (the book is already in `chess-core`).
- [ ] [Light] More openings: Vienna Game, Four Knights and Scotch as White; replies to 1.e3 and 1.Nf3 as Black.

## 3. Suggested daily routine (about 30 minutes)
1. **5 min:** practise one opening here until a run is clean.
2. **15 min:** puzzles here (press **Puzzles**); missed ones come back the next day.
3. **10 min or more:** one slow game (10 minutes or longer). Before every move ask: *what does my opponent
   threaten, and is the piece I am moving safe there?* Afterwards, find your first blunder.

Learn in this order: **Italian Game** → **Black: stop the early queen attack** → **Black: against the
Italian** → **Black: against 1.d4** → then the Scandinavian, Caro-Kann, French and Sicilian as they come up.
Leave the London and Queen's Gambit until you want to open with 1.d4.

## 4. Progress Log
<!-- One line per finished task: YYYY-MM-DD | model | phase.task | note -->
2026-12-26 | claude-opus-5-6 | 1 | Learn mode in the GUI; new modules san.rs, book.rs, trainer.rs, bridge/learn.rs. Frequencies: first 90 MB of the Lichess 2026-10 file, both players < 1000, no bullet. Checked by hand in the real window.
2026-12-26 | claude-opus-5-6 | extra | 3D board from pre-rendered MIT images (fixed camera, not a rotatable scene). Squares and pieces are separate layers; `slide-cols/rows` in SquareData animate only a newly played move (`State::shown`).
2026-12-26 | claude-opus-5-6 | 3 | Puzzle trainer: puzzle.rs + data/puzzles.txt (3,616 puzzles, scripts/pick-puzzles.sh), chess-gui puzzles.rs, puzzle_log.rs, bridge/puzzles.rs, ui/puzzles.slint. Built before Phase 2; puzzle_log.rs already has the safe save format and waits of 1, 2, 4, 8 days that Phase 2 needs. Checked in the real window.
2026-12-26 | claude-opus-5-6 | extra | chess.com-style 2D board, default. Pieces are our own drawings (scripts/draw-pieces.sh); chess.com's images are copyrighted.
2026-12-26 | claude-opus-5-6 | extra | Window rebuilt after chess.com's layout: menu, player rows, one card per screen (play/learn/puzzles.slint, widgets.slint). Learn is now a Slint global. The move list uses SAN.
2026-12-26 | claude-opus-5-6 | 2 | Saved opening progress and reviews: line_log.rs, trainer/review.rs, ui/learn.slint. Safe file handling moved from puzzle_log.rs to progress_file.rs (shared; puzzles.txt format unchanged). Checked in the real window.
2026-12-26 | claude-opus-5-6 | 4 | Game review from PGN files: pgn.rs, games.rs + games/, own_puzzles.rs, puzzles/own.rs, bridge/games.rs, ui/games.slint; dependency rfd (file dialog). Depth 5, measured on the puzzle set (slow GUI test). Checked in the real window with sample files, not yet with a real chess.com download.
