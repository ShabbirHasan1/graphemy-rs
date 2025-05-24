use std::path::{self, PathBuf};

use graphemy::SaveFile;

use crate::{
    session,
    windows::{
        chart_editor, help_window, parser_editor, save_load, settings_window, typeset_editor,
    },
};

/// Renders the top menu bar
pub fn show(
    cur_file: &mut Option<SaveFile>,
    cur_filename: &mut Option<path::PathBuf>,
    modified: bool,
    save_load: &mut save_load::SaveLoadState,
    typesetter: &mut typeset_editor::Typesetter,
    parser_editor: &mut parser_editor::ParserEditor,
    settings_window: &mut settings_window::SettingsWindow,
    charts_window: &mut chart_editor::ChartEditor,
    help_window: &mut help_window::HelpWindow,
    session: &session::SessionState,
    ctx: &egui::Context,
) {
    let file_active = cur_file.is_some();
    let mut schedule_close = false;
    egui::TopBottomPanel::top("menubar").show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.menu_button("File", |ui| {
                if ui.small_button("New").clicked() {
                    save_load.create(modified);
                    ui.close_menu();
                }
                if ui.small_button("Open").clicked() {
                    save_load.load(Some(session.recent_path().into()), modified);
                    ui.close_menu();
                }
                let recent = session.recent_files();
                ui.menu_button("Open Recent", |ui| {
                    for f in recent {
                        if ui.small_button(f).clicked() {
                            save_load.load_path(PathBuf::from(f), modified);
                            ui.close_menu();
                        }
                    }
                });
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
                        if save_load.try_close(modified, cur_filename, false) {
                            schedule_close = true;
                        }
                        ui.close_menu();
                    }
                });
                if ui.small_button("Exit").clicked()
                    && save_load.try_close(modified, cur_filename, true)
                {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });

            ui.add_enabled_ui(file_active, |ui| {
                if ui.button("Typeset").clicked() {
                    typesetter.open(&cur_file.as_ref().unwrap().settings);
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
                    settings_window.open(
                        &cur_file.as_ref().unwrap().settings,
                        &cur_file.as_ref().unwrap().metadata,
                    );
                    ctx.move_to_top(egui::LayerId::new(
                        egui::Order::Middle,
                        egui::Id::from("Settings"),
                    ));
                }
                if ui.button("Charts").clicked() {
                    charts_window.open();
                    ctx.move_to_top(egui::LayerId::new(
                        egui::Order::Middle,
                        egui::Id::from("Charts"),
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
            if cur_file.is_some() {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if modified {
                        ui.label("*");
                    }
                    if let Some(filename) = cur_filename {
                        ui.label(filename.file_name().unwrap().to_str().unwrap());
                    } else {
                        ui.label("new file");
                    }
                });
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
