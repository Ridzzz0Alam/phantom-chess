//! Graphical chess front-end (Slint). Run with `cargo run -p chess-gui`.

// No console window behind the GUI in release builds on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ai_worker;
mod bots;
mod bridge;
mod coach;
mod drill_log;
mod drills;
mod game_log;
mod games;
mod lessons;
mod overview;
mod own_puzzles;
mod puzzle_log;
mod puzzles;
mod rush;
mod rush_log;
mod settings;
mod sounds;
mod uci;

// Shared with the terminal version; the modules here use them as `crate::controller` etc.
use chess_trainer::{controller, line_log, progress_file, save, trainer};

fn main() -> Result<(), slint::PlatformError> {
    bridge::run()
}
