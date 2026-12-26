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

Phases 5 to 9 bring the useful parts of chess.com's Diamond membership, in the order that helps a 600 player most.
Not possible: chess.com's own videos, lessons, bots and artwork (copyright), and anything that needs other players.

### Phase 5 — Play with a coach ✅
- [x] [Claude] "Coach" opponent on the Play screen: checks every move before the computer answers, warns about
  mistakes in simple words without giving the better move away, and offers "Take it back" / "Play it anyway".
- [x] [Claude] Hints in two steps: the piece, then the move. Book moves are praised with their explanation.
- [x] [Claude] Name of the opening above the move list (3,865 names from Lichess).

**Done when:** hanging a piece against the coach always brings a warning before the piece is taken.

### Phase 6 — Endgame drills ✅
- [x] [Claude] Drills against the engine: K+Q v K, K+R v K, king and pawn endings. Each has a goal (win, or hold the
  draw), short instructions and a result that is saved; the coach's stalemate warning already works.
- [x] [Claude] Endgame puzzles: the `pawnEndgame` and `rookEndgame` themes of the Lichess puzzle database.

### Phase 7 — Puzzle Rush ✅
- [x] [Claude] Solve as many puzzles as possible in 3 or 5 minutes; they get harder; three misses end the run.
- [x] [Light] Save the best score per mode; missed puzzles join the normal reviews.

### Phase 8 — Full review and statistics ✅
- [x] [Claude] Comment on every move in Games, not only on mistakes, with labels (best, good, mistake, blunder…).
- [x] [Claude] Accuracy score, with Lichess's published formula (section 4).
- [x] [Claude] Optional: use Stockfish as a separate program if the owner has installed it. "Brilliant" labels need it.
- [x] [Light] Progress page: openings learned, puzzle rating over time, accuracy per game.

### Phase 9 — Fun ✅
- [x] [Claude] Bots with their own character and strength (own names and pictures).
- [x] [Light] Achievements, board colours, sounds.
- [x] [Light] Other piece sets (two more flat ones of our own, two more 3D ones from Staunton-Pieces).
- [x] [Claude] A few famous master games to play through (six classics, `chess-gui/data/famous-games.pgn`).

### Phase 10 — Attack and defence lessons ✅
The owner does not want to play games here: tutorials to learn from and review in free time come first.
- [x] [Claude] Lessons as text (9 attack, 8 defence): explained positions, then questions; the engine checks every move.
- [x] [Claude] Finished lessons come back for review with the same schedule as openings (`ReviewLog` in `line_log.rs`).
- [x] [Claude] Learn page that opens first; the menu starts with the courses, Play is last. Lessons link to puzzles.

### Small extras (any time)
- [x] [Light] Game-over overlay in the GUI.
- [x] [Light] Use SAN in the normal game's move list (`Position::to_san`).
- [x] [Claude] Realistic 3D board (`chess-gui/ui/boards.slint`), 2D switch, sliding pieces.
- [x] [Claude] Flat board in the style of chess.com (now the default), dark window with a menu and one card per screen.
- [x] [Light] Remember the 2D/3D choice; choice of board colours.
- [x] [Light] Move and capture sounds.
- [x] [Claude] Learn mode in the terminal version (the book is already in `chess-core`).
- [x] [Light] More openings: Vienna Game, Four Knights and Scotch as White; replies to 1.e3 and 1.Nf3 as Black.

## 3. Suggested daily routine (about 30 minutes)
1. **5 min:** practise one opening here until a run is clean.
2. **15 min:** puzzles here (press **Puzzles**); missed ones come back the next day.
3. **10 min or more:** one slow game (10 minutes or longer). Before every move ask: *what does my opponent
   threaten, and is the piece I am moving safe there?* Afterwards, find your first blunder.

Learn in this order: **Italian Game** → **Black: stop the early queen attack** → **Black: against the
Italian** → **Black: against 1.d4** → then the Scandinavian, Caro-Kann, French and Sicilian as they come up.
Leave the London and Queen's Gambit until you want to open with 1.d4.

## 4. Free resources
Checked at the source on 2026-12-26. The repository is public, so anything bundled must allow redistribution.

| Resource | Licence | Use |
|---|---|---|
| [Lichess opening names](https://github.com/lichess-org/chess-openings) | CC0 | Bundled: `chess-core/data/opening-names.tsv` |
| [Lichess database](https://database.lichess.org/): puzzles, games, evaluations | CC0 | Puzzles bundled; more themes for phases 6 and 7 |
| [Lichess broadcasts](https://database.lichess.org/#broadcasts): 1.3 million master games | CC BY-SA 4.0: name the source, keep the licence for the games file | A small set of master games to study in Games |
| [Lichess accuracy formula](https://lichess.org/page/accuracy) | Published formula | Phase 8: `103.1668 * exp(-0.04354 * (before - after)) - 3.1669`, win chances in percent |
| [Stockfish](https://stockfishchess.org/download/) | GPL | Phase 8, only as a separate program the owner installs; do not bundle it |
| [Capablanca, Chess Fundamentals](https://www.gutenberg.org/ebooks/33870) | Public domain in the USA; check other countries | Source for endgame lessons, retold in our own simple words |
| Lichess sounds | Mixed: several sets AGPL or non-commercial | Do not bundle. Look for CC0 sounds or make our own |
| Other master games (TWIC, Lumbra's Gigabase) | No clear licence found | Do not bundle; the owner can open any PGN file in Games |

## 5. Progress Log
<!-- One line per finished task: YYYY-MM-DD | model | phase.task | note -->
2026-12-26 | claude-opus-5-6 | 1 | Learn mode in the GUI; new modules san.rs, book.rs, trainer.rs, bridge/learn.rs. Frequencies: first 90 MB of the Lichess 2026-10 file, both players < 1000, no bullet. Checked by hand in the real window.
2026-12-26 | claude-opus-5-6 | extra | 3D board from pre-rendered MIT images (fixed camera, not a rotatable scene). Squares and pieces are separate layers; `slide-cols/rows` in SquareData animate only a newly played move (`State::shown`).
2026-12-26 | claude-opus-5-6 | 3 | Puzzle trainer: puzzle.rs + data/puzzles.txt (3,616 puzzles, scripts/pick-puzzles.sh), chess-gui puzzles.rs, puzzle_log.rs, bridge/puzzles.rs, ui/puzzles.slint. Built before Phase 2; puzzle_log.rs already has the safe save format and waits of 1, 2, 4, 8 days that Phase 2 needs. Checked in the real window.
2026-12-26 | claude-opus-5-6 | extra | chess.com-style 2D board, default. Pieces are our own drawings (scripts/draw-pieces.sh); chess.com's images are copyrighted.
2026-12-26 | claude-opus-5-6 | extra | Window rebuilt after chess.com's layout: menu, player rows, one card per screen (play/learn/puzzles.slint, widgets.slint). Learn is now a Slint global. The move list uses SAN.
2026-12-26 | claude-opus-5-6 | 2 | Saved opening progress and reviews: line_log.rs, trainer/review.rs, ui/learn.slint. Safe file handling moved from puzzle_log.rs to progress_file.rs (shared; puzzles.txt format unchanged). Checked in the real window.
2026-12-26 | claude-opus-5-6 | 4 | Game review from PGN files: pgn.rs, games.rs + games/, own_puzzles.rs, puzzles/own.rs, bridge/games.rs, ui/games.slint; dependency rfd (file dialog). Depth 5, measured on the puzzle set (slow GUI test). Checked in the real window with sample files, not yet with a real chess.com download.
2026-12-26 | claude-opus-5-6 | 5 | Coach: coach.rs, bridge/coach.rs, Coaching global in ui/play.slint; opening_names.rs with a CC0 list from Lichess. judge() and warn() are shared with the game review. New phases 5-9 and a table of free resources. Checked in the real window.
2026-12-26 | claude-opus-5-6 | 6 | Endgame drills: endgame.rs (exact table for K+Q/R/P v K, 0.4 s in release), drills.rs + drills/, drill_log.rs, bridge/drills.rs. Puzzle set regenerated with pawn and rook endgames: 4,579 puzzles, none lost. Checked in the real window.
2026-12-26 | claude-opus-5-6 | 7 | Puzzle Rush: rush.rs, rush_log.rs, puzzles/rush.rs. A miss is written to puzzles.txt as `rush`: reviewed, but not rated. bridge.rs split: refresh and helpers are in bridge/view.rs. Start and stop checked in the real window, a whole run only in tests.
2026-12-26 | claude-opus-5-6 | 8 | Label and comment for every move of both sides, accuracy, progress page: games/rating.rs, game_log.rs, overview.rs, ui/stats.slint. puzzles.txt has new `day` rows (rating history). Stockfish support not built.
2026-12-26 | claude-opus-5-6 | 9 | Bots (bots.rs), generated sounds (sounds.rs, new dependency rodio), board colours and settings, achievements, famous games. No other piece sets yet. Checked in the real window, except how the sounds sound.
2026-12-26 | claude-opus-5-6 | 8 | Stockfish for the game review: uci.rs, "Engine" button on Games, `!!` for sacrifices (rating.rs). Falls back to the built-in engine. Checked in the real window with Stockfish 19.
2026-12-26 | claude-opus-5-6 | extras | Game-over overlay, piece sets (ui/pieces.slint, settings file version 2, version 1 still read). A whole Puzzle Rush played in the real window.
2026-12-26 | claude-opus-5-6 | extras | New crate chess-trainer (controller, trainer, line_log, progress_file, save moved from chess-gui). Learn mode in the terminal on top of it, tested with TestBackend only.
2026-12-26 | claude-opus-5-6 | extras | Vienna, Four Knights, Scotch; 1.e3 and 1.Nf3 as Black: 18 openings, 80 lines. Every taught move of the whole book checked with Stockfish at depth 16; it corrected two of the new ones.
2026-12-26 | claude-opus-5-6 | 10 | Attack and defence lessons, Learn page, new menu order. LineLog is now an alias of the generic ReviewLog (training.txt unchanged). Checked in the real window.
