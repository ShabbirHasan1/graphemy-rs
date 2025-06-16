use std::{cell::RefCell, path::PathBuf, rc::Rc};

use graphemy::save::{LoadError, SaveFile};

use crate::{
    session::SessionState,
    util::{self, modal_body, modal_buttons, GmyWidgets},
};

use super::{parser_editor, settings_window, typeset_editor};

/// The possible states of the save/load dialogs
pub enum SaveLoadState {
    /// No active or pending action
    Idle,
    /// Creating a new file
    New,
    /// A currently open file needs to be closed for the given [NextAction] to happen but is not saved
    SaveOnClose(NextAction),
    /// Saving the currently open file
    Save,
    /// Saving the currently open file under a new name
    SaveAs(egui_file::FileDialog, Option<NextAction>),
    /// Loading a new file
    Load(egui_file::FileDialog),
    /// Loading a file from a preset path, used for recent files links
    LoadFrom(PathBuf),
    /// Displaying an error dialog notifying the user that the file could not be loaded
    LoadFailed(LoadError),
}

/// Used to encode what action triggered a save before closing a file
#[derive(Debug, Clone)]
pub enum NextAction {
    New,
    Load,
    LoadFrom(PathBuf),
    Exit,
    Close,
}

impl Default for SaveLoadState {
    fn default() -> Self {
        Self::Idle
    }
}

impl SaveLoadState {
    /// Shows any dialogs relating to saving and loading files
    pub fn show(
        &mut self,
        cur_file: &mut Option<Rc<RefCell<SaveFile>>>,
        cur_filename: &mut Option<std::path::PathBuf>,
        typesetter: &mut typeset_editor::Typesetter,
        parser_editor: &mut parser_editor::ParserEditor,
        settings_window: &mut settings_window::SettingsWindow,
        modified: &mut bool,
        session: &mut SessionState,
        ctx: &egui::Context,
    ) {
        match self {
            Self::Idle => {}
            Self::New => {
                *modified = false;
                *cur_file = Some(Rc::new(RefCell::new(SaveFile::default())));
                *cur_filename = None;
                typesetter.clear();
                parser_editor.clear();
                settings_window.close();
                *self = Self::Idle;
            }
            Self::SaveOnClose(next) => {
                let next = next.clone(); // copy next action to get around borrow checker issues
                egui::Modal::new(egui::Id::new("confirm_close_modal")).show(ctx, |ui| {
                    ui.set_max_width(400.0);
                    modal_body(
                        ui,
                        Some(util::ModalIcon::Warn),
                        "There are unsaved changes in this project, save before closing?",
                    );
                    modal_buttons(ui, |ui| {
                        if ui.button("Save").clicked() {
                            match (&cur_file, &cur_filename) {
                                (Some(savefile), Some(filename)) => {
                                    let _ = savefile.borrow().save(filename);
                                    session.access_file(filename);
                                    self.go_next(
                                        Some(next.clone()),
                                        ctx,
                                        cur_file,
                                        cur_filename,
                                        typesetter,
                                        parser_editor,
                                        settings_window,
                                    );
                                }
                                (Some(_), None) => {
                                    let mut dialog = egui_file::FileDialog::save_file(Some(
                                        session.recent_path().into(),
                                    ))
                                    .apply_settings();
                                    dialog.open();
                                    *self = Self::SaveAs(dialog, Some(next.clone()));
                                }
                                _ => {
                                    *self = Self::Idle;
                                }
                            }
                        }
                        if ui.highlight_button("Cancel").clicked() {
                            *self = Self::Idle;
                        }
                        if ui.alert_button("Discard").clicked() {
                            self.go_next(
                                Some(next.clone()),
                                ctx,
                                cur_file,
                                cur_filename,
                                typesetter,
                                parser_editor,
                                settings_window,
                            );
                        }
                    });
                });
            }
            Self::Save => {
                if let Some(filename) = cur_filename {
                    let _ = cur_file
                        .as_ref()
                        .unwrap()
                        .borrow()
                        .save(&filename.to_path_buf());
                    session.access_file(filename);
                    *modified = false;
                    *self = Self::Idle;
                } else {
                    let mut dialog = egui_file::FileDialog::save_file(None).apply_settings();
                    dialog.open();
                    *self = Self::SaveAs(dialog, None);
                }
            }
            Self::SaveAs(dialog, next) => {
                util::blackout(ctx);
                if dialog.show(ctx).selected() {
                    if let Some(filename) = dialog.path() {
                        let mut filename = filename.to_path_buf();
                        filename.set_extension("gmy");
                        *cur_filename = Some(filename.clone());
                        let _ = cur_file.as_ref().unwrap().borrow().save(&filename);
                        session.access_file(&filename);
                        *modified = false;
                        let next = next.clone();
                        self.go_next(
                            next,
                            ctx,
                            cur_file,
                            cur_filename,
                            typesetter,
                            parser_editor,
                            settings_window,
                        );
                    } else {
                        *self = Self::Idle;
                    }
                } else if !dialog.visible() {
                    *self = Self::Idle;
                }
            }
            Self::Load(dialog) => {
                util::blackout(ctx);
                if dialog.show(ctx).selected() {
                    if let Some(filename) = dialog.path() {
                        let filename_buf = filename.to_path_buf();
                        match SaveFile::load(&filename_buf) {
                            Ok(mut savefile) => {
                                savefile.characters.repair();
                                typesetter.clear();
                                parser_editor.clear();
                                settings_window.close();
                                *cur_file = Some(Rc::new(RefCell::new(savefile)));
                                *modified = false;
                                session.access_file(&filename_buf);
                                *cur_filename = Some(filename_buf);
                                *self = Self::Idle;
                            }
                            Err(e) => *self = Self::LoadFailed(e),
                        }
                    }
                } else if !dialog.visible() {
                    *self = Self::Idle;
                }
            }
            Self::LoadFrom(filename) => {
                let filename_buf = filename.to_path_buf();
                match SaveFile::load(&filename_buf) {
                    Ok(mut savefile) => {
                        savefile.characters.repair();
                        typesetter.clear();
                        parser_editor.clear();
                        settings_window.close();
                        *cur_file = Some(Rc::new(RefCell::new(savefile)));
                        *modified = false;
                        session.access_file(&filename_buf);
                        *cur_filename = Some(filename_buf);
                        *self = Self::Idle;
                    }
                    Err(e) => *self = Self::LoadFailed(e),
                }
            }
            Self::LoadFailed(err) => {
                let mut close = false;
                egui::Modal::new(egui::Id::new("load_error")).show(ctx, |ui| {
                    ui.set_max_width(400.0);
                    modal_body(
                        ui,
                        Some(util::ModalIcon::Error),
                        format!("File could not be opened:\n\n{err}"),
                    );
                    modal_buttons(ui, |ui| {
                        close = ui.button("OK").clicked();
                    });
                });
                if close {
                    *self = Self::Idle;
                }
            }
        }
    }

    /// Performs the [NextAction] described by `next`.
    fn go_next(
        &mut self,
        next: Option<NextAction>,
        ctx: &egui::Context,
        cur_file: &mut Option<Rc<RefCell<SaveFile>>>,
        cur_filename: &mut Option<std::path::PathBuf>,
        typesetter: &mut typeset_editor::Typesetter,
        parser_editor: &mut parser_editor::ParserEditor,
        settings_window: &mut settings_window::SettingsWindow,
    ) {
        match next {
            None => *self = Self::Idle,
            Some(NextAction::Load) => {
                *cur_file = None;
                *cur_filename = None;
                typesetter.clear();
                parser_editor.clear();
                settings_window.close();
                let mut dialog = egui_file::FileDialog::open_file(None).apply_settings();
                dialog.open();
                *self = Self::Load(dialog)
            }
            Some(NextAction::LoadFrom(filename)) => {
                *cur_file = None;
                *cur_filename = None;
                typesetter.clear();
                parser_editor.clear();
                settings_window.close();
                *self = Self::LoadFrom(filename)
            }
            Some(NextAction::Exit) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Some(NextAction::Close) => {
                *cur_file = None;
                *cur_filename = None;
                typesetter.clear();
                parser_editor.clear();
                settings_window.close();
                *self = Self::Idle;
            }
            Some(NextAction::New) => {
                *cur_file = None;
                *cur_filename = None;
                typesetter.clear();
                parser_editor.clear();
                settings_window.close();
                *self = Self::New;
            }
        }
    }

    /// Tries to close the current file, requesting confirmation to save before close if applicable
    pub fn try_close(
        &mut self,
        modified: bool,
        cur_filename: &mut Option<std::path::PathBuf>,
        exit: bool,
    ) -> bool {
        if modified {
            let next = if exit {
                NextAction::Exit
            } else {
                NextAction::Close
            };
            *self = Self::SaveOnClose(next);
            false
        } else {
            *cur_filename = None;
            true
        }
    }

    /// Opens a dialog to save the current file under a new name
    pub fn save_as(&mut self, cur_name: &Option<std::path::PathBuf>) {
        let mut dialog = egui_file::FileDialog::save_file(cur_name.clone()).apply_settings();
        dialog.open();
        *self = Self::SaveAs(dialog, None);
    }

    /// Saves the current file
    pub fn save(&mut self) {
        *self = Self::Save;
    }

    /// Opens a dialog to select a file to load
    pub fn load(&mut self, initial_path: Option<PathBuf>, modified: bool) {
        if modified {
            *self = Self::SaveOnClose(NextAction::Load)
        } else {
            let mut dialog = egui_file::FileDialog::open_file(initial_path).apply_settings();
            dialog.open();
            *self = Self::Load(dialog)
        }
    }

    /// Loads a file directly from the given `path` without opening a dialog
    pub fn load_path(&mut self, path: PathBuf, modified: bool) {
        if modified {
            *self = Self::SaveOnClose(NextAction::LoadFrom(path))
        } else {
            *self = Self::LoadFrom(path)
        }
    }

    /// Creates a new file
    pub fn create(&mut self, modified: bool) {
        if modified {
            *self = Self::SaveOnClose(NextAction::New);
        } else {
            *self = Self::New;
        }
    }
}

/// A helper trait to allow conveniently applying custom settings to all file dialogs
trait FileDialogCustom {
    /// Applies keep on top, force center, and extension filter settings
    fn apply_settings(self) -> egui_file::FileDialog;
}

impl FileDialogCustom for egui_file::FileDialog {
    fn apply_settings(self) -> egui_file::FileDialog {
        self.keep_on_top(true)
            .anchor(egui::Align2::CENTER_CENTER, (0.0, 0.0))
            .show_files_filter(Box::new(|p| {
                p.extension().is_some_and(|e| e == "gmy")
                    || p.extension().is_some_and(|e| e == "ron")
                    || p.extension().is_none()
            }))
    }
}
