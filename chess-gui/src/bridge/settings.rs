//! Board colours, piece set, 3D board and sound: applied at the start, saved when changed.

use super::{Look, MainWindow, Shared, State, since_1970};
use crate::save::SAVE_DIR;
use crate::settings::{BOARDS, PIECES, SettingsFile};
use slint::ComponentHandle;
use std::path::Path;
use std::rc::Rc;

/// Reads the settings and applies them. A damaged file only means default settings.
pub(super) fn load(ui: &MainWindow) -> SettingsFile {
    let path = Path::new(SAVE_DIR).join("settings.txt");
    let (file, _) = SettingsFile::open(path, since_1970().as_secs());
    show(ui, &file);
    file
}

fn show(ui: &MainWindow, file: &SettingsFile) {
    let look = ui.global::<Look>();
    look.set_board(i32::try_from(file.log.board).unwrap_or(0));
    look.set_pieces(i32::try_from(file.log.pieces).unwrap_or(0));
    look.set_sound(file.log.sound);
    ui.set_board_3d(file.log.board_3d);
}

/// Connects the switches in the menu.
pub(super) fn connect(ui: &MainWindow, state: &Shared) {
    let look = ui.global::<Look>();
    look.on_next_board(switch(ui, state, |st| {
        let settings = &mut st.settings.log;
        settings.board = (settings.board + 1) % BOARDS;
        settings.board_3d = false; // the colours are for the flat board
    }));
    look.on_next_pieces(switch(ui, state, |st| {
        st.settings.log.pieces = (st.settings.log.pieces + 1) % PIECES;
    }));
    look.on_toggle_3d(switch(ui, state, |st| {
        st.settings.log.board_3d = !st.settings.log.board_3d;
    }));
    look.on_toggle_sound(switch(ui, state, |st| {
        st.settings.log.sound = !st.settings.log.sound;
    }));
}

fn switch(ui: &MainWindow, state: &Shared, act: fn(&mut State)) -> impl Fn() + 'static {
    let (weak, state) = (ui.as_weak(), Rc::clone(state));
    move || {
        if let (Some(ui), Ok(mut st)) = (weak.upgrade(), state.try_borrow_mut()) {
            act(&mut st);
            // If it cannot be saved, the choice still holds until the app is closed.
            let _ = st.settings.save();
            show(&ui, &st.settings);
        }
    }
}
