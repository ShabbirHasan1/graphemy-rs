use std::{
    cell::RefMut,
    path::PathBuf,
    sync::{mpsc, Arc, Mutex},
};

use egui::Widget;
use egui_dock::{DockArea, DockState};
use graphemy::chart::CharacterChart;

use crate::{
    file_handle::FileHandle,
    menu_bar::MenuCommand,
    preferences::{SaveToToml, PREFERENCES},
    side_bar,
    typeset_thread::{TypesetCache, TypesetTask},
    windows::{
        char_editor,
        chart_editor::{self, ChartEditor},
        composer::CharComposer,
        parser_editor::ParserEditor,
        settings_window::SettingsWindow,
        tab::{
            GmyEditorTab, GmyEditorTabType, GmyTabViewer, NamedDockState, StoredDockState,
            TabCommand,
        },
        typeset_editor::TypesetInput,
    },
};

pub struct EditState {
    /// The currently edited file
    file: FileHandle,
    /// The character selection sidebar
    side_bar: side_bar::SideBar,
    /// The docking area state
    dock_state: egui_dock::DockState<GmyEditorTab>,
    /// The next character editor id
    editor_counter: usize,
    /// Handle to send data to the typesetter thread
    typeset_tasks: mpsc::SyncSender<TypesetTask>,
    /// The cache of typesetting results
    typeset_cache: Arc<Mutex<TypesetCache>>,
    /// Data for the save layout modal
    layout_save_name: Option<String>,
}

impl EditState {
    pub fn show(&mut self, ctx: &egui::Context, menu_cmd: Option<MenuCommand>) {
        let open_char_cmd = self.side_bar.update(&self.file, ctx);
        if let Some(cmd) = open_char_cmd {
            match cmd {
                side_bar::OpenCharCmd::New => {
                    let ce = GmyEditorTab::CharEditor(char_editor::CharEditor::new(
                        self.editor_counter,
                        self.file.clone(),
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
                        self.file.clone(),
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
                    let sf_clone = self.file.clone();
                    let char_copy = self
                        .file
                        .borrow()
                        .characters
                        .get(&name)
                        .map(|ch| ch.clone());
                    if let Some(ch) = char_copy {
                        let new_name = name + " copy";
                        self.file.modify(|sf| {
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
                    self.file.modify(|sf| {
                        sf.characters.remove(&name);
                    });
                }
                side_bar::OpenCharCmd::AddCategory(name) => {
                    self.file.modify(|sf| sf.characters.add_category(name));
                }
                side_bar::OpenCharCmd::RemoveCategory(name) => {
                    self.file.modify(|sf| sf.characters.remove_category(&name));
                }
                side_bar::OpenCharCmd::MoveToCategory { ch, old, new, idx } => {
                    self.file.modify(|sf| {
                        sf.characters.move_char(
                            &ch,
                            old.as_ref().map(|s| s.as_str()),
                            new.as_ref().map(|s| s.as_str()),
                            idx,
                        )
                    });
                }
                side_bar::OpenCharCmd::MoveCategory(name, idx) => {
                    self.file
                        .modify(|sf| sf.characters.move_category(&name, idx));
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
                            ParserEditor::new(self.file.clone()),
                        )]);
                    } else {
                        self.dock_state
                            .push_to_focused_leaf(GmyEditorTab::ParserEditor(ParserEditor::new(
                                self.file.clone(),
                            )));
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
                            SettingsWindow::new(self.file.clone()),
                        )]);
                    } else {
                        self.dock_state.push_to_focused_leaf(GmyEditorTab::Settings(
                            SettingsWindow::new(self.file.clone()),
                        ));
                    }
                }
            }
            Some(MenuCommand::OpenTypesetter) => {
                let next_typesetter = (1..)
                    .find(|idx| {
                        !self
                            .typeset_inputs()
                            .iter()
                            .find(|(i_idx, _)| idx == i_idx)
                            .is_some()
                            || !self.typeset_previews().contains(idx)
                    })
                    .unwrap_or(0);
                let (input, preview) = TypesetInput::new(
                    next_typesetter,
                    self.typeset_tasks.clone(),
                    self.typeset_cache.clone(),
                    &self.file.borrow().settings,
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
                    if let Some((name, chart)) = self
                        .file
                        .borrow()
                        .charts
                        .get(idx - chart_editor::ChartEditor::ID_OFFSET)
                    {
                        let (edit, preview) = ChartEditor::new(
                            idx,
                            chart.clone(),
                            name.clone(),
                            self.typeset_tasks.clone(),
                            self.typeset_cache.clone(),
                            self.file.clone(),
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
                }
            }
            Some(MenuCommand::NewChart(w, h)) => {
                self.file.modify(|sf| {
                    sf.charts
                        .push(("New Chart".to_string(), CharacterChart::new(w, h)));
                });
                let (name, chart) = self.file.borrow().charts.last().unwrap().clone();
                let idx =
                    self.file.borrow().charts.len() - 1 + chart_editor::ChartEditor::ID_OFFSET;
                let (edit, preview) = ChartEditor::new(
                    idx,
                    chart.clone(),
                    name.clone(),
                    self.typeset_tasks.clone(),
                    self.typeset_cache.clone(),
                    self.file.clone(),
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
            Some(MenuCommand::OpenComposer) => {
                let (cmp, preview) = CharComposer::new(
                    0,
                    self.file.clone(),
                    self.typeset_tasks.clone(),
                    self.typeset_cache.clone(),
                );
                self.dock_state
                    .push_to_focused_leaf(GmyEditorTab::Composer(cmp));
                self.dock_state
                    .push_to_focused_leaf(GmyEditorTab::TypesetPreview(preview));
            }
            Some(MenuCommand::SaveLayout) => {
                self.layout_save_name = Some(String::new());
            }
            Some(MenuCommand::LoadLayout(path)) => {
                if let Some(layout) = NamedDockState::load(&path) {
                    let (state, editor_count) = StoredDockState::from(layout).restore(
                        self.file.clone(),
                        self.typeset_tasks.clone(),
                        self.typeset_cache.clone(),
                    );
                    self.dock_state = state;
                    self.editor_counter = editor_count;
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
                self.file.modify(|sf| {
                    sf.charts
                        .remove(idx - crate::windows::chart_editor::ChartEditor::ID_OFFSET);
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
        if let Some(name) = &mut self.layout_save_name {
            let mut save = false;
            let mut cancel = false;
            egui::Modal::new(egui::Id::new("layout_save")).show(ctx, |ui| {
                ui.set_max_width(400.0);
                egui::TextEdit::singleline(name)
                    .desired_width(ui.available_width())
                    .ui(ui);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                    if ui.button("Save").clicked() {
                        save = true;
                    }
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                })
            });
            if save {
                StoredDockState::from(&self.dock_state)
                    .named(self.layout_save_name.take().unwrap())
                    .save();
            } else if cancel {
                self.layout_save_name = None;
            }
        }
    }

    pub fn new(
        file: FileHandle,
        typeset_tasks: mpsc::SyncSender<TypesetTask>,
        typeset_cache: Arc<Mutex<TypesetCache>>,
    ) -> Self {
        let (dock_state, editor_counter) = if let Ok(layout) =
            ron::de::from_str::<StoredDockState>(&file.borrow().editor_layout)
        {
            layout.restore(file.clone(), typeset_tasks.clone(), typeset_cache.clone())
        } else {
            (DockState::new(vec![]), 0)
        };
        Self {
            file,
            side_bar: side_bar::SideBar::default(),
            dock_state,
            editor_counter,
            typeset_tasks,
            typeset_cache,
            layout_save_name: None,
        }
    }

    /// Returns a Vec of ids and current content of typeset input panels
    pub fn typeset_inputs(&self) -> Vec<(usize, String)> {
        self.dock_state
            .iter_all_tabs()
            .filter_map(|(_, tab)| match tab {
                GmyEditorTab::TypesetInput(ti) => Some((ti.id, ti.get_text())),
                _ => None,
            })
            .collect()
    }

    /// Returns a Vec of ids of current typeset preview panels
    pub fn typeset_previews(&self) -> Vec<usize> {
        self.dock_state
            .iter_all_tabs()
            .filter_map(|(_, tab)| match tab {
                GmyEditorTab::TypesetPreview(tp) => Some(tp.id),
                _ => None,
            })
            .collect()
    }

    /// Returns a vec of ids and names of currently open charts
    pub fn charts(&self) -> Vec<(usize, String)> {
        self.file
            .borrow()
            .charts
            .iter()
            .enumerate()
            .map(|(idx, (name, _))| (idx, name.clone()))
            .collect()
    }

    /// Returns true if any windows have unsaved changes
    pub fn modified_windows(&self) -> bool {
        !self
            .dock_state
            .iter_all_tabs()
            .all(|(_, tab)| tab.can_close())
    }

    /// Returns true if the file has unsaved changes
    pub fn modified(&self) -> bool {
        self.file.modified()
    }

    pub fn handle(&self) -> &FileHandle {
        &self.file
    }

    pub fn file_name_mut(&self) -> RefMut<Option<PathBuf>> {
        self.file.file_name_mut()
    }

    /// Stores the current layout to the save file
    pub fn store_layout(&mut self) {
        self.file.modify(|sf| {
            sf.editor_layout =
                ron::ser::to_string(&StoredDockState::from(&self.dock_state)).unwrap_or_default()
        });
    }
}
