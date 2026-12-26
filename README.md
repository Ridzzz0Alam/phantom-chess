# phantom-chess

A complete chess game written in Rust, with a hand-written rules engine, a terminal UI, and a
graphical UI (Slint) where you can play against a computer opponent, learn openings and solve tactics puzzles.

Its headline feature is **phantom-type turns**: whose turn it is is part of the *type*.
A `Game<WhiteToMove>` can only turn into a `Game<BlackToMove>` (or a finished game) and back again,
and playing a move *consumes* the old game. So code in which the same side moves twice does not compile.

![The puzzle trainer in the Slint GUI](docs/screenshots/gui-puzzles.png)
<sub>The puzzle trainer after a puzzle: the solution, the idea behind it, and your results.</sub>

The terminal UI plays the same engine in a terminal:

```text
┌ phantom-chess ───────────────────────────────────────────┐┌ Status ─────────────────────────┐
│8    ♜      ♞      ♝      ♛      ♚      ♝      ♞      ♜   ││Turn: Black                      │
│                                                          ││Move 2  (50-move clock 1)        │
│7    ♟      ♟      ♟      ♟             ♟      ♟      ♟   │└─────────────────────────────────┘
│                                                          │┌ Moves ──────────────────────────┐
│6    ·             ·                                      ││  1. e2e4  e7e5                  │
│                                                          ││  2. g1f3                        │
│5                                ♟                        ││                                 │
│                                                          ││                                 │
│4                                ♟                        ││                                 │
│                                                          ││                                 │
│3                                       ♞                 ││                                 │
│                                                          ││                                 │
│2    ♟      ♟      ♟      ♟             ♟      ♟      ♟   ││                                 │
│                                                          ││                                 │
│1    ♜      ♞      ♝      ♛      ♚      ♝             ♜   ││                                 │
│     a      b      c      d      e      f      g      h   ││                                 │
└──────────────────────────────────────────────────────────┘└─────────────────────────────────┘
arrows/hjkl move · Enter select · : type move · u undo · ? help · q quit
```
<sub>Text capture of the terminal UI (colours not shown). Black's knight on b8 is selected; the dots mark its legal moves.</sub>

## Contents
- [Quick start](#quick-start)
- [Controls](#controls)
- [Graphical UI](#graphical-ui)
- [Attack and defence lessons](#attack-and-defence-lessons)
- [Learn mode](#learn-mode)
- [Puzzles](#puzzles)
- [Computer opponent](#computer-opponent)
- [The phantom-type design](#the-phantom-type-design)
- [Techniques used](#techniques-used)
- [Architecture](#architecture)
- [Rules implemented](#rules-implemented)
- [Testing](#testing)
- [Credits](#credits)
- [Roadmap](#roadmap)

## Quick start

You need a stable Rust toolchain that supports **edition 2024** (`rustup update stable`).

```bash
cargo run -p chess-tui                      # terminal UI, from the starting position
cargo run -p chess-tui -- "<FEN>"           # or start from any position
cargo run --release -p chess-gui            # graphical UI (Slint); --release makes the AI much faster
cargo test --workspace                      # run the test suite
cargo doc -p chess-core --no-deps --open    # browse the engine's API docs
```

A terminal with true colour and Unicode support (e.g. Windows Terminal, iTerm2, most Linux terminals)
looks best. If the chess symbols render badly, press `g` to switch to letters.

The first build of `chess-gui` compiles Slint and takes a few minutes. The GUI needs no
special font: its pieces are pictures. On Linux, the sounds need the ALSA development package to build
(`libasound2-dev` on Debian and Ubuntu).

## Controls

These are the terminal UI's keys; the GUI is driven with the mouse (see [Graphical UI](#graphical-ui)).

| Key | Action |
|---|---|
| `←↑↓→` / `h j k l` | Move the cursor |
| `Enter` / `Space` | Select a piece, then press again on a target square to move it |
| `Esc` | Cancel the selection or prompt |
| `:` | Type a move in coordinate notation (`e2e4`, promotion `e7e8q`), or `fen <FEN>` to load a position |
| `u` / `U` | Undo the last action / undo everything |
| `f` | Flip the board |
| `g` | Switch between chess symbols and letters |
| `L` | [Learn mode](#learn-mode); its own keys are at the bottom of the screen and under `?` |
| `n` | New game |
| `s` / `o` | Save the game to `saves/<name>.fen` / open (load) a save |
| `r` / `d` | Resign (side to move) / agree to a draw |
| `?` | Help screen (generated from the same key table that handles the keys) |
| `q` / `Ctrl-C` | Quit |

When a pawn reaches the last rank, a popup asks for the promotion piece (`q`, `r`, `b` or `n`).
Every rejected move or bad input is explained in the status bar, e.g. *"e2e5 is not a legal move"*,
*"the piece on e7 is not yours"*, *"invalid FEN board: expected 8 ranks, found 2"*. Nothing panics.

## Graphical UI

The GUI (`chess-gui`, Assignment 2) is written with [Slint](https://slint.dev). Its layout follows chess.com: a menu on
the left (**Learn**, **Openings**, **Attack**, **Defence**, **Endgames**, **Puzzles**, **Rush**, **My games**, **Progress**, **Play**), the board in the middle, and one card with everything for that screen.
- **2D or 3D board**: a flat board in the style of chess.com in four colours, or a rendered 3D set. The entries at the
  bottom of the menu switch board, colour, **pieces** (three flat and three 3D sets) and **sound**. The choices are remembered. Pieces slide when they move.
- **Click** a piece to select it; dots mark empty target squares and rings (frames in 3D) mark captures. Click a target to move,
  the piece again to deselect, or another of your pieces to switch. Illegal clicks explain why in the status line.
- **Promotion** opens a chooser with the four pieces.
- **New game**, **Undo move**, **Flip board** (in the menu); **Save / Load** use the name in the text box and the same `saves/<name>.fen` files as the TUI.
- **Opponent: Computer**: the computer takes the side at the top of the board (Black, or White if flipped).
  Choose one of six **bots** ([`bots.rs`](chess-gui/src/bots.rs)), from Pip, who forgets pieces, to Kira, the engine at
  full strength. While the strong ones think, the panel shows their current depth, best move and node count; Undo takes
  back your move *and* the reply.
- **The result** is shown over the board when a game ends, with **New game** and **Look at the board**.
- Highlights: last move and selected piece (yellow; the selected piece is blue in 3D), king in check (red).

![Choosing a promotion piece](docs/screenshots/gui-promotion.png)

![The end of a game, with the Simple pieces](docs/screenshots/gui-result.png)

The GUI's game logic lives in a Slint-free [`Controller`](chess-trainer/src/controller.rs) (unit-tested without a
window). It keeps the game as `Option<AnyGame>` and [`take()`s it into `play`](chess-trainer/src/controller.rs#L190),
exactly like the TUI. [`bridge.rs`](chess-gui/src/bridge.rs) only copies the controller's state into Slint models
and turns clicks into controller calls.

## Attack and defence lessons

The GUI opens on **Learn**: your next lesson, what is due for review, and your progress in **Openings**, **Attack** and **Defence**.

![The Learn page](docs/screenshots/gui-home.png)

There are 9 attack lessons (free pieces, forks, pins, skewers, back-rank mate…) and 8 defence lessons (seeing threats, the
four-move checkmate, pins, checks, saving a draw…). Each explains an idea on the board and then asks you to find the
moves. Tempting mistakes are explained and taken back, and **Hint** shows first the piece, then the move.
- A finished lesson gets a ✓ and comes back for **Review** after 1, 2, 4… 64 days, with its questions only. A mistake or hint
  brings it back the next day.
- **Puzzles on this**, after a lesson, opens puzzles with the same idea.
- Results are in `saves/lessons.txt`. The lessons are a plain text file, [`lessons.txt`](chess-gui/data/lessons.txt), and the
  engine checks every move in them (slow test).

![An attack lesson](docs/screenshots/gui-lesson.png)

## Learn mode

Choose **Openings** in the GUI's menu, or press `L` in the terminal version, to train the openings that players rated under 1000 really meet. Your current
game is kept; **Play** returns to it.
- **Study**: choose an opening and a line, then step through it with **Next** / **Back**. Each of your moves is explained.
- **Practise**: play the moves from memory. A simulated opponent chooses its replies as often as real players do.
  Wrong moves are taken back, and **Hint** first shows the piece and then the move. A line played without
  mistakes or hints counts as learned and gets a ✓; the list shows the count for each opening, e.g. *Italian Game (2/5)*.
- **Due today**: lines come back for review just before you would forget them, mixed from all openings. A learned
  line returns the next day, and each clean review doubles the wait (2, 4, 8… up to 64 days). A mistake or hint brings
  it back the next day. Extra practice before a line is due does not change its date.

![Reviewing the lines that are due today](docs/screenshots/gui-learn.png)

Progress is kept in `saves/training.txt`, in the folder the program is started from. If that file is ever damaged, it is
renamed and reported, never overwritten.

Both versions share these lessons and that file, so a line learned in one is learned in the other. Do not run both at the
same time: the one that saves last would overwrite the other's results.

There are 18 openings (13 for White, 5 for Black) with 80 lines in [`openings.txt`](chess-core/data/openings.txt), a plain
text file that is easy to extend. The frequencies come from two samples (11,222 and 14,476) of rated games between players under 1000 in the
[Lichess open database](https://database.lichess.org) (CC0).

## Puzzles

Choose **Puzzles** in the GUI's menu to train tactics, the skill that wins most games below 1000. Each puzzle starts just after the
opponent's mistake; find the move that punishes it.
- **Your puzzle rating** starts at 600 and follows your results, and new puzzles are picked near it. Only your first
  try at a puzzle counts.
- **Hint** names the idea, then shows the piece, then the move. **Show solution** lets you step through the answer.
- **Missed puzzles come back**: a wrong move, a hint or the solution brings the puzzle back the next day. Each time you
  then solve it, the wait doubles (2, 4, 8 days) until you know it.
- **Themes**: practise everything mixed, or only one theme, e.g. forks.

Results are kept in `saves/puzzles.txt`, in the folder the program is started from. If that file is ever damaged, it is
renamed and reported, never overwritten.

The 4,579 puzzles rated 400–1200 in [`puzzles.txt`](chess-core/data/puzzles.txt) come from the
[Lichess puzzle database](https://database.lichess.org/#puzzles) (CC0), selected by
[`pick-puzzles.sh`](scripts/pick-puzzles.sh).

**Puzzle Rush** (**Rush** in the menu): solve as many puzzles as you can in 3 or 5 minutes. They get harder, and the third
miss ends the run. The best scores are kept, and missed puzzles come back in the normal reviews without costing rating.

![Puzzle Rush](docs/screenshots/gui-rush.png)

## Endgames

Choose **Endgames** to practise the endings every player needs: checkmate with queen or rook, the pawn race, king in front
of the pawn, the opposition, and holding the draw against a pawn (seven drills, four or five positions each).
- **Perfect play**: the computer knows the exact result of every position, so it defends as long as possible, or sets the
  hardest traps if you defend.
- **Slips**: a move that gives the win or draw away is explained and taken back at once.
- **Hints** show the piece, then the move. Results are kept in `saves/endgames.txt`.

![Practising the opposition](docs/screenshots/gui-endgames.png)

[`endgame.rs`](chess-core/src/endgame.rs) works backwards from every checkmate (retrograde analysis) and solves king and
queen, rook or pawn against king in under a second. Its longest wins are the known ones: 10, 16 and 28 moves.

## Play with a coach

On the **Play** screen, choose **Coach** as your opponent. It is the computer opponent with someone looking over your shoulder:
- **Warnings**: if your move loses a piece, allows a mate or misses one, the coach says why *before* the computer answers.
  **Take it back** and look again, or **Play it anyway**. The better move is not given away.
- **Hints**: the first press names the piece, the second the move.
- **Openings**: moves you know from Learn mode are praised with their explanation. The opening's name is always shown.

![The coach stops a queen blunder](docs/screenshots/gui-coach.png)

The names of the openings come from [Lichess](https://github.com/lichess-org/chess-openings) (public domain, CC0).

## Review my games

Choose **Games** in the GUI's menu and open a PGN file, for example one downloaded from chess.com (one game or many).
- **Your opening book**: shows the move where you or your opponent left the openings taught in Learn mode, and what the
  book plays there.
- **Your mistakes**: the built-in engine checks your moves and marks mistakes (`?`) and blunders (`??`). Each one is
  explained in simple words: what your opponent can take, the mate or fork you allowed, or the chance you missed.
- **Every move** gets a comment, including your opponent's; `?!` marks inaccuracies. **Accuracy** for both sides is the
  average over all moves outside the book, with the [formula Lichess publishes](https://lichess.org/page/accuracy) for one move.
- **Practise** turns them into puzzles: find a better move than in the game (every good move counts). They return
  after 1, 2, 4 and 8 days, under **Puzzles → My mistakes** and mixed with the other reviews.

![Reviewing a mistake in one of my games](docs/screenshots/gui-games.png)

Nothing is sent anywhere: the program has no network code. The puzzles are kept in `saves/my-mistakes.txt`, without
player names. The engine looks five half-moves ahead, so it finds lost pieces and short mates, not deep plans: it
recognises about 80% of the mistakes that start the Lichess puzzles, and hardly ever flags a good move.

**Stronger with Stockfish** (optional): download [Stockfish](https://stockfishchess.org/download/) (free, not included), press
**Engine: built-in** and choose the program; if it is on the `PATH`, it is found by itself. It then checks your games
instead of the built-in engine, and brilliant moves are marked `!!`: the best move although it gives up material.
[`uci.rs`](chess-gui/src/uci.rs) runs it as a separate program and falls back to the built-in engine if it does not work.

![Stockfish finds a brilliant move](docs/screenshots/gui-stockfish.png)

**Famous games** shows six classics, from the Opera Game to the Evergreen Game, with remarks on the important moves.

## Progress

**Progress** in the menu shows what you have learned: opening lines, puzzles, endgames and Rush, your puzzle rating over
time, the accuracy of your reviewed games, and twelve achievements. It is all calculated from the files in `saves/`.

![The progress page](docs/screenshots/gui-progress.png)

## Computer opponent

[`chess_core::ai`](chess-core/src/ai.rs) is a classic small engine:
- **evaluation**: material plus piece-square tables written with [`pst!`](chess-core/src/ai/eval.rs#L27), mirrored for Black;
- **negamax with alpha-beta pruning** and **iterative deepening** (depth 1, 2, 3, … with the previous best move searched first);
- **MVV-LVA move ordering** (most valuable victim, least valuable attacker) and a captures-only
  **quiescence search**, so it doesn't stop counting in the middle of an exchange;
- mate scores prefer the fastest mate; the 50-move rule and insufficient material score as draws.

It runs on a **worker thread** ([`ai_worker.rs`](chess-gui/src/ai_worker.rs)) so the window never freezes:

```text
 GUI thread                                     AI thread
 ──────────                                     ─────────
 start(position, depth) ── request channel ──▶  while let Ok(req) = rx.recv() {
   (fresh Arc<AtomicBool> stop flag per request)    search_with(.., &req.stop, |info| publish(info))
 stop() sets that flag ────────────────────────▶    (flag checked every 1024 nodes)
 timer: progress() via try_lock ◀─ Arc<Mutex<SearchInfo>> ─ locked only to copy a finished depth
 ai-finished: try_reply() ◀────── reply channel ── send(reply); notify() → upgrade_in_event_loop
                                                }
```

- The GUI thread **never blocks** on the worker: sending is non-blocking, replies are read with `try_recv`, and
  progress is read with `try_lock` (skipped for one 150 ms tick if the worker is writing at that instant).
- The `Mutex` is **never held during the search**: the worker locks it only to copy in the result of a finished depth.
- Each request has its **own** stop flag, so starting a new search (after Undo, New, …) cancels the old one
  without racing to reset a shared flag. Replies carry a request id and stale ones are ignored.
- Dropping the worker sets the stop flag, closes the request channel (ending the `while let` loop) and joins the thread.

## The phantom-type design

```rust
pub enum WhiteToMove {}            // uninhabited marker types: they exist only at type level
pub enum BlackToMove {}

pub trait Side: sealed::Sealed {   // sealed: no third side can be added outside the crate
    const COLOR: Color;
    type Next: Side;               // WhiteToMove::Next = BlackToMove and vice versa
}

pub struct Game<S: Side> {
    position: Position,            // all fields private
    history: Vec<Move>,
    repetitions: HashMap<u64, u8>,
    _turn: PhantomData<S>,         // zero-sized; only carries the type parameter
}

impl<S: Side> Game<S> {
    pub fn play(self, mv: Move) -> Result<Played<S::Next>, (Self, MoveError)>;
}
```

- **`play` takes `self` by value.** After White moves, the `Game<WhiteToMove>` value is gone, and what
  you get back is a `Game<BlackToMove>`. Using the old value again is a compile error (`E0382`).
- **Illegal moves lose nothing.** On error the unchanged game is handed back together with the reason:
  `Err((game, MoveError::LeavesKingInCheck(mv)))`.
- **The typestate can't be bypassed.** The fields are private, the position is only reachable as `&Position`,
  and the only constructors are `Game::new()` (White to move), loading a FEN, and `play`.
- **`AnyGame` is the runtime boundary.** A UI doesn't know at compile time whose turn it is, so it stores
  `AnyGame { White(Game<WhiteToMove>), Black(Game<BlackToMove>), Over(FinishedGame) }`.
  The engine underneath is still typestate-checked: `AnyGame::play` just dispatches to `Game::play`.
  The TUI keeps it in an `Option<AnyGame>` and uses `take()` to move it into `play`.

Four doc tests prove that wrong code is rejected. Run them with `cargo test -p chess-core --doc`:

| Snippet | Fails with |
|---|---|
| `game.play(e4); game.play(d4);` (same side moves twice) | `E0382` use of moved value |
| passing `Game::new()` to a function expecting `Game<BlackToMove>` | `E0308` mismatched types |
| reading `game.position` directly | `E0616` private field |
| `impl Side for MyOwnSide` | `E0277` trait `Sealed` not implemented |

> Stable `rustdoc` checks that each snippet fails to compile, but not the exact error code (only nightly
> checks codes). Each snippet was also compiled on its own to confirm it fails with exactly the code listed.

## Techniques used

| Technique | Where |
|---|---|
| **Phantom type parameters** | [`Game<S>` with `PhantomData<S>`](chess-core/src/game.rs#L86), [sealed `Side` trait](chess-core/src/game.rs#L40), [`play` consumes `self`](chess-core/src/game.rs#L215), [`compile_fail` proof](chess-core/src/game.rs#L195), [`AnyGame` boundary](chess-core/src/game/any_game.rs#L19) |
| **TryFrom / TryInto** | [`Square: TryFrom<&str>`](chess-core/src/square.rs#L81) (`"e4"`), [`Square: TryFrom<u8>`](chess-core/src/square.rs#L106), [`Move: TryFrom<&str>`](chess-core/src/mv.rs#L52) (`"e7e8q"`), [`PieceKind: TryFrom<char>`](chess-core/src/piece.rs#L67), [`Piece: TryFrom<char>`](chess-core/src/piece.rs#L143), [`Position: TryFrom<&str>`](chess-core/src/fen.rs#L28) (FEN), [`text.try_into()?` in the TUI](chess-tui/src/prompt.rs#L69) |
| **Error handling** | Hand-written [`ParseError`](chess-core/src/error.rs#L10), [`FenError`](chess-core/src/error.rs#L35), [`MoveError`](chess-core/src/error.rs#L84) with `Display` + `std::error::Error`; [`From<ParseError> for FenError`](chess-core/src/error.rs#L72) so [`Piece::try_from(c)?`](chess-core/src/fen.rs#L140) works inside FEN parsing; the TUI's [`AppError`](chess-tui/src/error.rs#L9) wraps `io::Error` + all engine errors via [`From`](chess-tui/src/error.rs#L55); [`run_command`](chess-tui/src/prompt.rs#L63) uses `?` throughout; the GUI's [`SaveError`](chess-trainer/src/save.rs#L14) does the same with [`From<io::Error>`](chess-trainer/src/save.rs#L37) |
| **Closures / higher-order functions** | Legal moves = [pseudo-legal moves filtered by a closure](chess-core/src/movegen.rs#L107); [iterator pipeline for knight/king moves](chess-core/src/movegen.rs#L179); [promotion-expanding closure](chess-core/src/movegen.rs#L213); key bindings are a [table of boxed closures](chess-tui/src/input.rs#L14) built by the HOF [`move_cursor` that returns a closure](chess-tui/src/input.rs#L44); the help screen is [generated from that table](chess-tui/src/ui.rs#L332); the app's [`update` takes a closure](chess-tui/src/app.rs#L140) to move the game in and out of `Option`; the AI's [`search_with`](chess-core/src/ai.rs#L67) takes a progress callback; [MVV-LVA ordering](chess-core/src/ai.rs#L253) sorts by a closure key; the GUI wraps controller methods into Slint callbacks with the HOFs [`action`](chess-gui/src/bridge.rs#L287) and [`with_name`](chess-gui/src/bridge.rs#L297) |
| **`macro_rules!`** (Assignment 2) | [`sq!(e4)`](chess-core/src/macros.rs#L24): a `Square` literal checked at compile time ([`sq!(z9)` fails to build](chess-core/src/macros.rs#L20)), built on the [`const fn` parser](chess-core/src/square.rs#L93) and [used in the TUI](chess-tui/src/app.rs#L54); [`perft_tests!`](chess-core/src/macros.rs#L49) generates [one `#[test]` per perft line](chess-core/tests/perft.rs#L15) (with `#[ignore]` passed through); [`pst!`](chess-core/src/macros.rs#L92) writes 8×8 piece-square tables rank 8 on top, converted by a [`const fn`](chess-core/src/macros.rs#L101) and [used for the AI's evaluation](chess-core/src/ai/eval.rs#L27) |
| **`Arc` / shared-state concurrency** (Assignment 2) | The AI worker shares [`Arc<Mutex<SearchInfo>>`](chess-gui/src/ai_worker.rs#L58) (live progress) and an [`Arc<AtomicBool>` stop flag](chess-gui/src/ai_worker.rs#L59) with the GUI thread; the progress is [cloned into the thread](chess-gui/src/ai_worker.rs#L74) and each request gets [its own flag](chess-gui/src/ai_worker.rs#L146); the search [polls the flag](chess-core/src/ai.rs#L121); the GUI reads progress with a [non-blocking `try_lock`](chess-gui/src/ai_worker.rs#L169); the worker [joins on drop](chess-gui/src/ai_worker.rs#L178). A [core test](chess-core/src/ai.rs#L324) stops a search from another thread through an `Arc` |
| **`while let`** (Assignment 2) | The worker's message loop [`while let Ok(req) = request_rx.recv()`](chess-gui/src/ai_worker.rs#L79) runs until the GUI drops its sender; the GUI drains replies with [`while let Some(reply) = self.worker.try_reply()`](chess-gui/src/bridge.rs#L123); the TUI's [undo everything](chess-tui/src/app.rs#L308) |

Not required, but used: `Rc<RefCell<…>>` for the GUI's single-threaded shared state, `mpsc` channels,
`HashMap` for repetition counts, `std::hash` for position keys, `#[must_use]`, `#[expect(lint, reason)]`,
let-chains (edition 2024), and `#![forbid(unsafe_code)]` in the engine.

## Architecture

```
phantom-chess/                Cargo workspace
├── chess-core/               the rules engine (library, no dependencies, no unsafe)
│   ├── src/
│   │   ├── color.rs piece.rs square.rs mv.rs   primitive types + TryFrom parsing
│   │   ├── error.rs                            ParseError, FenError, MoveError
│   │   ├── board.rs position.rs                64-square mailbox board; full game state
│   │   ├── fen.rs                              FEN parsing (strict validation) and printing
│   │   ├── san.rs                              standard notation: Nf3, exd5, O-O
│   │   ├── book.rs                             opening book parser (text in data/openings.txt)
│   │   ├── puzzle.rs                           puzzle parser and themes (text in data/puzzles.txt)
│   │   ├── pgn.rs                              PGN reader for exported games
│   │   ├── opening_names.rs                    names of openings (list in data/opening-names.tsv)
│   │   ├── endgame.rs                          perfect play for K+Q, K+R and K+P against K
│   │   ├── movegen.rs                          attacks, move generation, legality, perft
│   │   ├── outcome.rs                          results; mate/stalemate/draw rules
│   │   ├── macros.rs                           sq!, perft_tests!, pst!
│   │   ├── ai.rs  ai/eval.rs                   alpha-beta search; material + piece-square evaluation
│   │   ├── game.rs  game/any_game.rs           phantom-type layer + runtime wrapper
│   └── tests/                                  fen, perft, rules, typestate, book, puzzles
├── chess-trainer/            shared by both front-ends, draws nothing (unit-tested)
│   └── src/  controller.rs          a board that takes clicks
│             trainer.rs             Learn mode
│             trainer/review.rs      which lines are learned, due, and asked next
│             line_log.rs            opening results and reviews, saves/training.txt
│             progress_file.rs       safe saving for all results; damaged files are kept
│             save.rs                saves/<name>.fen + SaveError
├── chess-tui/                terminal front-end (Ratatui)
│   └── src/  main.rs app.rs prompt.rs input.rs learn.rs ui.rs ui/lesson.rs save.rs error.rs
└── chess-gui/                graphical front-end (Slint, Assignment 2)
    ├── ui/board.slint        the window: menu, board, promotion chooser
    ├── ui/boards.slint       the 3D and 2D boards
    ├── ui/pieces.slint       the piece sets
    ├── ui/play.slint learn.slint puzzles.slint rush.slint drills.slint games.slint   one card per screen
    ├── ui/home.slint lessons.slint   the Learn page; attack and defence lessons
    ├── data/lessons.txt     the lessons
    ├── ui/stats.slint       the progress page with its charts
    ├── data/famous-games.pgn   six classics with remarks
    ├── ui/widgets.slint     buttons, cards, speech bubble, move table
    ├── ui/images/            3D pieces and board (MIT, see LICENSE.txt there); flat/ has our own 2D sets
    └── src/  main.rs
              bridge.rs       Slint callbacks; talks to the AI worker
              bridge/view.rs  copies the state into Slint models
              bots.rs         the six computer opponents
              rush.rs         Puzzle Rush (rush_log.rs: saves/rush.txt)
              drills.rs       endgame drills (drills/list.rs: positions, drills/perfect.rs: moves,
                              drill_log.rs: saves/endgames.txt)
              overview.rs     progress page and achievements
              game_log.rs     accuracy per reviewed game, saves/games.txt
              settings.rs     board, colour, pieces, sound, engine; saves/settings.txt
              uci.rs          runs Stockfish, if the player has it
              sounds.rs       generated sounds and their thread (rodio)
              bridge/{rush,drills,overview,settings}.rs their callbacks
              lessons.rs      attack and defence lessons, no Slint (lessons/text.rs reads lessons.txt)
              bridge/{home,lessons}.rs callbacks of the Learn page and the lessons
              bridge/learn.rs Learn mode panel callbacks
              puzzles.rs      puzzle trainer state, no Slint (unit-tested)
              puzzles/pick.rs which puzzle comes next
              puzzle_log.rs   puzzle rating, reviews, saves/puzzles.txt
              puzzles/own.rs  puzzles from my own games inside the trainer
              own_puzzles.rs  those puzzles, saves/my-mistakes.txt
              games.rs        game review state, no Slint (unit-tested)
              games/          analysis.rs (finds mistakes), explain.rs (why, in words),
                              left_book.rs (where the opening book ends), words.rs (messages),
                              rating.rs (labels, comments, accuracy), famous.rs
              bridge/games.rs game review callbacks, file dialog (rfd), engine thread
              coach.rs        warnings, hints and praise during a game, no Slint (unit-tested)
              bridge/coach.rs the coach's buttons and engine thread
              bridge/puzzles.rs puzzle panel callbacks
              ai_worker.rs    AI thread: channels, Arc<AtomicBool>, Arc<Mutex<SearchInfo>>
```

There are three layers:
1. **`Position`**: the untyped engine (board, side to move, castling rights, en passant, clocks).
   Its public `make_move` checks the move and returns `Result<(), MoveError>`, so a `Position` can never be
   put into an illegal state from outside. The fast unchecked version is crate-private.
2. **`Game<S>`**: a thin typestate wrapper over `Position` that adds history and repetition counting.
   It contains no rules logic of its own.
3. **`AnyGame`**: the runtime enum the UI stores.

Legality uses a simple, verifiable strategy: generate pseudo-legal moves, play each on a copy, and
discard those that leave the mover's king attacked. Castling additionally checks that the king's start,
transit and destination squares are safe.

## Rules implemented

Everything in standard chess:
- all piece moves and captures
- castling: both sides, never out of, through or into check; rights are lost on king or rook moves and on rook captures
- en passant, including the rare case where it would expose the king along the rank
- promotion to queen, rook, bishop or knight
- check, checkmate and stalemate
- draws by the 50-move rule, threefold repetition and insufficient material
  (K v K, K+B v K, K+N v K, and K+B v K+B with same-coloured bishops); repetition only counts an
  en-passant square when an en-passant capture is actually possible
- resignation and draw by agreement as UI actions

FEN loading is strict and rejects impossible positions with a precise error:
- a missing or extra king
- a pawn on the first or last rank
- castling rights without the king and rook on their start squares
- an en-passant square with no pawn that just moved two squares
- the side *not* to move being in check

## Testing

```bash
cargo test --workspace                                # all fast tests (unit, integration, doc)
cargo test -p chess-core --release -- --ignored       # slow tests: depth-4 perft, opening book check
cargo test -p chess-gui --release -- --ignored        # slow tests: known mistakes, order of the bots, Stockfish if installed
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
```

- **Perft** counts every legal move sequence to a fixed depth and compares the totals with
  published values. All of these match:

  | Position | Depth 1 | Depth 2 | Depth 3 | Depth 4 |
  |---|---|---|---|---|
  | Start position | 20 | 400 | 8,902 | 197,281 |
  | "Kiwipete" | 48 | 2,039 | 97,862 | 4,085,603 |
  | Position 3 | 14 | 191 | 2,812 | 43,238 |
  | Position 4 | 6 | 264 | 9,467 | 422,333 |
  | Position 5 | 44 | 1,486 | 62,379 | 2,103,487 |
  | Position 6 | 46 | 2,079 | 89,890 | not tested |

- **Rule scenarios** ([`tests/rules.rs`](chess-core/tests/rules.rs)) cover castling through, into and out of
  check, en passant, all four promotions, fool's mate, stalemate, and every `MoveError` reason.
- **Typestate** ([`tests/typestate.rs`](chess-core/tests/typestate.rs)) plays fool's mate through
  `Game<WhiteToMove>` → `Game<BlackToMove>` → … → `BlackWins(Checkmate)`, and tests each draw rule.
- **FEN** ([`tests/fen.rs`](chess-core/tests/fen.rs)) round-trips valid positions and checks that every kind of
  malformed FEN produces the right error variant.
- **TUI** unit tests drive the app through its key table and render frames with Ratatui's `TestBackend`
  at several terminal sizes.
- **AI** ([`ai.rs`](chess-core/src/ai.rs), [`ai/eval.rs`](chess-core/src/ai/eval.rs)): finds mate in one for both
  colours, takes a free queen, doesn't hang its queen, has no move when checkmated, returns a legal move
  within 500 ms of being stopped from another thread (and even when stopped before it starts), reports
  depths 1, 2, 3 to its callback, orders captures by MVV-LVA; the evaluation is symmetric between colours.
- **AI worker** ([`ai_worker.rs`](chess-gui/src/ai_worker.rs)): replies carry the right request id, `try_reply`
  doesn't block, `stop` ends a deep search, a new request supersedes the old one, progress is published,
  the notify callback fires, and dropping the worker mid-search joins promptly.
- **GUI controller** ([`controller_tests.rs`](chess-trainer/src/controller_tests.rs)): click-to-move, illegal
  clicks, promotion and cancel, fool's mate with the king highlighted, undo (two plies against the computer),
  flipping, move-list numbering, save/load, and ignoring a stale computer move.
- **Opening book** ([`tests/book.rs`](chess-core/tests/book.rs)): every line is legal, every move to learn is
  explained, there is one answer per position, and the engine finds no blunders among the taught moves.
- **Learn mode** ([`trainer_tests.rs`](chess-trainer/src/trainer_tests.rs), [`line_log_tests.rs`](chess-trainer/src/line_log_tests.rs)):
  every line can be practised to the end; wrong moves, illegal moves, hints and the opponent's choice of lines; review
  dates, mixed reviews, progress after reopening, and damaged or cut-off files.
- **Lessons** ([`text_tests.rs`](chess-gui/src/lessons/text_tests.rs), [`lessons_tests.rs`](chess-gui/src/lessons_tests.rs)): every
  lesson can be finished, wrong moves are taken back, reviews ask only the questions, and (slow test) the engine agrees with the moves.
- **Puzzles** ([`tests/puzzles.rs`](chess-core/tests/puzzles.rs), [`puzzles_tests.rs`](chess-gui/src/puzzles_tests.rs),
  [`puzzle_log_tests.rs`](chess-gui/src/puzzle_log_tests.rs)): every solution is legal and every mate is mate; hints, promotion,
  other checkmates, reviews and filters; a cut-off or damaged results file is always noticed and kept.
- **PGN** ([`tests/pgn.rs`](chess-core/tests/pgn.rs)): chess.com exports, comments, variations, loose notation, bad games
  among good ones, and text cut off at every position.
- **Game review** ([`games_tests.rs`](chess-gui/src/games_tests.rs), [`own_puzzles_tests.rs`](chess-gui/src/own_puzzles_tests.rs)):
  each kind of explanation, book departures, whose mistakes count, bad files, and (slow test) how many known mistakes
  the engine recognises.
- **Coach** ([`coach_tests.rs`](chess-gui/src/coach_tests.rs)): with the real engine: warnings hold the computer back, taking
  back, missed mates that are not given away, stalemate, hints.
- **Endgames** ([`endgame.rs`](chess-core/src/endgame.rs), [`drills_tests.rs`](chess-gui/src/drills_tests.rs)): the table agrees
  with the move generator on a large sample of positions; every drill can be finished without a slip.
- **Rush, ratings, progress, bots, sounds, settings**: the clock and the third miss, the accuracy formula, the charts, damaged
  files, and (slow test) that each bot except the strongest scores more than half against the one below it.
- **Macros**: `sq!` matches runtime parsing on all 64 squares; `pst!` puts rank 8 at the top.

## Credits

The 3D pieces and wooden board are from [Staunton-Pieces](https://github.com/clarkerubber/Staunton-Pieces) by
clarkerubber ([MIT licence](chess-gui/ui/images/LICENSE.txt)). The flat 2D pieces were drawn for this
project ([`draw-pieces.sh`](scripts/draw-pieces.sh)). Puzzles and opening statistics are from
[Lichess](https://database.lichess.org) (CC0).

## Roadmap

- **Assignment 1**: the engine plus the terminal UI.
- **Assignment 2**:
  - ✅ `macro_rules!` macros: `sq!(e4)` square literals, generated perft tests, piece-square tables
  - ✅ an alpha-beta AI opponent on a worker thread (`Arc<AtomicBool>` stop flag, `Arc<Mutex<…>>` progress, `while let` message loop)
  - ✅ a Slint GUI
- **Personal trainer** (now): Learn mode with spaced repetition, the puzzle trainer, the review of my own games, the
  coach, endgame drills, Puzzle Rush, bots and a progress page are done. For what is left, see [PLAN.md](PLAN.md).
