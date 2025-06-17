use std::{
    cell::RefCell,
    path::{self, PathBuf},
    rc::Rc,
};

use graphemy::SaveFile;

use crate::{
    file_handle::FileHandle,
    session,
    windows::{
        chart_editor, help_window, parser_editor, save_load, settings_window, typeset_editor,
    },
};

pub enum MenuCommand {
    OpenParser,
    OpenSettings,
    OpenTypesetter,
    FocusTypesetter(usize),
}

/// Renders the top menu bar
pub fn show(
    cur_file: &mut Option<FileHandle>,
    cur_filename: &mut Option<path::PathBuf>,
    save_load: &mut save_load::SaveLoadState,
    open_typesetters: &Vec<(usize, String)>,
    charts_window: &mut chart_editor::ChartEditor,
    help_window: &mut help_window::HelpWindow,
    session: &session::SessionState,
    ctx: &egui::Context,
) -> Option<MenuCommand> {
    let file_active = cur_file.is_some();
    let mut schedule_close = false;
    let mut cmd = None;
    let modified = cur_file.as_ref().map(|fh| fh.modified()).unwrap_or(false);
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
                ui.menu_button("Typeset", |ui| {
                    for (idx, text) in open_typesetters {
                        if ui
                            .add(egui::Button::new(format!("{idx}: {text}")).truncate())
                            .clicked()
                        {
                            cmd = Some(MenuCommand::FocusTypesetter(*idx));
                            ui.close_menu();
                        }
                    }
                    ui.separator();
                    if ui.button("New Typesetter").clicked() {
                        cmd = Some(MenuCommand::OpenTypesetter);
                        ui.close_menu();
                    }
                });
                if ui.button("Parsing").clicked() {
                    cmd = Some(MenuCommand::OpenParser)
                }
                if ui.button("Settings").clicked() {
                    cmd = Some(MenuCommand::OpenSettings)
                }
                if ui.button("Charts").clicked() {
                    charts_window.open(ctx);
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
            }
        });
    });
    cmd
}
