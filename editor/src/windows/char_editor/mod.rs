mod comp_panel;
mod cond_panel;
mod details_panel;
mod structure_edit;
mod variant_panel;

use std::{cell::RefCell, rc::Rc};

use structure_edit::StructureEditor;

use graphemy::{character::*, SaveFile};

use crate::util::{self, modal_body, modal_buttons, GmyWidgets};

/// Representation of a component selection used by component panel and details panel
#[derive(PartialEq)]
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

/// Data used by the character editor
pub struct CharEditor {
    /// The editor ID, used to generate the egui element ID
    pub id: i32,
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
    /// Flag to try closing, showing a confirmation dialog when `modified`
    try_close: bool,
    savefile: Rc<RefCell<SaveFile>>,
    file_modified: Rc<RefCell<bool>>,
    pub focused: bool,
}

impl CharEditor {
    /// Opens a character from the character library if it exists
    pub fn with_char(
        name: &String,
        id: i32,
        savefile: Rc<RefCell<SaveFile>>,
        modified: Rc<RefCell<bool>>,
    ) -> Option<Self> {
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
            try_close: false,
            savefile,
            file_modified: modified,
            focused: false,
        })
    }

    /// Creates an editor window with a new character
    pub fn new(id: i32, sf: Rc<RefCell<SaveFile>>, modified: Rc<RefCell<bool>>) -> Self {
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
            try_close: false,
            savefile: _sf,
            file_modified: modified,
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
    pub fn show(&mut self, ui: &mut egui::Ui) -> bool {
        let mut open = true;
        let mut force_close = false;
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
        // egui::Window::new(format!(
        //     "Editing {}{}",
        //     self.char_name,
        //     if self.modified { " *" } else { "" }
        // ))
        // .id(gui_id)
        // .interactable(!self.try_save)
        // .open(&mut open)
        // .min_width(700.0)
        // .min_height(700.0)
        // .show(ctx, |ui| {
        egui::TopBottomPanel::top(format!("editor_top_panel_{}", self.id)).show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.text_edit_singleline(&mut self.char_name).changed() {
                    self.modified = true;
                };
                variant_panel::show_selector(
                    ui,
                    &mut self.character.variants,
                    &mut self.sel_variant,
                    self.id,
                );
                ui.menu_button("⚙", |ui| {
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
        );

        egui::TopBottomPanel::bottom(format!("editor_bottom_{}", self.id))
            .min_height(25.0)
            .show_inside(ui, |ui| {
                ui.allocate_space((0.0, 5.0).into());
                ui.horizontal(|ui| {
                    if ui.button("Save").clicked() {
                        self.try_save = !self.save(false);
                    }
                    if ui.button("Cancel").clicked() {
                        force_close = true;
                    }
                });
            });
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
        let show_details = ui.available_height() > 300.0 && ui.available_width() > 450.0;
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
            )
        } else {
            None
        };

        self.structure_edit.show(
            ui,
            comp_panel_cmd,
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
        //});
        if !open && self.modified {
            self.try_close = true;
            open = true;
        }
        if self.try_close {
            egui::Modal::new(egui::Id::new(format!("editor_confirm_close_{}", self.id))).show(
                ui.ctx(),
                |ui| {
                    ui.set_max_width(400.0);
                    ui.vertical(|ui| {
                        modal_body(
                            ui,
                            Some(util::ModalIcon::Warn),
                            "There are unsaved changes in this character, save before closing?",
                        );
                        modal_buttons(ui, |ui| {
                            if ui.button("Save").clicked() {
                                self.try_save = !self.save(false);
                                open = self.try_save;
                            }
                            if ui.highlight_button("Cancel").clicked() {
                                self.try_close = false;
                                self.try_save = false;
                            }
                            if ui.alert_button("Discard").clicked() {
                                open = false;
                            }
                        });
                    });
                },
            );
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
                                open = !self.try_close;
                            }
                            if ui.highlight_button("Cancel").clicked() {
                                self.try_close = false;
                                self.try_save = false;
                            }
                            if self.try_close && ui.alert_button("Discard").clicked() {
                                open = false;
                            }
                        });
                    });
                },
            );
        }
        open && !force_close
    }

    /// Saves the character to the library. Returns `false` without saving if the write would overwrite another character
    /// unless `force` is set
    fn save(&mut self, force: bool) -> bool {
        if !force
            && self
                .savefile
                .borrow_mut()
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
                    self.savefile.borrow_mut().characters.rename(
                        self.char_name.clone(),
                        pn,
                        Some(self.character.clone()),
                    );
                } else {
                    self.savefile
                        .borrow_mut()
                        .characters
                        .update(&self.char_name, self.character.clone());
                }
            } else {
                self.savefile
                    .borrow_mut()
                    .characters
                    .insert(self.char_name.clone(), self.character.clone());
            }
            self.prev_name = Some(self.char_name.clone());
            self.modified = false;
            *self.file_modified.borrow_mut() = true;
            true
        }
    }

    /// Sets the `to_top` flag
    // pub fn move_to_top(&mut self, ctx: &egui::Context) {
    //     let gui_id = egui::Id::new(format!("editor_window_{}", self.id));
    //     ctx.move_to_top(egui::LayerId::new(egui::Order::Middle, gui_id));
    // }

    /// Returns the character name
    pub fn title(&self) -> String {
        format!(
            "Editing {}{}",
            self.char_name,
            if self.modified { " *" } else { "" }
        )
    }
}
