use eframe::App;
use egui::FontData;
use std::path;

use super::{
    menu_bar, session, side_bar,
    windows::{
        char_editor, chart_editor, help_window, parser_editor, save_load, settings_window,
        typeset_editor,
    },
};
use graphemy::SaveFile;

/// The main window data, this contains all the state data used by the graphemy GUI
pub struct MainWindow {
    /// The currently opened file, if any
    cur_file: Option<SaveFile>,
    /// The name of the current file, if it is not a new file
    cur_filename: Option<path::PathBuf>,
    /// The save/load state of the program
    save_load: save_load::SaveLoadState,
    /// The character selection side bar state
    side_bar: side_bar::SideBar,
    /// Any open character editors
    open_editors: Vec<char_editor::CharEditor>,
    /// The typesetter window state; this is an option because it needs the egui context to initialize
    typesetter: Option<typeset_editor::Typesetter>,
    /// The parser editor state
    parser_editor: parser_editor::ParserEditor,
    /// The settings window state
    settings: settings_window::SettingsWindow,
    /// The chart editor window state
    charts: Option<chart_editor::ChartEditor>,
    /// The help window state
    help: help_window::HelpWindow,
    /// The number of editors created, used to give each a unique egui ID
    editor_counter: i32,
    /// The modified state of the current file
    modified: bool,
    /// Whether this is the first frame
    startup: bool,
    /// State persisted across sessions
    session: session::SessionState,
}

impl Default for MainWindow {
    fn default() -> MainWindow {
        MainWindow {
            cur_file: None,
            cur_filename: None,
            save_load: save_load::SaveLoadState::default(),
            side_bar: side_bar::SideBar::default(),
            open_editors: Vec::new(),
            typesetter: None,
            parser_editor: parser_editor::ParserEditor::new(),
            settings: settings_window::SettingsWindow::new(),
            charts: None,
            help: help_window::HelpWindow::new(),
            editor_counter: 0,
            modified: false,
            startup: true,
            session: session::SessionState::default(),
        }
    }
}

impl App for MainWindow {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.startup {
            self.startup = false;
            let mut fonts = egui::text::FontDefinitions::default();

            fonts.font_data.insert(
                "dejavusans".to_string(),
                std::sync::Arc::new(FontData::from_static(include_bytes!(
                    "../fonts/DejaVuSans.ttf"
                ))),
            );
            fonts.font_data.insert(
                "dejavumono".to_string(),
                std::sync::Arc::new(FontData::from_static(include_bytes!(
                    "../fonts/DejaVuSansMono.ttf"
                ))),
            );
            fonts
                .families
                .get_mut(&egui::FontFamily::Proportional)
                .unwrap()
                .insert(0, "dejavusans".to_string());
            fonts
                .families
                .get_mut(&egui::FontFamily::Monospace)
                .unwrap()
                .insert(0, "dejavumono".to_string());

            ctx.set_fonts(fonts);

            ctx.set_visuals(egui::Visuals {
                window_shadow: egui::epaint::Shadow {
                    offset: [8, 8],
                    color: egui::Color32::from_black_alpha(80),
                    ..Default::default()
                },
                window_corner_radius: egui::CornerRadius::same(2),
                menu_corner_radius: egui::CornerRadius::ZERO,
                popup_shadow: egui::epaint::Shadow::NONE,
                collapsing_header_frame: true,
                ..Default::default()
            });

            self.session = session::SessionState::load();
            self.typesetter = Some(typeset_editor::Typesetter::new(ctx));
            self.charts = Some(chart_editor::ChartEditor::new(ctx));
        }
        menu_bar::show(
            &mut self.cur_file,
            &mut self.cur_filename,
            self.modified,
            &mut self.save_load,
            &mut self.typesetter.as_mut().unwrap(),
            &mut self.parser_editor,
            &mut self.settings,
            &mut self.charts.as_mut().unwrap(),
            &mut self.help,
            &self.session,
            ctx,
        );
        match &mut self.cur_file {
            Some(savefile) => {
                let open_char_cmd = self.side_bar.update(&mut savefile.characters, ctx, _frame);
                if let Some(cmd) = open_char_cmd {
                    match cmd {
                        side_bar::OpenCharCmd::New => self.open_editors.push(
                            char_editor::CharEditor::new(self.editor_counter, &savefile.settings),
                        ),
                        side_bar::OpenCharCmd::Existing(name) => {
                            if let Some(ed) = self
                                .open_editors
                                .iter_mut()
                                .find(|ed| ed.char_name() == name)
                            {
                                ed.move_to_top(ctx);
                            } else if let Some(ed) = char_editor::CharEditor::with_char(
                                &name,
                                &savefile.characters,
                                &savefile.settings,
                                self.editor_counter,
                            ) {
                                self.open_editors.push(ed);
                            }
                        }
                        side_bar::OpenCharCmd::Copy(name) => {
                            if let Some(ch) = savefile.characters.get(&name) {
                                let new_char = ch.clone();
                                let new_name = name + " copy";
                                savefile.characters.insert(new_name.clone(), new_char);
                                if let Some(ed) = char_editor::CharEditor::with_char(
                                    &new_name,
                                    &savefile.characters,
                                    &savefile.settings,
                                    self.editor_counter,
                                ) {
                                    self.open_editors.push(ed);
                                }
                            }
                        }
                        side_bar::OpenCharCmd::Delete(name) => {
                            savefile.characters.remove(&name);
                            self.modified = true;
                        }
                        side_bar::OpenCharCmd::AddCategory(name) => {
                            savefile.characters.add_category(name);
                            self.modified = true;
                        }
                        side_bar::OpenCharCmd::RemoveCategory(name) => {
                            savefile.characters.remove_category(&name);
                            self.modified = true;
                        }
                        side_bar::OpenCharCmd::MoveToCategory { ch, old, new, idx } => {
                            savefile.characters.move_char(
                                &ch,
                                old.as_ref().map(|s| s.as_str()),
                                new.as_ref().map(|s| s.as_str()),
                                idx,
                            );
                            self.modified = true;
                        }
                        side_bar::OpenCharCmd::MoveCategory(name, idx) => {
                            savefile.characters.move_category(&name, idx);
                            self.modified = true;
                        }
                    }
                    self.editor_counter += 1;
                }
                egui::CentralPanel::default().show(ctx, |_ui| {
                    self.open_editors.retain_mut(|ed| {
                        ed.show(
                            ctx,
                            &mut savefile.characters,
                            &savefile.settings,
                            &mut self.modified,
                        )
                    });
                    self.typesetter.as_mut().unwrap().show(
                        ctx,
                        &savefile.characters,
                        &savefile.parser,
                        &savefile.settings,
                    );
                    self.parser_editor
                        .show(ctx, &mut savefile.parser, &mut self.modified);
                    self.settings.show(
                        ctx,
                        &mut savefile.settings,
                        &mut savefile.metadata,
                        &mut self.modified,
                    );
                    self.charts.as_mut().unwrap().show(
                        ctx,
                        &mut savefile.charts,
                        (&savefile.characters, &savefile.parser, &savefile.settings),
                        &mut self.modified,
                    );
                });
            }
            None => {
                self.open_editors.clear();
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                        ui.heading("no file open");
                        if ui.button("New").clicked() {
                            self.save_load.create(self.modified);
                        }
                        if ui.button("Open").clicked() {
                            self.save_load
                                .load(Some(self.session.recent_path().into()), false);
                        }
                        if ui.button("Exit").clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close)
                        }
                    });
                });
            }
        };

        if ctx.input_mut(|i| {
            i.consume_shortcut(&egui::KeyboardShortcut::new(
                egui::Modifiers::COMMAND,
                egui::Key::S,
            ))
        }) {
            self.save_load.save()
        }

        self.save_load.show(
            &mut self.cur_file,
            &mut self.cur_filename,
            &mut self.typesetter.as_mut().unwrap(),
            &mut self.parser_editor,
            &mut self.settings,
            &mut self.modified,
            &mut self.session,
            ctx,
        );
        self.help.show(ctx);
    }
}
