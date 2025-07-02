mod comp_panel;
mod cond_panel;
mod details_panel;
mod structure_edit;
mod variant_panel;
use std::{collections::VecDeque, sync::LazyLock};

pub use structure_edit::theme;
mod copy;

use structure_edit::StructureEditor;

use graphemy::character::*;

use crate::{
    file_handle::FileHandle,
    util::{self, modal_body, modal_buttons, CloseHandler, GmyWidgets},
    windows::char_editor::{
        comp_panel::CompPanelCommand, copy::CopyComponent, structure_edit::preview::SubCharCounter,
    },
};

/// Representation of a component selection used by component panel and details panel
#[derive(Debug, Clone, Copy, PartialEq)]
enum SelComponent {
    Component(usize),
    Next(usize),
}

impl SelComponent {
    pub fn idx(&self) -> usize {
        match self {
            SelComponent::Component(idx) => *idx,
            SelComponent::Next(idx) => *idx,
        }
    }
}

type UndoState = (CharDefinition, usize);

/// Data used by the character editor
pub struct CharEditor {
    /// The editor ID, used to generate the egui element ID
    pub id: usize,
    /// The character name
    pub char_name: String,
    /// The local copy of the character definition
    character: CharDefinition,
    /// The previous name of the character, `None` for newly created characters. Used to remove the previous version when renaming characters.
    prev_name: Option<String>,
    /// The index of the currently selected variant
    sel_variant: usize,
    /// The currently selected component in the component panel and details panel
    sel_component: Option<SelComponent>,
    /// The structure editor state
    structure_edit: StructureEditor,
    /// `true` if the character has been modified (currently not properly implemented)
    pub modified: bool,
    /// Flag to try saving, showing a confirmation dialog when overwriting another character
    try_save: bool,
    /// Handles closing the editor
    try_close: CloseHandler,
    /// The savefile to save the character to
    savefile: FileHandle,
    /// undo states
    undo_stack: VecDeque<UndoState>,
    redo_stack: VecDeque<UndoState>,
    /// Whether the window is focused
    pub focused: bool,
}

impl CharEditor {
    /// Opens a character from the character library if it exists
    pub fn with_char(name: &String, id: usize, savefile: FileHandle) -> Option<Self> {
        let character = savefile.borrow().characters.get(name)?.clone();
        let variant = character.variants.first()?;
        let char_bb = variant.structure.get_default_bb().unwrap_or_default();
        let with_base = char_bb.max(&BoundingBox::from_settings(
            &savefile.borrow().settings.main_direction,
            savefile.borrow().settings.char_size,
        ));
        let size = with_base.size();
        let max = size.0.max(size.1) + 1.0;
        let initial_bb = with_base.expand(max * 0.1);
        Some(CharEditor {
            id,
            char_name: name.clone(),
            character: character,
            prev_name: Some(name.clone()),
            sel_variant: 0,
            sel_component: None,
            structure_edit: StructureEditor::new(initial_bb),
            modified: false,
            try_save: false,
            try_close: CloseHandler::new(),
            savefile,
            undo_stack: VecDeque::new(),
            redo_stack: VecDeque::new(),
            focused: false,
        })
    }

    /// Creates an editor window with a new character
    pub fn new(id: usize, sf: FileHandle) -> Self {
        let _sf = sf.clone();
        let savefile = sf.borrow();
        let char_def = CharDefinition::new(&savefile.settings);
        let initial_bb = BoundingBox::from_settings(
            &savefile.settings.main_direction,
            savefile.settings.char_size,
        )
        .expand(savefile.settings.grid_size);
        CharEditor {
            id,
            char_name: "New Character".to_string(),
            character: char_def,
            prev_name: None,
            sel_variant: 0,
            sel_component: None,
            structure_edit: StructureEditor::new(initial_bb),
            modified: false,
            try_save: false,
            try_close: CloseHandler::new(),
            savefile: _sf,
            undo_stack: VecDeque::new(),
            redo_stack: VecDeque::new(),
            focused: false,
        }
    }

    /// Renders the character editor window. This method calls a variety of functions to show all its sections:
    ///
    /// - [comp_panel::show]
    /// - [details_panel::show]
    /// - [variant_panel::show_selector]
    /// - [variant_panel::show_options]
    /// - [StructureEditor::show]
    pub fn show(&mut self, ui: &mut egui::Ui) {
        let comp_names = self
            .character
            .variants
            .get(self.sel_variant)
            .unwrap()
            .structure
            .components
            .iter()
            .map(|comp| comp.tag.clone())
            .collect();

        if self.focused && self.modified {
            ui.ctx().input_mut(|i| {
                if i.consume_shortcut(&egui::KeyboardShortcut::new(
                    egui::Modifiers::COMMAND,
                    egui::Key::S,
                )) {
                    self.try_save = !self.save(false);
                }
            });
        }
        egui::TopBottomPanel::top(format!("editor_top_panel_{}", self.id)).show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                if ui
                    .add(egui::TextEdit::singleline(&mut self.char_name).desired_width(100.0))
                    .changed()
                {
                    self.modified = true;
                };
                variant_panel::show_selector(
                    ui,
                    &mut self.character.variants,
                    &mut self.sel_variant,
                    &mut self.focused,
                    self.id,
                );
                ui.menu_button("⚙", |ui| {
                    self.focused = false;
                    variant_panel::show_options(
                        ui,
                        self.character.variants.get_mut(self.sel_variant).unwrap(),
                        self.id,
                        &mut self.modified,
                    );
                });
                if ui.button("+").clicked() {
                    let mut new_var = self
                        .character
                        .variants
                        .get(self.sel_variant)
                        .unwrap()
                        .clone();
                    new_var.tag = "New Variant".into();
                    self.character.variants.push(new_var);
                    self.modified = true;
                };
            });
        });

        let comp_panel_cmd = comp_panel::show(
            ui,
            &mut self
                .character
                .variants
                .get_mut(self.sel_variant)
                .unwrap()
                .structure,
            self.id,
            &mut self.sel_component,
            &mut self.modified,
            ui.available_width() < 555.0,
        );

        egui::TopBottomPanel::bottom(format!("editor_bottom_{}", self.id))
            .min_height(25.0)
            .show_inside(ui, |ui| {
                ui.allocate_space((0.0, 5.0).into());
                ui.horizontal(|ui| {
                    if ui.button("Save").clicked() {
                        self.try_save = !self.save(false);
                    }
                    if ui
                        .button(if self.modified { "Discard" } else { "Close" })
                        .clicked()
                    {
                        self.try_close.force_close();
                    }
                });
            });

        let details_component = match self.sel_component {
            Some(SelComponent::Component(idx)) => self
                .character
                .variants
                .get_mut(self.sel_variant)
                .unwrap()
                .structure
                .components
                .get_mut(idx)
                .map(details_panel::DetailsComponent::Component),
            Some(SelComponent::Next(idx)) => {
                if let Some(next) = self
                    .character
                    .variants
                    .get_mut(self.sel_variant)
                    .unwrap()
                    .structure
                    .next
                    .get_mut(idx)
                {
                    Some(details_panel::DetailsComponent::Next(
                        &mut next.0,
                        &mut next.1,
                    ))
                } else {
                    None
                }
            }
            None => None,
        };
        let show_details = ui.available_height() > 400.0 && ui.available_width() > 450.0;
        let path_command = if show_details {
            details_panel::show(
                ui,
                self.id,
                details_component,
                &self.sel_component,
                &comp_names,
                &self.savefile.borrow().settings,
                self.structure_edit.snap_increment(),
                &mut self.modified,
                &mut self.focused,
            )
        } else {
            None
        };

        egui::CentralPanel::default().show_inside(ui, |ui| {
            let add_undo_state = self.structure_edit.show(
                ui,
                &comp_panel_cmd,
                path_command,
                &mut self
                    .character
                    .variants
                    .get_mut(self.sel_variant)
                    .unwrap()
                    .structure,
                &mut self.sel_component,
                &self.savefile.borrow().settings,
                self.focused,
                &mut self.modified,
            );
            if add_undo_state {
                self.push_undo(true);
            }
        });
        if let Some(CompPanelCommand::Copy(comp)) = &comp_panel_cmd {
            let counts = SubCharCounter::from(&*self.active_structure());
            if let Ok(copy) = CopyComponent::new(*comp, &self.active_structure(), &counts) {
                if let Ok(copy_text) = ron::ser::to_string(&vec![copy]) {
                    ui.output_mut(|o| o.commands.push(egui::OutputCommand::CopyText(copy_text)))
                }
            };
        }
        if self
            .try_close
            .update(ui, &format!("Character \"{}\"", self.char_name), false)
        {
            if self.save(false) {
                self.try_close.confirm();
            } else {
                self.try_save = true;
            }
        }
        if self.try_save {
            egui::Modal::new(egui::Id::new(format!("editor_confirm_save_{}", self.id))).show(
                ui.ctx(),
                |ui| {
                    ui.vertical(|ui| {
                        modal_body(
                            ui,
                            Some(util::ModalIcon::Warn),
                            format!(
                                "A character definition with the name {} exists, overwrite?",
                                self.char_name
                            ),
                        );
                        modal_buttons(ui, |ui| {
                            if ui.button("Save").clicked() {
                                self.save(true);
                                self.try_save = false;
                                self.try_close.confirm();
                            }
                            if ui.highlight_button("Cancel").clicked() {
                                self.try_close.abort();
                                self.try_save = false;
                            }
                            if matches!(self.try_close, CloseHandler::Wait)
                                && ui.alert_button("Discard").clicked()
                            {
                                self.try_close.confirm();
                            }
                        });
                    });
                },
            );
        };

        // undo/redo handling
        if self.focused && self.structure_edit.is_idle() {
            if ui.input_mut(|i| {
                i.consume_shortcut(&egui::KeyboardShortcut::new(
                    egui::Modifiers::COMMAND,
                    egui::Key::Z,
                ))
            }) {
                if let Some((state, sel_variant)) = self.undo_stack.pop_front() {
                    self.push_redo();
                    self.character = state;
                    self.sel_variant = sel_variant;
                    self.modified = true;
                }
            }
            if ui.input_mut(|i| {
                i.consume_shortcut(&egui::KeyboardShortcut::new(
                    egui::Modifiers::COMMAND,
                    egui::Key::Y,
                ))
            }) {
                if let Some((state, sel_variant)) = self.redo_stack.pop_front() {
                    self.push_undo(false);
                    self.character = state;
                    self.sel_variant = sel_variant;
                    self.modified = true;
                }
            }
        }
    }

    /// pushes onto the undo stack
    /// if clear_redo is false, we came from a redo command and should not clear the redo stack
    fn push_undo(&mut self, clear_redo: bool) {
        if clear_redo {
            self.redo_stack.clear();
        }
        self.undo_stack
            .push_front((self.character.clone(), self.sel_variant));
        while self.undo_stack.len() > 20 {
            self.undo_stack.pop_back();
        }
    }

    /// pushes onto the redo stack
    fn push_redo(&mut self) {
        self.redo_stack
            .push_front((self.character.clone(), self.sel_variant));
        while self.redo_stack.len() > 20 {
            self.redo_stack.pop_back();
        }
    }

    /// Saves the character to the library. Returns `false` without saving if the write would overwrite another character
    /// unless `force` is set
    fn save(&mut self, force: bool) -> bool {
        if !force
            && self
                .savefile
                .borrow()
                .characters
                .contains_key(&self.char_name)
            && self
                .prev_name
                .as_ref()
                .map_or(true, |n| *n != self.char_name)
        {
            false
        } else {
            if let Some(pn) = self.prev_name.as_ref() {
                if *pn != self.char_name {
                    self.savefile.modify(|sf| {
                        sf.characters.rename(
                            self.char_name.clone(),
                            pn,
                            Some(self.character.clone()),
                        )
                    })
                } else {
                    self.savefile.modify(|sf| {
                        sf.characters
                            .update(&self.char_name, self.character.clone())
                    });
                }
            } else {
                self.savefile.modify(|sf| {
                    sf.characters
                        .insert(self.char_name.clone(), self.character.clone());
                });
            }
            self.prev_name = Some(self.char_name.clone());
            self.modified = false;
            true
        }
    }

    fn active_structure(&mut self) -> &mut CharStructure {
        &mut self
            .character
            .variants
            .get_mut(self.sel_variant)
            .unwrap()
            .structure
    }

    /// Returns the character name
    pub fn title(&self) -> String {
        format!(
            "Character: {}{}",
            self.char_name,
            if self.modified { " *" } else { "" }
        )
    }

    /// Starts a closing sequence
    pub fn try_close(&mut self) {
        self.try_close.try_close(self.modified)
    }

    /// Returns `true` if the editor should close
    pub fn should_close(&mut self) -> bool {
        self.try_close.should_close(false)
    }
}

static NAME_REGEX: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"(?P<prefix>.+[^0-9])(?P<num>[0-9]+)").unwrap());

pub(super) fn name_comp(base: &str, components: &Vec<CharComponentSpec>) -> String {
    let names = components
        .iter()
        .map(|comp| comp.tag.clone())
        .collect::<Vec<_>>();
    let mut name = base.to_string();
    let (prefix, mut num) = match NAME_REGEX.captures(&name) {
        Some(cap) => {
            let prefix = cap.name("prefix").unwrap().as_str();
            let num = cap.name("num").unwrap().as_str().parse::<usize>().unwrap();
            (prefix.to_string(), Some(num))
        }
        None => (name.clone(), None),
    };
    while names.contains(&name) {
        num = match num {
            Some(n) => Some(n + 1),
            None => Some(1),
        };
        name = format!("{prefix}{}", num.unwrap());
    }
    name
}
