//! Graphical chess front-end (Slint). Run with `cargo run -p chess-gui`.

// No console window behind the GUI in release builds on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ai_worker;
mod bots;
mod bridge;
mod coach;
mod controller;
mod drill_log;
mod drills;
mod game_log;
mod games;
mod line_log;
mod overview;
mod own_puzzles;
mod progress_file;
mod puzzle_log;
mod puzzles;
mod rush;
mod rush_log;
mod save;
mod settings;
mod sounds;
mod trainer;

fn main() -> Result<(), slint::PlatformError> {
    bridge::run()
}
