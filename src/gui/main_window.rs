use eframe::App;
use std::path;

use super::{
    char_editor, help_window, menu_bar, parser_editor, settings_window, side_bar, typeset_editor,
};
use crate::save;

/// The main window data, this contains all the state data used by the graphemy GUI
pub struct MainWindow {
    /// The currently opened file, if any
    cur_file: Option<save::SaveFile>,
    /// The name of the current file, if it is not a new file
    cur_filename: Option<path::PathBuf>,
    /// A file picker opened from the landing page
    file_picker: Option<egui_file::FileDialog>,
    /// The top menu bar state
    menu_bar: menu_bar::MenuBar,
    /// The character selection side bar state
    side_bar: side_bar::SideBar,
    /// Any open character editors
    open_editors: Vec<char_editor::CharEditor>,
    /// The typesetter window state
    typesetter: typeset_editor::Typesetter,
    /// The parser editor state
    parser_editor: parser_editor::ParserEditor,
    /// The settings window state
    settings: settings_window::SettingsWindow,
    /// The help window state
    help: help_window::HelpWindow,
    /// The number of editors created, used to give each a unique egui ID
    editor_counter: i32,
}

impl Default for MainWindow {
    fn default() -> MainWindow {
        MainWindow {
            cur_file: None,
            cur_filename: None,
            file_picker: None,
            menu_bar: menu_bar::MenuBar::default(),
            side_bar: side_bar::SideBar::default(),
            open_editors: Vec::new(),
            typesetter: typeset_editor::Typesetter::new(),
            parser_editor: parser_editor::ParserEditor::new(),
            settings: settings_window::SettingsWindow::new(),
            help: help_window::HelpWindow::new(),
            editor_counter: 0,
        }
    }
}

impl App for MainWindow {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.set_visuals(egui::Visuals {
            window_shadow: egui::epaint::Shadow {
                offset: (8.0, 8.0).into(),
                color: egui::Color32::from_black_alpha(80),
                ..Default::default()
            },
            window_rounding: egui::Rounding::same(2.0),
            menu_rounding: egui::Rounding::ZERO,
            popup_shadow: egui::epaint::Shadow::NONE,
            ..Default::default()
        });
        self.menu_bar.update(
            &mut self.cur_file,
            &mut self.cur_filename,
            &mut self.typesetter,
            &mut self.parser_editor,
            &mut self.settings,
            &mut self.help,
            ctx,
            _frame,
        );
        match &mut self.cur_file {
            Some(savefile) => {
                let open_char_cmd = self.side_bar.update(&savefile.characters, ctx, _frame);
                if let Some(cmd) = open_char_cmd {
                    println!("{:?}", cmd);
                    match cmd {
                        side_bar::OpenCharCmd::New => self.open_editors.push(
                            char_editor::CharEditor::new(self.editor_counter, &savefile.settings),
                        ),
                        side_bar::OpenCharCmd::Existing(name) => {
                            if let Some(ed) = self
                                .open_editors
                                .iter_mut()
                                .filter(|ed| ed.char_name() == name)
                                .next()
                            {
                                ed.to_top();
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
                        }
                    }
                    self.editor_counter += 1;
                }
                egui::CentralPanel::default().show(ctx, |_ui| {});
                self.open_editors
                    .retain_mut(|ed| ed.show(ctx, &mut savefile.characters, &savefile.settings));
                self.typesetter.show(
                    ctx,
                    &savefile.characters,
                    &savefile.parser,
                    &savefile.settings,
                );
                self.parser_editor.show(ctx, &mut savefile.parser);
                self.settings.show(ctx, &mut savefile.settings);
            }
            None => {
                self.open_editors.clear();
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                        ui.heading("no file open");
                        if ui.button("New").clicked() {
                            self.cur_file = Some(save::SaveFile::default());
                        }
                        if ui.button("Open").clicked() {
                            let mut dialog =
                                egui_file::FileDialog::open_file(self.cur_filename.clone());
                            dialog.open();
                            self.file_picker = Some(dialog);
                        }
                        if let Some(dialog) = &mut self.file_picker {
                            if dialog.show(ctx).selected() {
                                if let Some(file) = dialog.path() {
                                    self.cur_filename = Some(file.into());
                                    self.cur_file =
                                        Some(save::SaveFile::load(&file.to_path_buf()).unwrap());
                                }
                            }
                        }
                        if ui.button("Exit").clicked() {
                            std::process::exit(0);
                        }
                    });
                });
            }
        };
        self.help.show(ctx);
    }
}
