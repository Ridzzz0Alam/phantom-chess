//! Talks to a chess engine installed by the player, such as Stockfish. It runs as a
//! separate program and speaks the UCI protocol: lines of text both ways.
//!
//! Used on the engine thread only. A second thread reads the program's output, so
//! waiting for an answer can be interrupted.

use chess_core::ai::{MATE, SearchInfo};
use chess_core::{Move, Position};
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

/// How far the engine looks ahead, and how long at most (milliseconds).
const GO: &str = "go depth 16 movetime 1500";
/// An engine silent for this long has a problem.
const PATIENCE: Duration = Duration::from_secs(15);

/// A running engine. Dropping it ends the program.
pub struct Uci {
    program: Child,
    input: ChildStdin,
    output: Receiver<String>,
}

/// Stockfish, if it is in one of the folders the system searches for programs.
pub fn installed_stockfish() -> Option<PathBuf> {
    let name = format!("stockfish{}", std::env::consts::EXE_SUFFIX);
    std::env::split_paths(&std::env::var_os("PATH")?)
        .filter(|folder| folder.is_absolute())
        .map(|folder| folder.join(&name))
        .find(|path| path.is_file())
}

impl Uci {
    /// Starts the program and waits until it is ready.
    pub fn start(path: &Path, stop: &AtomicBool) -> io::Result<Uci> {
        let mut command = Command::new(path);
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        let mut program = command.spawn()?;
        let (Some(input), Some(output)) = (program.stdin.take(), program.stdout.take()) else {
            return Err(io::Error::other("no connection to the engine"));
        };
        let (lines, receiver) = mpsc::channel();
        // Ends when the program closes its output or the `Uci` is dropped.
        thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                if lines.send(line).is_err() {
                    break;
                }
            }
        });
        let mut engine = Uci {
            program,
            input,
            output: receiver,
        };
        engine.send("uci")?;
        engine.wait_for("uciok", stop, false, |_| {})?;
        engine.send("isready")?;
        engine.wait_for("readyok", stop, false, |_| {})?;
        Ok(engine)
    }

    /// Searches a position. Setting `stop` ends the search with the best move so far.
    pub fn search(&mut self, position: &Position, stop: &AtomicBool) -> io::Result<SearchInfo> {
        let legal = position.legal_moves();
        if legal.is_empty() {
            return Ok(SearchInfo::default());
        }
        self.send(&format!("position fen {}", position.to_fen()))?;
        self.send(GO)?;
        let mut info = SearchInfo::default();
        let last = self.wait_for("bestmove", stop, true, |line| read_info(line, &mut info))?;
        let mv = last.split_whitespace().nth(1);
        info.best_move = mv.and_then(|mv| Move::try_from(mv).ok());
        if info.best_move.is_some_and(|mv| legal.contains(&mv)) {
            Ok(info)
        } else {
            Err(io::Error::other(format!("strange answer: {last}")))
        }
    }

    fn send(&mut self, line: &str) -> io::Result<()> {
        writeln!(self.input, "{line}")?;
        self.input.flush()
    }

    /// Reads up to the line that starts with `word`, passing the others to `each`.
    /// When stopped, a running search is asked to finish; otherwise waiting ends.
    fn wait_for(
        &mut self,
        word: &str,
        stop: &AtomicBool,
        searching: bool,
        mut each: impl FnMut(&str),
    ) -> io::Result<String> {
        let start = Instant::now();
        let mut told = false;
        loop {
            match self.output.recv_timeout(Duration::from_millis(20)) {
                Ok(line) if line.split_whitespace().next() == Some(word) => return Ok(line),
                Ok(line) => each(&line),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(io::Error::other("the engine has ended"));
                }
            }
            if stop.load(Ordering::Relaxed) && !told {
                if !searching {
                    return Err(io::Error::other("stopped"));
                }
                self.send("stop")?;
                told = true;
            }
            if start.elapsed() > PATIENCE {
                return Err(io::Error::other("the engine does not answer"));
            }
        }
    }
}

impl Drop for Uci {
    fn drop(&mut self) {
        let _ = self.send("quit");
        let _ = self.program.kill();
        let _ = self.program.wait();
    }
}

/// Reads a line such as `info depth 12 score cp 35 nodes 4000 pv e2e4`.
fn read_info(line: &str, info: &mut SearchInfo) {
    let words: Vec<&str> = line.split_whitespace().collect();
    if words.first() != Some(&"info")
        || words.contains(&"lowerbound")
        || words.contains(&"upperbound")
    {
        return;
    }
    let after = |name: &str, n: usize| {
        let at = words.iter().position(|w| *w == name)?;
        words.get(at + n).copied()
    };
    let number = after("score", 2).and_then(|n| n.parse::<i32>().ok());
    let score = match (after("score", 1), number) {
        (Some("cp"), Some(n)) => n.clamp(-9_000, 9_000),
        // Full moves until mate; our own engine counts half-moves.
        (Some("mate"), Some(n)) if n > 0 => MATE - (2 * n.min(500) - 1),
        (Some("mate"), Some(n)) => -(MATE - 2 * n.max(-500).abs()),
        _ => return,
    };
    info.score = score;
    info.depth = after("depth", 1).and_then(|d| d.parse().ok()).unwrap_or(0);
    info.nodes = after("nodes", 1).and_then(|n| n.parse().ok()).unwrap_or(0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scores_are_read_in_our_own_units() {
        let read = |line| {
            let mut info = SearchInfo::default();
            read_info(line, &mut info);
            (info.score, info.depth)
        };
        assert_eq!(
            read("info depth 9 seldepth 12 score cp -35 nodes 7 pv e2e4"),
            (-35, 9)
        );
        assert_eq!(read("info depth 5 score mate 1 nodes 7"), (MATE - 1, 5));
        assert_eq!(read("info depth 5 score mate -2 nodes 7"), (4 - MATE, 5));
        assert_eq!(read("info depth 5 score cp 90 lowerbound nodes 7"), (0, 0));
        assert_eq!(read("info string score cp"), (0, 0));
    }

    #[test]
    fn a_program_that_is_missing_or_no_engine_is_an_error() {
        let stop = AtomicBool::new(false);
        assert!(Uci::start(Path::new("no-such-engine"), &stop).is_err());
        // Any program that ends without a word about UCI.
        let shell = if cfg!(windows) { "hostname" } else { "true" };
        assert!(Uci::start(Path::new(shell), &stop).is_err());
    }

    /// Set `STOCKFISH` to the program's path if it is not on the PATH.
    #[test]
    #[ignore = "needs Stockfish, skipped without it"]
    fn stockfish_finds_mate_and_stops_when_told() {
        let path = std::env::var_os("STOCKFISH").map(PathBuf::from);
        let Some(path) = path.or_else(installed_stockfish) else {
            return println!("skipped: Stockfish is not installed");
        };
        let stop = AtomicBool::new(false);
        let mut engine = Uci::start(&path, &stop).unwrap();
        let mate = Position::try_from("6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1").unwrap();
        let info = engine.search(&mate, &stop).unwrap();
        assert_eq!(info.best_move.unwrap().to_string(), "a1a8");
        assert_eq!(info.score, MATE - 1);
        let mated = Position::try_from("R5k1/5ppp/8/8/8/8/8/6K1 b - - 0 1").unwrap();
        assert_eq!(engine.search(&mated, &stop).unwrap().best_move, None);
        stop.store(true, Ordering::Relaxed);
        let asked = Instant::now();
        assert!(
            engine
                .search(&Position::startpos(), &stop)
                .unwrap()
                .best_move
                .is_some()
        );
        assert!(asked.elapsed() < Duration::from_secs(1));
    }
}
