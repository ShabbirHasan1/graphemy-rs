use std::path;

use crate::save;

use super::{help_window, parser_editor, save_load, settings_window, typeset_editor};

/// Renders the top menu bar
pub fn show(
    cur_file: &mut Option<save::SaveFile>,
    cur_filename: &Option<path::PathBuf>,
    modified: bool,
    save_load: &mut save_load::SaveLoadState,
    typesetter: &mut typeset_editor::Typesetter,
    parser_editor: &mut parser_editor::ParserEditor,
    settings_window: &mut settings_window::SettingsWindow,
    help_window: &mut help_window::HelpWindow,
    ctx: &egui::Context,
    _frame: &mut eframe::Frame,
) {
    let file_active = cur_file.is_some();
    let mut schedule_close = false;
    egui::TopBottomPanel::top("menubar").show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.menu_button("File", |ui| {
                if ui.small_button("Open").clicked() {
                    save_load.load(modified);
                    ui.close_menu();
                }
                ui.add_enabled_ui(file_active, |ui| {
                    if ui.small_button("Save").clicked() {
                        save_load.save();
                        ui.close_menu();
                    }
                    if ui.small_button("Save As").clicked() {
                        save_load.save_as(cur_filename);
                        ui.close_menu();
                    }
                    if ui.small_button("Close").clicked() {
                        if save_load.try_close(modified, false) {
                            schedule_close = true;
                        }
                        ui.close_menu();
                    }
                });
                if ui.small_button("Exit").clicked() {
                    if save_load.try_close(modified, true) {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            });

            ui.add_enabled_ui(file_active, |ui| {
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
                settings_window.close();
            }
        });
    });
}
