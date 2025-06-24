use std::{
    path::PathBuf,
    sync::{mpsc, Arc, Mutex},
};

use egui_dock::DockState;
use graphemy::save::{LoadError, SaveFile};

use crate::{
    file_handle::FileHandle,
    preferences::PREFERENCES,
    session::SessionState,
    typeset_thread::{TypesetCache, TypesetTask},
    util::{self, modal_body, modal_buttons, GmyWidgets},
    windows::tab::{GmyEditorTab, StoredDockState},
};

#[derive(Default)]
/// The possible states of the save/load dialogs
pub enum SaveLoadState {
    #[default]
    /// No active or pending action
    Idle,
    /// Creating a new file
    New,
    /// Notify the users there are unsaved changes in sub-windows
    ModifiedWindows(NextAction),
    /// A currently open file needs to be closed for the given [NextAction] to happen but is not saved
    SaveOnClose(NextAction),
    /// Saving the currently open file
    Save,
    /// Saving the currently open file under a new name
    SaveAs(FileDialogCustom, Option<NextAction>),
    /// Loading a new file
    Load(FileDialogCustom),
    /// Loading a file from a preset path, used for recent files links
    LoadFrom(PathBuf),
    /// Displaying an error dialog notifying the user that the file could not be loaded
    LoadFailed(LoadError),
    /// Restore the gui layout
    Restore,
    /// The window should exit
    Exit,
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

impl SaveLoadState {
    /// Shows any dialogs relating to saving and loading files
    pub fn show(
        &mut self,
        cur_file: &mut Option<FileHandle>,
        cur_filename: &mut Option<std::path::PathBuf>,
        session: &mut SessionState,
        typeset_thread: &mpsc::SyncSender<TypesetTask>,
        typeset_cache: &Arc<Mutex<TypesetCache>>,
        dock_state: &mut DockState<GmyEditorTab>,
        editor_counter: &mut i32,
        ctx: &egui::Context,
    ) {
        match self {
            Self::Idle => {
                if PREFERENCES
                    .read()
                    .ok()
                    .map(|prefs| prefs.behavior.always_save_to_file)
                    .unwrap_or_default()
                    && cur_file
                        .as_ref()
                        .map(|sf| sf.modified())
                        .unwrap_or_default()
                    && cur_filename.is_some()
                {
                    *self = Self::Save
                }
            }
            Self::New => {
                *cur_file = Some(FileHandle::new(SaveFile::default(), typeset_thread.clone()));
                *cur_filename = None;
                *self = Self::Idle;
            }
            Self::ModifiedWindows(next) => {
                let next = next.clone(); // copy next action to get around borrow checker issues
                egui::Modal::new(egui::Id::new("confirm_close_modal")).show(ctx, |ui| {
                    ui.set_max_width(400.0);
                    modal_body(
                        ui,
                        Some(util::ModalIcon::Warn),
                        "There are open windows with unsaved changes, continue anyway?",
                    );
                    modal_buttons(ui, |ui| {
                        if ui.highlight_button("Cancel").clicked() {
                            *self = Self::Idle;
                        }
                        if ui.alert_button("Discard").clicked() {
                            *dock_state = DockState::new(Vec::new());
                            self.go_next(Some(next), ctx, cur_file, cur_filename);
                        }
                    });
                });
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
                                    self.go_next(Some(next.clone()), ctx, cur_file, cur_filename);
                                }
                                (Some(_), None) => {
                                    let dialog = FileDialogCustom::save_file(
                                        Some(session.recent_path().into()),
                                        ctx,
                                    );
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
                            self.go_next(Some(next), ctx, cur_file, cur_filename);
                        }
                    });
                });
            }
            Self::Save => {
                cur_file.as_ref().unwrap().modify(|sf| {
                    sf.editor_layout = ron::ser::to_string(&StoredDockState::from(&*dock_state))
                        .unwrap_or_default()
                });
                if let Some(filename) = cur_filename {
                    let _ = cur_file
                        .as_ref()
                        .unwrap()
                        .borrow()
                        .save(&filename.to_path_buf());
                    session.access_file(filename);
                    cur_file.as_mut().map(|sf| sf.clear_modified());
                    *self = Self::Idle;
                } else {
                    let dialog = FileDialogCustom::save_file(None, ctx);
                    *self = Self::SaveAs(dialog, None);
                }
            }
            Self::SaveAs(dialog, next) => {
                dialog.show(ctx);
                if dialog.cancelled() {
                    *self = Self::Idle;
                } else if let Some(filename) = dialog.take_picked() {
                    let mut filename = filename.to_path_buf();
                    filename.set_extension("gmy");
                    *cur_filename = Some(filename.clone());
                    let _ = cur_file.as_ref().unwrap().borrow().save(&filename);
                    session.access_file(&filename);
                    cur_file.as_mut().map(|sf| sf.clear_modified());
                    let next = next.clone();
                    self.go_next(next, ctx, cur_file, cur_filename);
                }
            }
            Self::Load(dialog) => {
                dialog.show(ctx);
                if dialog.cancelled() {
                    *self = Self::Idle;
                } else if let Some(filename) = dialog.take_picked() {
                    let filename_buf = filename.to_path_buf();
                    match SaveFile::load(&filename_buf) {
                        Ok(mut savefile) => {
                            savefile.characters.repair();
                            *cur_file = Some(FileHandle::new(savefile, typeset_thread.clone()));
                            session.access_file(&filename_buf);
                            *cur_filename = Some(filename_buf);
                            *self = Self::Restore;
                        }
                        Err(e) => *self = Self::LoadFailed(e),
                    }
                }
            }
            Self::LoadFrom(filename) => {
                let filename_buf = filename.to_path_buf();
                match SaveFile::load(&filename_buf) {
                    Ok(mut savefile) => {
                        savefile.characters.repair();
                        *cur_file = Some(FileHandle::new(savefile, typeset_thread.clone()));
                        session.access_file(&filename_buf);
                        *cur_filename = Some(filename_buf);
                        *self = Self::Restore;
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
            Self::Restore => {
                if let Some(sf) = cur_file {
                    if let Ok(layout) =
                        ron::de::from_str::<StoredDockState>(&sf.borrow().editor_layout)
                    {
                        (*dock_state, *editor_counter) = layout.restore(
                            sf.clone(),
                            typeset_thread.clone(),
                            typeset_cache.clone(),
                        );
                    }
                }
                *self = Self::Idle;
            }
            Self::Exit => {}
        }
    }

    /// Performs the [NextAction] described by `next`.
    fn go_next(
        &mut self,
        next: Option<NextAction>,
        ctx: &egui::Context,
        cur_file: &mut Option<FileHandle>,
        cur_filename: &mut Option<std::path::PathBuf>,
    ) {
        match next {
            None => *self = Self::Idle,
            Some(NextAction::Load) => {
                *cur_file = None;
                *cur_filename = None;
                let dialog = FileDialogCustom::open_file(None, ctx);
                *self = Self::Load(dialog)
            }
            Some(NextAction::LoadFrom(filename)) => {
                *cur_file = None;
                *cur_filename = None;
                *self = Self::LoadFrom(filename)
            }
            Some(NextAction::Exit) => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                *self = Self::Exit
            }
            Some(NextAction::Close) => {
                *cur_file = None;
                *cur_filename = None;
                *self = Self::Idle;
            }
            Some(NextAction::New) => {
                *cur_file = None;
                *cur_filename = None;
                *self = Self::New;
            }
        }
    }

    /// Tries to close the current file, requesting confirmation to save before close if applicable
    pub fn try_close(
        &mut self,
        modified: bool,
        modified_windows: bool,
        cur_filename: &mut Option<std::path::PathBuf>,
        exit: bool,
    ) -> bool {
        if let Self::Exit = self {
            return true;
        }
        let next = if exit {
            NextAction::Exit
        } else {
            NextAction::Close
        };
        if modified_windows {
            *self = Self::ModifiedWindows(next);
            false
        } else if modified {
            *self = Self::SaveOnClose(next);
            false
        } else {
            *cur_filename = None;
            true
        }
    }

    /// Opens a dialog to save the current file under a new name
    pub fn save_as(&mut self, cur_name: &Option<std::path::PathBuf>, ctx: &egui::Context) {
        let dialog = FileDialogCustom::save_file(cur_name.clone(), ctx);
        *self = Self::SaveAs(dialog, None);
    }

    /// Saves the current file
    pub fn save(&mut self) {
        *self = Self::Save;
    }

    /// Opens a dialog to select a file to load
    pub fn load(
        &mut self,
        initial_path: Option<PathBuf>,
        modified: bool,
        modified_windows: bool,
        ctx: &egui::Context,
    ) {
        if modified_windows {
            *self = Self::ModifiedWindows(NextAction::Load)
        } else if modified {
            *self = Self::SaveOnClose(NextAction::Load)
        } else {
            let dialog = FileDialogCustom::open_file(initial_path, ctx);
            *self = Self::Load(dialog)
        }
    }

    /// Loads a file directly from the given `path` without opening a dialog
    pub fn load_path(&mut self, path: PathBuf, modified: bool, modified_windows: bool) {
        if modified_windows {
            *self = Self::ModifiedWindows(NextAction::LoadFrom(path))
        } else if modified {
            *self = Self::SaveOnClose(NextAction::LoadFrom(path))
        } else {
            *self = Self::LoadFrom(path)
        }
    }

    /// Creates a new file
    pub fn create(&mut self, modified: bool, modified_windows: bool) {
        if modified_windows {
            *self = Self::ModifiedWindows(NextAction::New);
        } else if modified {
            *self = Self::SaveOnClose(NextAction::New);
        } else {
            *self = Self::New;
        }
    }
}

pub(crate) struct FileDialogCustom(egui_file_dialog::FileDialog);

impl FileDialogCustom {
    fn new(dir: Option<PathBuf>, ctx: &egui::Context) -> Self {
        let initial_dir = if let Some(path) = dir {
            path
        } else {
            std::env::current_dir().unwrap_or_default()
        };
        let dialog = egui_file_dialog::FileDialog::new()
            .as_modal(true)
            .initial_directory(initial_dir)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .fixed_pos(ctx.screen_rect().center())
            .add_file_filter_extensions("Graphemy Projects", vec!["gmy"])
            .add_file_filter_extensions("Legacy Projects", vec!["ron"])
            .default_file_filter("Graphemy Projects")
            .add_save_extension("Graphemy Project", "gmy")
            .default_save_extension("Graphemy Project");
        Self(dialog)
    }

    pub fn open_file(dir: Option<PathBuf>, ctx: &egui::Context) -> Self {
        let mut dialog = Self::new(dir, ctx);
        dialog.0.pick_file();
        dialog
    }

    pub fn save_file(dir: Option<PathBuf>, ctx: &egui::Context) -> Self {
        let mut dialog = Self::new(dir, ctx);
        dialog.0.save_file();
        dialog
    }

    pub fn show(&mut self, ctx: &egui::Context) {
        self.0.update(ctx);
    }

    pub fn cancelled(&self) -> bool {
        matches!(self.0.state(), egui_file_dialog::DialogState::Cancelled)
    }

    pub fn take_picked(&mut self) -> Option<PathBuf> {
        self.0.take_picked()
    }
}
