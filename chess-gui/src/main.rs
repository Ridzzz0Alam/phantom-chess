//! Graphical chess front-end (Slint). Run with `cargo run -p chess-gui`.

// No console window behind the GUI in release builds on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ai_worker;
mod bridge;
mod coach;
mod controller;
mod games;
mod line_log;
mod own_puzzles;
mod progress_file;
mod puzzle_log;
mod puzzles;
mod save;
mod trainer;

fn main() -> Result<(), slint::PlatformError> {
    bridge::run()
}
