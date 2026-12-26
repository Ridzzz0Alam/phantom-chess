//! What the graphical and the terminal front-end share: a board that takes clicks,
//! Learn mode with its reviews, and progress files. Nothing here draws anything.

#![forbid(unsafe_code)]

pub mod controller;
pub mod line_log;
pub mod progress_file;
pub mod save;
pub mod trainer;
