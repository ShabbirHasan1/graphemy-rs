use eframe::App;
use egui::FontData;
use egui_dock::{DockArea, DockState};
use std::{
    cell::RefCell,
    num::NonZeroUsize,
    path,
    rc::Rc,
    sync::{mpsc, Arc, Mutex},
    thread,
};

use crate::{
    menu_bar::MenuCommand,
    typeset_thread::{typeset_thread, TypesetCache, TypesetTask},
    windows::{
        parser_editor::ParserEditor,
        settings_window::SettingsWindow,
        tab::{GmyEditorTab, GmyEditorTabType, GmyTabViewer},
    },
};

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
    cur_file: Option<Rc<RefCell<SaveFile>>>,
    /// The name of the current file, if it is not a new file
    cur_filename: Option<path::PathBuf>,
    /// The save/load state of the program
    save_load: save_load::SaveLoadState,
    /// The character selection side bar state
    side_bar: side_bar::SideBar,
    dock_state: DockState<GmyEditorTab>,
    typeset_tasks: mpsc::Sender<TypesetTask>,
    typeset_recv: Option<mpsc::Receiver<TypesetTask>>,
    typeset_cache: Arc<Mutex<TypesetCache>>,
    /// The typesetter window state; this is an option because it needs the egui context to initialize
    typesetter: Option<typeset_editor::Typesetter>,
    /// The chart editor window state
    charts: Option<chart_editor::ChartEditor>,
    /// The help window state
    help: help_window::HelpWindow,
    /// The number of editors created, used to give each a unique egui ID
    editor_counter: i32,
    /// The modified state of the current file
    modified: Rc<RefCell<bool>>,
    /// Whether this is the first frame
    startup: bool,
    /// State persisted across sessions
    session: session::SessionState,
}

impl Default for MainWindow {
    fn default() -> MainWindow {
        let (tasks_send, tasks_recv) = mpsc::channel();
        let typeset_cache = Arc::new(Mutex::new(TypesetCache::new(
            NonZeroUsize::new(10).unwrap(),
        )));

        MainWindow {
            cur_file: None,
            cur_filename: None,
            save_load: save_load::SaveLoadState::default(),
            side_bar: side_bar::SideBar::default(),
            dock_state: DockState::new(Vec::new()),
            typeset_tasks: tasks_send,
            typeset_recv: Some(tasks_recv),
            typeset_cache,
            typesetter: None,
            charts: None,
            help: help_window::HelpWindow::new(),
            editor_counter: 0,
            modified: Rc::new(RefCell::new(false)),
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

            let recv = self.typeset_recv.take().unwrap();
            let cache = self.typeset_cache.clone();
            let typeset_ctx = ctx.clone();
            thread::spawn(move || typeset_thread(recv, cache, typeset_ctx));
        }
        let menu_cmd = menu_bar::show(
            &mut self.cur_file,
            &mut self.cur_filename,
            *self.modified.borrow(),
            &mut self.save_load,
            &mut self.typesetter.as_mut().unwrap(),
            &mut self.charts.as_mut().unwrap(),
            &mut self.help,
            &self.session,
            ctx,
        );
        match &mut self.cur_file {
            Some(savefile) => {
                let open_char_cmd =
                    self.side_bar
                        .update(&mut savefile.borrow_mut().characters, ctx, _frame);
                if let Some(cmd) = open_char_cmd {
                    match cmd {
                        side_bar::OpenCharCmd::New => {
                            self.dock_state
                                .push_to_focused_leaf(GmyEditorTab::CharEditor(
                                    char_editor::CharEditor::new(
                                        self.editor_counter,
                                        savefile.clone(),
                                        self.modified.clone(),
                                    ),
                                ))
                        }
                        side_bar::OpenCharCmd::Existing(name) => {
                            if let Some(idx) = self.dock_state.find_tab(&GmyEditorTab::SearchDummy(
                                GmyEditorTabType::CharEditor,
                                name.clone(),
                            )) {
                                self.dock_state.set_active_tab(idx);
                            } else if let Some(ed) = char_editor::CharEditor::with_char(
                                &name,
                                self.editor_counter,
                                savefile.clone(),
                                self.modified.clone(),
                            ) {
                                self.dock_state
                                    .push_to_focused_leaf(GmyEditorTab::CharEditor(ed));
                            }
                        }
                        side_bar::OpenCharCmd::Copy(name) => {
                            let sf_clone = savefile.clone();
                            let char_copy =
                                savefile.borrow().characters.get(&name).map(|ch| ch.clone());
                            if let Some(ch) = char_copy {
                                let new_name = name + " copy";
                                savefile
                                    .borrow_mut()
                                    .characters
                                    .insert(new_name.clone(), ch);
                                if let Some(ed) = char_editor::CharEditor::with_char(
                                    &new_name,
                                    self.editor_counter,
                                    sf_clone,
                                    self.modified.clone(),
                                ) {
                                    self.dock_state
                                        .push_to_focused_leaf(GmyEditorTab::CharEditor(ed));
                                }
                            }
                        }
                        side_bar::OpenCharCmd::Delete(name) => {
                            savefile.borrow_mut().characters.remove(&name);
                            *self.modified.borrow_mut() = true;
                        }
                        side_bar::OpenCharCmd::AddCategory(name) => {
                            savefile.borrow_mut().characters.add_category(name);
                            *self.modified.borrow_mut() = true;
                        }
                        side_bar::OpenCharCmd::RemoveCategory(name) => {
                            savefile.borrow_mut().characters.remove_category(&name);
                            *self.modified.borrow_mut() = true;
                        }
                        side_bar::OpenCharCmd::MoveToCategory { ch, old, new, idx } => {
                            savefile.borrow_mut().characters.move_char(
                                &ch,
                                old.as_ref().map(|s| s.as_str()),
                                new.as_ref().map(|s| s.as_str()),
                                idx,
                            );
                            *self.modified.borrow_mut() = true;
                        }
                        side_bar::OpenCharCmd::MoveCategory(name, idx) => {
                            savefile.borrow_mut().characters.move_category(&name, idx);
                            *self.modified.borrow_mut() = true;
                        }
                    }
                    self.editor_counter += 1;
                }
                match menu_cmd {
                    Some(MenuCommand::OpenParser) => {
                        if let Some(idx) = self.dock_state.find_tab(&GmyEditorTab::SearchDummy(
                            GmyEditorTabType::ParserEditor,
                            "".to_string(),
                        )) {
                            self.dock_state.set_active_tab(idx);
                        } else {
                            self.dock_state
                                .push_to_focused_leaf(GmyEditorTab::ParserEditor(
                                    ParserEditor::new(savefile.clone(), self.modified.clone()),
                                ));
                        }
                    }
                    Some(MenuCommand::OpenSettings) => {
                        if let Some(idx) = self.dock_state.find_tab(&GmyEditorTab::SearchDummy(
                            GmyEditorTabType::Settings,
                            "".to_string(),
                        )) {
                            self.dock_state.set_active_tab(idx);
                        } else {
                            self.dock_state.push_to_focused_leaf(GmyEditorTab::Settings(
                                SettingsWindow::new(savefile.clone(), self.modified.clone()),
                            ));
                        }
                    }
                    None => {}
                }
                egui::CentralPanel::default().show(ctx, |ui| {
                    self.dock_state
                        .iter_all_tabs_mut()
                        .for_each(|(_, tab)| tab.unfocus());
                    self.dock_state
                        .find_active_focused()
                        .map(|(_, tab)| tab.focus());
                    DockArea::new(&mut self.dock_state)
                        .style(egui_dock::Style::from_egui(ctx.style().as_ref()))
                        .show_inside(ui, &mut GmyTabViewer);
                    // self.typesetter.as_mut().unwrap().show(
                    //     ctx,
                    //     &savefile.characters,
                    //     &savefile.parser,
                    //     &savefile.settings,
                    // );
                    // self.settings.show(
                    //     ctx,
                    //     &mut savefile.settings,
                    //     &mut savefile.metadata,
                    //     &mut self.modified.borrow_mut(),
                    // );
                    // self.charts.as_mut().unwrap().show(
                    //     ctx,
                    //     &mut savefile.charts,
                    //     (&savefile.characters, &savefile.parser, &savefile.settings),
                    //     &mut self.modified.borrow_mut(),
                    // );
                });
            }
            None => {
                //self.open_editors.clear();
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                        ui.heading("no file open");
                        if ui.button("New").clicked() {
                            self.save_load.create(*self.modified.borrow());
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
            &mut self.modified.borrow_mut(),
            &mut self.session,
            ctx,
        );
        self.help.show(ctx);
    }
}
