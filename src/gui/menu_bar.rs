use std::path;

use crate::save;

use super::{help_window, parser_editor, settings_window, typeset_editor};

/// The state of the menu bar
pub struct MenuBar {
    /// File picker for opening a file
    open_file_picker: Option<egui_file::FileDialog>,
    /// File picker for saving a file
    save_file_picker: Option<egui_file::FileDialog>,
}

impl MenuBar {
    /// Renders the top menu bar
    pub fn update(
        &mut self,
        cur_file: &mut Option<save::SaveFile>,
        cur_filename: &mut Option<path::PathBuf>,
        typesetter: &mut typeset_editor::Typesetter,
        parser_editor: &mut parser_editor::ParserEditor,
        settings_window: &mut settings_window::SettingsWindow,
        help_window: &mut help_window::HelpWindow,
        ctx: &egui::Context,
        _frame: &mut eframe::Frame,
    ) {
        egui::TopBottomPanel::top("menubar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                let mut schedule_close = false;
                let mut schedule_save = false;
                let savefile_active = cur_file.is_some();
                ui.menu_button("File", |ui| {
                    let mut open_saveas = false;
                    if ui.small_button("Open").clicked() {
                        let mut dialog = egui_file::FileDialog::open_file(cur_filename.clone());
                        dialog.open();
                        self.open_file_picker = Some(dialog);
                        ui.close_menu();
                    }
                    ui.add_enabled_ui(savefile_active, |ui| {
                        if ui.small_button("Save").clicked() {
                            if cur_filename.is_some() {
                                schedule_save = true;
                                //savefile.save(filename).unwrap();
                            } else {
                                open_saveas = true;
                            }
                            ui.close_menu();
                        }
                        if ui.small_button("Save As").clicked() {
                            open_saveas = true;
                            ui.close_menu();
                        }
                        if ui.small_button("Close").clicked() {
                            schedule_close = true;
                            ui.close_menu();
                        }
                    });
                    if open_saveas {
                        let mut dialog = egui_file::FileDialog::save_file(cur_filename.clone());
                        dialog.open();
                        self.save_file_picker = Some(dialog);
                        ui.close_menu();
                    }
                    if ui.small_button("Exit").clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
                if let Some(ref savefile) = &cur_file {
                    if let Some(dialog) = &mut self.save_file_picker {
                        if dialog.show(ctx).selected() {
                            if let Some(file) = dialog.path() {
                                *cur_filename = Some(file.to_path_buf());
                                schedule_save = true;
                            }
                        }
                    }
                    if schedule_save {
                        savefile.save(&cur_filename.as_ref().unwrap()).unwrap();
                    }
                }

                if let Some(dialog) = &mut self.open_file_picker {
                    if dialog.show(ctx).selected() {
                        if let Some(file) = dialog.path() {
                            *cur_filename = Some(file.to_path_buf());
                            *cur_file = Some(save::SaveFile::load(&file.to_path_buf()).unwrap());
                        }
                    }
                }

                ui.add_enabled_ui(cur_file.is_some(), |ui| {
                    if ui.button("Typeset").clicked() {
                        typesetter.open = true;
                        ctx.move_to_top(egui::LayerId::new(
                            egui::Order::Middle,
                            egui::Id::from("Typeset"),
                        ));
                    }
                    if ui.button("Parsing").clicked() {
                        parser_editor.open = true;
                        ctx.move_to_top(egui::LayerId::new(
                            egui::Order::Middle,
                            egui::Id::from("Parsing"),
                        ));
                    }
                    if ui.button("Settings").clicked() {
                        settings_window.open(&cur_file.as_ref().unwrap().settings);
                        ctx.move_to_top(egui::LayerId::new(
                            egui::Order::Middle,
                            egui::Id::from("Settings"),
                        ));
                    }
                });
                if ui.button("Help").clicked() {
                    help_window.open();
                    ctx.move_to_top(egui::LayerId::new(
                        egui::Order::Middle,
                        egui::Id::from("Help"),
                    ));
                }

                if schedule_close {
                    *cur_file = None;
                    typesetter.clear();
                    parser_editor.clear();
                }
            });
        });
    }
}

impl Default for MenuBar {
    fn default() -> Self {
        MenuBar {
            open_file_picker: None,
            save_file_picker: None,
        }
    }
}
