use eframe::App;
use egui::FontData;
use egui_dock::{DockArea, DockState};
use graphemy::chart::CharacterChart;
use std::{
    num::NonZeroUsize,
    path,
    sync::{mpsc, Arc, Mutex},
    thread,
};

use crate::{
    file_handle::FileHandle,
    menu_bar::{self, MenuCommand},
    preferences::PREFERENCES,
    session, side_bar,
    typeset_thread::{typeset_thread, TypesetCache, TypesetTask},
    windows::{
        char_editor,
        chart_editor::{self, ChartEditor},
        help_window,
        parser_editor::ParserEditor,
        preferences_window::PreferencesWindow,
        save_load,
        settings_window::SettingsWindow,
        tab::{GmyEditorTab, GmyEditorTabType, GmyTabViewer, TabCommand},
        typeset_editor::TypesetInput,
    },
};

/// The main window data, this contains all the state data used by the graphemy GUI
pub struct MainWindow {
    /// The currently opened file, if any
    cur_file: Option<FileHandle>,
    /// The name of the current file, if it is not a new file
    cur_filename: Option<path::PathBuf>,
    /// The save/load state of the program
    save_load: save_load::SaveLoadState,
    /// The character selection side bar state
    side_bar: side_bar::SideBar,
    /// The docking area state
    dock_state: DockState<GmyEditorTab>,
    /// Handle to send data to the typesetter thread
    typeset_tasks: mpsc::SyncSender<TypesetTask>,
    /// Handle to the channel used by the typesetter to receive data, removed when the typesetter thread starts up
    typeset_recv: Option<mpsc::Receiver<TypesetTask>>,
    /// The cache of typesetting results
    typeset_cache: Arc<Mutex<TypesetCache>>,
    /// The help window state
    help: help_window::HelpWindow,
    /// The preferences window state
    preferences: PreferencesWindow,
    /// The number of editors created, used to give each a unique egui ID
    editor_counter: i32,
    /// Whether this is the first frame
    startup: bool,
    /// State persisted across sessions
    session: session::SessionState,
}

impl Default for MainWindow {
    fn default() -> MainWindow {
        let (tasks_send, tasks_recv) = mpsc::sync_channel(1);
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
            help: help_window::HelpWindow::new(),
            preferences: PreferencesWindow::new(),
            editor_counter: 0,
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
            fonts.font_data.insert(
                "dejavumono_bold".to_string(),
                std::sync::Arc::new(FontData::from_static(include_bytes!(
                    "../fonts/DejaVuSansMono-Bold.ttf"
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
            fonts.families.insert(
                egui::FontFamily::Name("dejavumono_bold".into()),
                vec!["dejavumono_bold".to_string()],
            );

            ctx.set_fonts(fonts);
            ctx.set_zoom_factor(PREFERENCES.read().unwrap().style.zoom);

            self.session = session::SessionState::load();

            let recv = self.typeset_recv.take().unwrap();
            let cache = self.typeset_cache.clone();
            let typeset_ctx = ctx.clone();
            thread::spawn(move || typeset_thread(recv, cache, typeset_ctx));
        }
        ctx.set_visuals(PREFERENCES.read().unwrap().style.make_egui());
        let mut typeset_inputs = Vec::new();
        let mut typeset_previews = Vec::new();
        self.dock_state
            .iter_all_tabs()
            .for_each(|(_, tab)| match tab {
                GmyEditorTab::TypesetInput(ti) => typeset_inputs.push((ti.id, ti.get_text())),
                GmyEditorTab::TypesetPreview(tp) => typeset_previews.push(tp.id),
                _ => {}
            });
        let charts = self
            .cur_file
            .as_ref()
            .map(|sf| {
                sf.borrow()
                    .charts
                    .iter()
                    .map(|(name, _)| name.clone())
                    .collect()
            })
            .unwrap_or_default();
        let modified_windows = !self
            .dock_state
            .iter_all_tabs()
            .all(|(_, tab)| tab.can_close());
        let menu_cmd = menu_bar::show(
            &mut self.cur_file,
            &mut self.cur_filename,
            &mut self.save_load,
            &typeset_inputs,
            charts,
            &mut self.help,
            &mut self.preferences,
            &self.session,
            modified_windows,
            ctx,
        );
        match &mut self.cur_file {
            Some(savefile) => {
                let open_char_cmd = self.side_bar.update(savefile, ctx);
                if let Some(cmd) = open_char_cmd {
                    match cmd {
                        side_bar::OpenCharCmd::New => {
                            let ce = GmyEditorTab::CharEditor(char_editor::CharEditor::new(
                                self.editor_counter,
                                savefile.clone(),
                            ));
                            if PREFERENCES
                                .read()
                                .map(|prefs| prefs.behavior.open_in_window.char_edit)
                                .unwrap_or_default()
                            {
                                self.dock_state.add_window(vec![ce]);
                            } else {
                                self.dock_state.push_to_focused_leaf(ce);
                            }
                        }
                        side_bar::OpenCharCmd::Existing(name) => {
                            if let Some(idx) = self.dock_state.find_tab(&GmyEditorTab::dummy(
                                GmyEditorTabType::CharEditor,
                                name.clone(),
                            )) {
                                self.dock_state.set_active_tab(idx);
                            } else if let Some(ed) = char_editor::CharEditor::with_char(
                                &name,
                                self.editor_counter,
                                savefile.clone(),
                            ) {
                                if PREFERENCES
                                    .read()
                                    .map(|prefs| prefs.behavior.open_in_window.char_edit)
                                    .unwrap_or_default()
                                {
                                    self.dock_state
                                        .add_window(vec![GmyEditorTab::CharEditor(ed)]);
                                } else {
                                    self.dock_state
                                        .push_to_focused_leaf(GmyEditorTab::CharEditor(ed));
                                }
                            }
                        }
                        side_bar::OpenCharCmd::Copy(name) => {
                            let sf_clone = savefile.clone();
                            let char_copy =
                                savefile.borrow().characters.get(&name).map(|ch| ch.clone());
                            if let Some(ch) = char_copy {
                                let new_name = name + " copy";
                                savefile.modify(|sf| {
                                    sf.characters.insert(new_name.clone(), ch);
                                });
                                if let Some(ed) = char_editor::CharEditor::with_char(
                                    &new_name,
                                    self.editor_counter,
                                    sf_clone,
                                ) {
                                    if PREFERENCES
                                        .read()
                                        .map(|prefs| prefs.behavior.open_in_window.char_edit)
                                        .unwrap_or_default()
                                    {
                                        self.dock_state
                                            .add_window(vec![GmyEditorTab::CharEditor(ed)]);
                                    } else {
                                        self.dock_state
                                            .push_to_focused_leaf(GmyEditorTab::CharEditor(ed));
                                    }
                                }
                            }
                        }
                        side_bar::OpenCharCmd::Delete(name) => {
                            savefile.modify(|sf| {
                                sf.characters.remove(&name);
                            });
                        }
                        side_bar::OpenCharCmd::AddCategory(name) => {
                            savefile.modify(|sf| sf.characters.add_category(name));
                        }
                        side_bar::OpenCharCmd::RemoveCategory(name) => {
                            savefile.modify(|sf| sf.characters.remove_category(&name));
                        }
                        side_bar::OpenCharCmd::MoveToCategory { ch, old, new, idx } => {
                            savefile.modify(|sf| {
                                sf.characters.move_char(
                                    &ch,
                                    old.as_ref().map(|s| s.as_str()),
                                    new.as_ref().map(|s| s.as_str()),
                                    idx,
                                )
                            });
                        }
                        side_bar::OpenCharCmd::MoveCategory(name, idx) => {
                            savefile.modify(|sf| sf.characters.move_category(&name, idx));
                        }
                    }
                    self.editor_counter += 1;
                }
                match menu_cmd {
                    Some(MenuCommand::OpenParser) => {
                        if let Some(idx) = self.dock_state.find_tab(&GmyEditorTab::dummy(
                            GmyEditorTabType::ParserEditor,
                            "".to_string(),
                        )) {
                            self.dock_state.set_active_tab(idx);
                        } else {
                            if PREFERENCES
                                .read()
                                .map(|prefs| prefs.behavior.open_in_window.parser_edit)
                                .unwrap_or_default()
                            {
                                self.dock_state.add_window(vec![GmyEditorTab::ParserEditor(
                                    ParserEditor::new(savefile.clone()),
                                )]);
                            } else {
                                self.dock_state
                                    .push_to_focused_leaf(GmyEditorTab::ParserEditor(
                                        ParserEditor::new(savefile.clone()),
                                    ));
                            }
                        }
                    }
                    Some(MenuCommand::OpenSettings) => {
                        if let Some(idx) = self.dock_state.find_tab(&GmyEditorTab::dummy(
                            GmyEditorTabType::Settings,
                            "".to_string(),
                        )) {
                            self.dock_state.set_active_tab(idx);
                        } else {
                            if PREFERENCES
                                .read()
                                .map(|prefs| prefs.behavior.open_in_window.settings)
                                .unwrap_or_default()
                            {
                                self.dock_state.add_window(vec![GmyEditorTab::Settings(
                                    SettingsWindow::new(savefile.clone()),
                                )]);
                            } else {
                                self.dock_state.push_to_focused_leaf(GmyEditorTab::Settings(
                                    SettingsWindow::new(savefile.clone()),
                                ));
                            }
                        }
                    }
                    Some(MenuCommand::OpenTypesetter) => {
                        let next_typesetter = (1..)
                            .find(|idx| {
                                !typeset_inputs
                                    .iter()
                                    .find(|(i_idx, _)| idx == i_idx)
                                    .is_some()
                                    || !typeset_previews.contains(idx)
                            })
                            .unwrap_or(0);
                        let (input, preview) = TypesetInput::new(
                            next_typesetter,
                            self.typeset_tasks.clone(),
                            self.typeset_cache.clone(),
                            &savefile.borrow().settings,
                        );
                        if PREFERENCES
                            .read()
                            .map(|prefs| prefs.behavior.open_in_window.typeset)
                            .unwrap_or_default()
                        {
                            self.dock_state.add_window(vec![
                                GmyEditorTab::TypesetPreview(preview),
                                GmyEditorTab::TypesetInput(input),
                            ]);
                        } else {
                            self.dock_state
                                .push_to_focused_leaf(GmyEditorTab::TypesetPreview(preview));
                            self.dock_state
                                .push_to_focused_leaf(GmyEditorTab::TypesetInput(input));
                        }
                    }
                    Some(MenuCommand::FocusTypesetter(idx)) => {
                        if let Some(tab_idx) = self.dock_state.find_tab(&GmyEditorTab::dummy(
                            GmyEditorTabType::TypesetPreview,
                            idx.to_string(),
                        )) {
                            self.dock_state.set_active_tab(tab_idx);
                        }
                        if let Some(tab_idx) = self.dock_state.find_tab(&GmyEditorTab::dummy(
                            GmyEditorTabType::TypesetInput,
                            idx.to_string(),
                        )) {
                            self.dock_state.set_active_tab(tab_idx);
                        }
                    }
                    Some(MenuCommand::OpenChart(idx)) => {
                        let mut open = false;
                        if let Some(tab_idx) = self.dock_state.find_tab(&GmyEditorTab::dummy(
                            GmyEditorTabType::ChartEditor,
                            idx.to_string(),
                        )) {
                            self.dock_state.set_active_tab(tab_idx);
                            open = true;
                        }
                        if let Some(tab_idx) = self.dock_state.find_tab(&GmyEditorTab::dummy(
                            GmyEditorTabType::TypesetPreview,
                            idx.to_string(),
                        )) {
                            self.dock_state.set_active_tab(tab_idx);
                            open = true;
                        }
                        if !open {
                            if let Some((name, chart)) =
                                savefile.borrow().charts.get(idx - chart_editor::ID_OFFSET)
                            {
                                let (edit, preview) = ChartEditor::new(
                                    idx,
                                    chart.clone(),
                                    name.clone(),
                                    self.typeset_tasks.clone(),
                                    self.typeset_cache.clone(),
                                    savefile.clone(),
                                );
                                if PREFERENCES
                                    .read()
                                    .map(|prefs| prefs.behavior.open_in_window.chart)
                                    .unwrap_or_default()
                                {
                                    self.dock_state.add_window(vec![
                                        GmyEditorTab::TypesetPreview(preview),
                                        GmyEditorTab::ChartEditor(edit),
                                    ]);
                                } else {
                                    self.dock_state.push_to_focused_leaf(
                                        GmyEditorTab::TypesetPreview(preview),
                                    );
                                    self.dock_state
                                        .push_to_focused_leaf(GmyEditorTab::ChartEditor(edit));
                                }
                            }
                        }
                    }
                    Some(MenuCommand::NewChart(w, h)) => {
                        savefile.modify(|sf| {
                            sf.charts
                                .push(("New Chart".to_string(), CharacterChart::new(w, h)));
                        });
                        let (name, chart) = savefile.borrow().charts.last().unwrap().clone();
                        let idx = savefile.borrow().charts.len() - 1 + chart_editor::ID_OFFSET;
                        let (edit, preview) = ChartEditor::new(
                            idx,
                            chart.clone(),
                            name.clone(),
                            self.typeset_tasks.clone(),
                            self.typeset_cache.clone(),
                            savefile.clone(),
                        );
                        if PREFERENCES
                            .read()
                            .map(|prefs| prefs.behavior.open_in_window.chart)
                            .unwrap_or_default()
                        {
                            self.dock_state.add_window(vec![
                                GmyEditorTab::TypesetPreview(preview),
                                GmyEditorTab::ChartEditor(edit),
                            ]);
                        } else {
                            self.dock_state
                                .push_to_focused_leaf(GmyEditorTab::TypesetPreview(preview));
                            self.dock_state
                                .push_to_focused_leaf(GmyEditorTab::ChartEditor(edit));
                        }
                    }
                    None => {}
                }
                let mut deleted_chart = None;
                match self
                    .dock_state
                    .iter_all_tabs_mut()
                    .filter_map(|(_, tab)| tab.get_command())
                    .next()
                {
                    Some(TabCommand::DeleteChart(idx)) => {
                        savefile.modify(|sf| {
                            sf.charts
                                .remove(idx - crate::windows::chart_editor::ID_OFFSET);
                        });
                        deleted_chart = Some(idx);
                    }
                    _ => {}
                }
                // if a chart was deleted, shift the ids of other charts
                if let Some(idx) = deleted_chart {
                    self.dock_state
                        .iter_all_tabs_mut()
                        .for_each(|(_, tab)| match tab {
                            GmyEditorTab::ChartEditor(ce) => {
                                if ce.id > idx {
                                    ce.id -= 1
                                }
                            }
                            GmyEditorTab::TypesetPreview(tp) => {
                                if tp.id > idx {
                                    tp.id -= 1
                                }
                            }
                            _ => {}
                        });
                }
                egui::CentralPanel::default().show(ctx, |ui| {
                    // unfocus all tabs since we can't be sure what tab might have been focused before
                    self.dock_state
                        .iter_all_tabs_mut()
                        .for_each(|(_, tab)| tab.unfocus());
                    // tell the focused tab it's focused
                    self.dock_state
                        .find_active_focused()
                        .map(|(_, tab)| tab.focus());
                    DockArea::new(&mut self.dock_state)
                        .style(egui_dock::Style::from_egui(ctx.style().as_ref()))
                        .show_leaf_close_all_buttons(false)
                        .show_inside(ui, &mut GmyTabViewer::default());
                });
            }
            None => {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                        ui.heading("no file open");
                        if ui.button("New").clicked() {
                            self.save_load.create(
                                self.cur_file
                                    .as_ref()
                                    .map(|sf| sf.modified())
                                    .unwrap_or(false),
                                modified_windows,
                            );
                        }
                        if ui.button("Open").clicked() {
                            self.save_load.load(
                                Some(self.session.recent_path().into()),
                                false,
                                modified_windows,
                                ctx,
                            );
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
            if self.cur_file.is_some() {
                self.save_load.save()
            }
        }

        if ctx.input(|i| i.viewport().close_requested()) {
            if !self.save_load.try_close(
                self.cur_file
                    .as_ref()
                    .map(|sf| sf.modified())
                    .unwrap_or_default(),
                modified_windows,
                &mut self.cur_filename,
                true,
            ) {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            }
        }

        self.save_load.show(
            &mut self.cur_file,
            &mut self.cur_filename,
            &mut self.session,
            &self.typeset_tasks,
            &self.typeset_cache,
            &mut self.dock_state,
            &mut self.editor_counter,
            ctx,
        );
        self.help.show(ctx);
        self.preferences.show(ctx);
    }
}
