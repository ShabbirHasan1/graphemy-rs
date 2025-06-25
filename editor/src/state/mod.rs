pub mod edit_state;
use std::path::PathBuf;

use edit_state::*;

use crate::{
    file_handle::FileHandle, menu_bar::MenuCommand, session::SessionState,
    windows::save_load::SaveLoadState,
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
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                        ui.heading("no file open");
                        if ui.button("New").clicked() {
                            save_load.create(&self);
                        }
                        if ui.button("Open").clicked() {
                            save_load.load(&self, Some(session.recent_path().into()), ctx);
                        }
                        if ui.button("Exit").clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close)
                        }
                    });
                });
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
