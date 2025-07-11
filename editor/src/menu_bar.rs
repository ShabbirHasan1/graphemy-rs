use std::path::PathBuf;

use crate::{
    preferences::SaveToToml,
    session,
    state::{save_load, EditorState},
    windows::{chart_editor, help_window, preferences_window, tab::NamedDockState},
};

/// Commands from the menu to the main window to open new windows
pub enum MenuCommand {
    OpenParser,
    OpenSettings,
    OpenTypesetter,
    FocusTypesetter(usize),
    OpenChart(usize),
    NewChart(usize, usize),
    OpenComposer,
    SaveLayout,
    LoadLayout(PathBuf),
}

/// Renders the top menu bar
pub fn show(
    state: &mut EditorState,
    save_load: &mut save_load::SaveLoadState,
    help_window: &mut help_window::HelpWindow,
    prefs_window: &mut preferences_window::PreferencesWindow,
    session: &session::SessionState,
    ctx: &egui::Context,
) -> Option<MenuCommand> {
    let file_active = state.savefile().is_some();
    let mut cmd = None;
    egui::TopBottomPanel::top("menubar").show(ctx, |ui| {
        egui::menu::bar(ui, |ui| {
            ui.menu_button("File", |ui| {
                if ui.small_button("New").clicked() {
                    save_load.create(&state);
                    ui.close_menu();
                }
                if ui.small_button("Open").clicked() {
                    save_load.load(&state, Some(session.recent_path().into()), ctx);
                    ui.close_menu();
                }
                let recent = session.recent_files();
                ui.menu_button("Open Recent", |ui| {
                    for f in recent {
                        if ui.small_button(f).clicked() {
                            save_load.load_path(PathBuf::from(f), &state);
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
                        save_load.save_as(&state.file_name(), ctx);
                        ui.close_menu();
                    }
                    if ui.small_button("Close").clicked() {
                        if save_load.try_close(state, false) {
                            *state = EditorState::NoFile;
                        }
                        ui.close_menu();
                    }
                });
                if ui.small_button("Preferences").clicked() {
                    prefs_window.open();
                    ui.close_menu();
                }
                if ui.small_button("Exit").clicked() && save_load.try_close(state, true) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });

            ui.add_enabled_ui(file_active, |ui| {
                ui.menu_button("Typeset", |ui| {
                    for (idx, text) in state.typeset_inputs() {
                        if ui
                            .add(egui::Button::new(format!("{idx}: {text}")).truncate())
                            .clicked()
                        {
                            cmd = Some(MenuCommand::FocusTypesetter(idx));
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
                ui.menu_button("Charts", |ui| {
                    for (idx, name) in state.charts() {
                        if ui.button(name).clicked() {
                            cmd = Some(MenuCommand::OpenChart(
                                idx + chart_editor::ChartEditor::ID_OFFSET,
                            ))
                        }
                    }
                    ui.separator();
                    ui.menu_button("New Chart", |ui| {
                        let mut hovered_size = None;
                        egui::Grid::new("add_chart_menu")
                            .num_columns(10)
                            .min_col_width(10.0)
                            .max_col_width(10.0)
                            .show(ui, |ui| {
                                for row in 0..10 {
                                    for col in 0..10 {
                                        let btn = ui.button(".");
                                        if btn.hovered() {
                                            hovered_size = Some((col + 1, row + 1));
                                        }
                                        if btn.clicked() {
                                            cmd = Some(MenuCommand::NewChart(col + 1, row + 1));
                                            ui.close_menu();
                                        }
                                    }
                                    ui.end_row();
                                }
                            });
                        if let Some((cols, rows)) = hovered_size {
                            ui.label(format!("{cols}×{rows}"));
                        } else {
                            ui.label("");
                        }
                    });
                });
                ui.menu_button("Composer", |ui| {
                    if ui.button("Open Composer").clicked() {
                        cmd = Some(MenuCommand::OpenComposer);
                    }
                });
                ui.menu_button("Layout", |ui| {
                    for (name, path) in NamedDockState::find_files() {
                        if ui.small_button(name).clicked() {
                            cmd = Some(MenuCommand::LoadLayout(path))
                        }
                    }
                    ui.separator();
                    if ui.small_button("Save Layout").clicked() {
                        cmd = Some(MenuCommand::SaveLayout);
                    }
                });
            });
            if ui.button("Help").clicked() {
                help_window.open();
                ctx.move_to_top(egui::LayerId::new(
                    egui::Order::Middle,
                    egui::Id::from("Help"),
                ));
            }
            if state.savefile().is_some() {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if state.modified() {
                        ui.label("*");
                    }
                    if let Some(filename) = state.file_name() {
                        ui.label(filename.file_name().unwrap().to_str().unwrap());
                    } else {
                        ui.label("new file");
                    }
                });
            }
        });
    });
    cmd
}
