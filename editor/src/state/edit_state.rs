use std::{
    cell::RefMut,
    path::PathBuf,
    sync::{mpsc, Arc, Mutex},
};

use egui::Widget;
use egui_dock::{DockArea, DockState};
use graphemy::{
    character::{CharDefinition, CharLibNode, InsertPosition},
    chart::CharacterChart,
    parsing::ParsedCharacter,
};

use crate::{
    file_handle::FileHandle,
    menu_bar::MenuCommand,
    preferences::{SaveToToml, PREFERENCES},
    side_bar,
    typeset_thread::{TypesetCache, TypesetTask},
    util::unique_name,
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
    composer_counter: usize,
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
        for cmd in open_char_cmd {
            match cmd {
                side_bar::OpenCharCmd::NewChar(mut path) => {
                    let name = {
                        let library = &self.handle().borrow().characters;
                        unique_name("New Character", |name| {
                            !library.contains_key(&name.to_string())
                        })
                    };
                    path.push(name.clone());
                    println!("adding new char {path:?}");
                    let val = CharDefinition::new(&self.handle().borrow().settings);
                    self.handle().modify(|sf| {
                        let _ = sf
                            .characters
                            .insert((&path).into(), &InsertPosition::First, val);
                    });
                    let node = CharLibNode::Character(name);
                    self.open_char(&node);
                }
                side_bar::OpenCharCmd::NewCompound(mut path) => {
                    let name = {
                        let library = &self.handle().borrow().characters;
                        unique_name("New Compound", |name| {
                            !library.contains_key(&name.to_string())
                        })
                    };
                    path.push(name.clone());
                    self.handle().modify(|sf| {
                        let _ = sf.characters.insert_compound(
                            (&path).into(),
                            &InsertPosition::First,
                            ParsedCharacter::from(String::new()),
                        );
                    });
                    let node = CharLibNode::Compound(name);
                    self.open_char(&node);
                }
                side_bar::OpenCharCmd::Open(path) => {
                    let reference = self
                        .handle()
                        .borrow()
                        .characters
                        .get_path((&path).into())
                        .cloned();
                    if let Some(reference) = reference {
                        self.open_char(&reference);
                    }
                }
                side_bar::OpenCharCmd::Copy(path) => {
                    let name = path.last().cloned().unwrap_or_default();
                    let base_name = name + " copy";
                    let new_name = unique_name(&base_name, |name| {
                        !self
                            .file
                            .borrow()
                            .characters
                            .contains_key(&name.to_string())
                    });
                    let mut new_path = path.clone();
                    new_path.last_mut().map(|name| *name = new_name);
                    let mut char_ref = None;
                    self.file.modify(|sf| {
                        if let Ok(reference) =
                            sf.characters.duplicate((&path).into(), (&new_path).into())
                        {
                            char_ref = Some(reference.clone());
                        }
                    });
                    if let Some(reference) = char_ref {
                        self.open_char(&reference);
                    }
                }
                side_bar::OpenCharCmd::Delete(path) => {
                    let mut removed_node = None;
                    self.file.modify(|sf| {
                        if let Ok(node) = sf.characters.remove_path((&path).into()) {
                            removed_node = Some(node)
                        }
                    });
                    match removed_node {
                        Some(CharLibNode::Character(name)) => {
                            let dummy = GmyEditorTab::dummy(GmyEditorTabType::CharEditor, name);
                            self.dock_state
                                .iter_all_tabs_mut()
                                .find(|(_, tab)| **tab == dummy)
                                .map(|(_, tab)| tab.force_close());
                        }
                        Some(CharLibNode::Compound(name)) => {
                            let dummy = GmyEditorTab::dummy(
                                GmyEditorTabType::Composer,
                                format!("0:{name}"),
                            );
                            self.dock_state
                                .iter_all_tabs_mut()
                                .find(|(_, tab)| **tab == dummy)
                                .map(|(_, tab)| tab.force_close());
                        }
                        _ => {}
                    }
                }
                side_bar::OpenCharCmd::NewCategory(path) => {
                    let name = unique_name("New Category", |name| {
                        !self
                            .file
                            .borrow()
                            .characters
                            .get_path(
                                (&path
                                    .iter()
                                    .map(|s| s.to_string())
                                    .chain(std::iter::once(name.to_string()))
                                    .collect::<Vec<_>>())
                                    .into(),
                            )
                            .is_some()
                    });
                    self.file.modify(|sf| {
                        let _ = sf.characters.add_category((&path).into(), name);
                    });
                }
                side_bar::OpenCharCmd::RenameCategory(path, new_name) => {
                    let new_path = path
                        .iter()
                        .map(|s| s.to_string())
                        .chain(std::iter::once(new_name.clone()))
                        .collect::<Vec<_>>();
                    let path_ok = self
                        .file
                        .borrow()
                        .characters
                        .get_path((&new_path).into())
                        .is_none();
                    if path_ok {
                        self.file.modify(|sf| {
                            sf.characters.get_path_mut((&path).into()).map(|node| {
                                if let CharLibNode::Category(name, _) = node {
                                    *name = new_name;
                                }
                            });
                        });
                    }
                }
                side_bar::OpenCharCmd::Drag(drag) => {
                    let mut insert_pos = match drag.position {
                        egui_ltreeview::DirPosition::First => InsertPosition::First,
                        egui_ltreeview::DirPosition::Last => InsertPosition::Last,
                        egui_ltreeview::DirPosition::Before(path) => {
                            if let Some(name) = path.into_iter().last() {
                                InsertPosition::Before(name)
                            } else {
                                InsertPosition::Last
                            }
                        }
                        egui_ltreeview::DirPosition::After(path) => {
                            if let Some(name) = path.into_iter().last() {
                                InsertPosition::After(name)
                            } else {
                                InsertPosition::Last
                            }
                        }
                    };
                    // for some reason paths are sometimes duplicated, so the list is deduplicated here
                    let mut source = drag.source.clone();
                    source.dedup();
                    for src in &source {
                        self.file.modify(|sf| {
                            if let Some(orig_node) = sf.characters.get_path(src.into()).cloned() {
                                if let Ok(_) = sf.characters.move_path(
                                    src.into(),
                                    (&drag.target).into(),
                                    &insert_pos,
                                ) {
                                    insert_pos = InsertPosition::After(orig_node.name().to_string())
                                }
                            }
                        });
                    }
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
            Some(MenuCommand::SaveLayout) => {
                self.layout_save_name = Some(String::new());
            }
            Some(MenuCommand::LoadLayout(path)) => {
                if let Some(layout) = NamedDockState::load(&path) {
                    let (state, editor_count, composer_count) = StoredDockState::from(layout)
                        .restore(
                            self.file.clone(),
                            self.typeset_tasks.clone(),
                            self.typeset_cache.clone(),
                        );
                    self.dock_state = state;
                    self.editor_counter = editor_count;
                    self.composer_counter = composer_count;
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
        let (dock_state, editor_counter, composer_counter) = if let Ok(layout) =
            ron::de::from_str::<StoredDockState>(&file.borrow().editor_layout)
        {
            layout.restore(file.clone(), typeset_tasks.clone(), typeset_cache.clone())
        } else {
            (DockState::new(vec![]), 0, 0)
        };
        Self {
            file,
            side_bar: side_bar::SideBar::default(),
            dock_state,
            editor_counter,
            composer_counter,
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

    fn open_char(&mut self, reference: &CharLibNode) {
        match reference {
            CharLibNode::Character(name) => {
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
            CharLibNode::Compound(name) => {
                if let Some(idx) = self.dock_state.find_tab(&GmyEditorTab::dummy(
                    GmyEditorTabType::Composer,
                    format!("0:{name}"),
                )) {
                    self.dock_state.set_active_tab(idx);
                } else if let Some((cmp, preview)) = CharComposer::open(
                    self.composer_counter,
                    name.clone(),
                    self.file.clone(),
                    self.typeset_tasks.clone(),
                    self.typeset_cache.clone(),
                ) {
                    self.composer_counter += 1;
                    if PREFERENCES
                        .read()
                        .map(|prefs| prefs.behavior.open_in_window.composer)
                        .unwrap_or_default()
                    {
                        self.dock_state.add_window(vec![
                            GmyEditorTab::TypesetPreview(preview),
                            GmyEditorTab::Composer(cmp),
                        ]);
                    } else {
                        self.dock_state
                            .push_to_focused_leaf(GmyEditorTab::TypesetPreview(preview));
                        self.dock_state
                            .push_to_focused_leaf(GmyEditorTab::Composer(cmp));
                    }
                }
            }
            _ => {}
        }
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
