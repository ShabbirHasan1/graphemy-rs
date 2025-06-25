pub mod edit_state;
mod splash_screen;

use std::path::PathBuf;

use edit_state::*;

use crate::{
    file_handle::FileHandle, menu_bar::MenuCommand, session::SessionState,
    state::splash_screen::show_splash_screen, windows::save_load::SaveLoadState,
};

pub enum EditorState {
    NoFile,
    Editing(EditState),
}

impl EditorState {
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        menu_cmd: Option<MenuCommand>,
        save_load: &mut SaveLoadState,
        session: &mut SessionState,
    ) {
        match self {
            Self::NoFile => {
                show_splash_screen(self, save_load, session, ctx);
            }
            Self::Editing(state) => state.show(ctx, menu_cmd),
        }
    }

    pub fn typeset_inputs(&self) -> Vec<(usize, String)> {
        match self {
            Self::Editing(edit_state) => edit_state.typeset_inputs(),
            _ => Vec::new(),
        }
    }

    pub fn charts(&self) -> Vec<(usize, String)> {
        match self {
            Self::Editing(edit_state) => edit_state.charts(),
            _ => Vec::new(),
        }
    }

    pub fn modified_windows(&self) -> bool {
        match self {
            Self::Editing(edit_state) => edit_state.modified_windows(),
            _ => false,
        }
    }

    pub fn is_edit(&self) -> bool {
        matches!(self, Self::Editing(_))
    }

    pub fn modified(&self) -> bool {
        match self {
            Self::Editing(edit_state) => edit_state.modified(),
            _ => false,
        }
    }

    pub fn savefile(&self) -> Option<&FileHandle> {
        match self {
            Self::Editing(edit_state) => Some(edit_state.handle()),
            _ => None,
        }
    }

    pub fn file_name(&self) -> Option<PathBuf> {
        match self {
            Self::Editing(edit_state) => edit_state.file_name_mut().clone(),
            _ => None,
        }
    }

    pub fn set_file_name(&mut self, filename: PathBuf) {
        match self {
            Self::Editing(edit_state) => *edit_state.file_name_mut() = Some(filename),
            _ => {}
        }
    }

    pub fn store_layout(&mut self) {
        match self {
            Self::Editing(edit_state) => edit_state.store_layout(),
            _ => {}
        }
    }
}
