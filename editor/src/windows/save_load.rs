use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{mpsc, Arc, Mutex},
    thread::JoinHandle,
};

use egui_dock::DockState;
use egui_file_dialog::FileDialog;
use graphemy::{
    save::{metadata::SaveMetadata, LoadError, SaveFile},
    Engine,
};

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

/// Wrapper around [egui_file_dialog::FileDialog] to implement custom previews and clean up other customizations
pub(crate) struct FileDialogCustom {
    dialog: egui_file_dialog::FileDialog,
    preview_cache: HashMap<PathBuf, Result<(SaveMetadata, Option<egui::TextureHandle>), LoadError>>,
    preview_gen_handle: Option<
        JoinHandle<(
            PathBuf,
            Result<(SaveMetadata, Option<egui::TextureHandle>), LoadError>,
        )>,
    >,
}

impl FileDialogCustom {
    /// Creates a file dialog with appropriate settings
    fn new(dir: Option<PathBuf>, ctx: &egui::Context) -> Self {
        let initial_dir = if let Some(path) = dir {
            path
        } else {
            std::env::current_dir().unwrap_or_default()
        };
        let dialog = egui_file_dialog::FileDialog::new()
            .as_modal(true)
            .resizable(false)
            .default_size((700.0, 500.0))
            .max_size((700.0, 500.0))
            .initial_directory(initial_dir)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .fixed_pos(ctx.screen_rect().center())
            .add_file_filter_extensions("Graphemy Projects", vec!["gmy"])
            .add_file_filter_extensions("Legacy Projects", vec!["ron"])
            .default_file_filter("Graphemy Projects")
            .add_save_extension("Graphemy Project", "gmy")
            .default_save_extension("Graphemy Project")
            .directory_separator("/");
        Self {
            dialog,
            preview_cache: HashMap::new(),
            preview_gen_handle: None,
        }
    }

    /// Creates a dialog to open a file
    pub fn open_file(dir: Option<PathBuf>, ctx: &egui::Context) -> Self {
        let mut dialog = Self::new(dir, ctx);
        dialog.dialog.pick_file();
        dialog
    }

    /// Creates a dialog to save a file
    pub fn save_file(dir: Option<PathBuf>, ctx: &egui::Context) -> Self {
        let mut dialog = Self::new(dir, ctx);
        dialog.dialog.save_file();
        dialog
    }

    /// Spawns a thread to load file metadata and generate a preview
    fn preview_thread(
        size: f32,
        path: PathBuf,
        ctx: egui::Context,
    ) -> JoinHandle<(
        PathBuf,
        Result<(SaveMetadata, Option<egui::TextureHandle>), LoadError>,
    )> {
        std::thread::spawn(move || match SaveFile::load(&path) {
            Ok(save) => {
                let metadata = save.metadata.clone();
                let typeset_settings = save.settings.typeset.clone();
                let tex = (|| {
                    let engine = Engine::try_from(save).ok()?;
                    let [r, g, b, a] = ctx.style().visuals.strong_text_color().to_array();
                    let render_settings = graphemy::RenderSettings {
                        color_mode: graphemy::RenderColor::Static {
                            fg: (r, g, b, a),
                            bg: None,
                        },
                        size: graphemy::OutputSize::MaxDimension(size * ctx.pixels_per_point()),
                        margin: 3.0,
                        comment: None,
                    };
                    let pixmap = engine
                        .render_pixels(&metadata.native_name, typeset_settings, render_settings)
                        .ok()?;
                    let image = egui::ColorImage::from_rgba_unmultiplied(
                        [pixmap.width() as _, pixmap.height() as _],
                        pixmap.data(),
                    );
                    Some(ctx.load_texture(
                        format!("__preview__{}", path.display()),
                        image,
                        egui::TextureOptions::default(),
                    ))
                })();

                (path, Ok((metadata, tex)))
            }
            Err(e) => (path, Err(e)),
        })
    }

    /// Shows the dialog with the right preview panel, spawning threads to generate previews as necessary
    pub fn show(&mut self, ctx: &egui::Context) {
        self.dialog.set_right_panel_width(170.0);
        self.dialog.update_with_right_panel_ui(
            ctx,
            &mut Box::new(|ui: &mut egui::Ui, dialog: &mut FileDialog| {
                ui.set_min_width(150.0);
                ui.set_max_width(150.0);
                let preview = if let Some(entry) = dialog.selected_entry() {
                    let cur_path = entry.as_path();
                    if !entry.is_file() {
                        None
                    } else if let Some(preview) = self.preview_cache.get(cur_path) {
                        Some(preview)
                    } else {
                        match self
                            .preview_gen_handle
                            .take()
                            .map(|handle| handle.join().ok())
                        {
                            Some(Some((path, res))) => {
                                self.preview_cache.insert(path.clone(), res);
                                self.preview_cache.get(&path)
                            }
                            Some(None) => None,
                            None => {
                                let size = ui.available_width();
                                self.preview_gen_handle = Some(Self::preview_thread(
                                    size,
                                    cur_path.to_path_buf(),
                                    ctx.clone(),
                                ));
                                None
                            }
                        }
                    }
                } else {
                    None
                };
                match preview {
                    Some(Ok((metadata, texture))) => {
                        if let Some(tex) = texture {
                            ui.vertical_centered(|ui| {
                                ui.add(
                                    egui::Image::new(tex)
                                        .maintain_aspect_ratio(true)
                                        .fit_to_exact_size(
                                            (ui.available_width(), ui.available_width()).into(),
                                        ),
                                )
                            });
                        } else {
                            ui.add_sized(
                                (ui.available_width(), ui.available_width()),
                                egui::Label::new("no preview"),
                            );
                        }
                        ui.label(&metadata.name);
                        ui.label(egui::RichText::new("designed by").size(9.0).weak());
                        ui.label(&metadata.designer);
                        ui.label(egui::RichText::new("license").size(9.0).weak());
                        ui.label(&metadata.license);
                        ui.allocate_space(ui.available_size());
                    }
                    Some(Err(e)) => {
                        ui.add_sized(ui.available_size(), egui::Label::new(format!("error: {e}")));
                    }
                    None => {
                        if self.preview_gen_handle.is_some() {
                            ui.add_sized(ui.available_size(), egui::Spinner::new());
                        } else {
                            ui.add_sized(ui.available_size(), egui::Label::new("no file"));
                        }
                    }
                }
            }),
        );
    }

    /// Whether the action was cancelled
    pub fn cancelled(&self) -> bool {
        matches!(
            self.dialog.state(),
            egui_file_dialog::DialogState::Cancelled
        )
    }

    /// Takes the file the user selected
    pub fn take_picked(&mut self) -> Option<PathBuf> {
        self.dialog.take_picked()
    }
}
