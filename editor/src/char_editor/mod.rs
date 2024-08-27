mod comp_panel;
mod cond_panel;
mod details_panel;
mod structure_edit;
mod variant_panel;

use structure_edit::StructureEditor;

use graphemy::character::*;
use graphemy::settings::FileSettings;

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
    id: i32,
    /// The character name
    char_name: String,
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
    modified: bool,
    /// Flag to try saving, showing a confirmation dialog when overwriting another character
    try_save: bool,
    /// Flag to try closing, showing a confirmation dialog when `modified`
    try_close: bool,
}

impl CharEditor {
    /// Opens a character from the character library if it exists
    pub fn with_char(
        name: &String,
        library: &CharLibrary,
        settings: &FileSettings,
        id: i32,
    ) -> Option<Self> {
        let character = library.get(name)?;
        let variant = character.variants.get(0)?;
        let initial_bb = if let Ok(resolved) = variant.structure.resolve_bb(None) {
            let with_base = resolved.bb.max(&BoundingBox::from_settings(
                &settings.main_direction,
                settings.char_size,
            ));
            let size = with_base.size();
            let max = size.0.max(size.1) + 1.0;
            with_base.expand(max * 0.1)
        } else {
            BoundingBox::default().expand(10.0)
        };
        Some(CharEditor {
            id,
            char_name: name.clone(),
            character: character.clone(),
            prev_name: Some(name.clone()),
            sel_variant: 0,
            sel_component: None,
            structure_edit: StructureEditor::new(initial_bb),
            modified: false,
            try_save: false,
            try_close: false,
        })
    }

    /// Creates an editor window with a new character
    pub fn new(id: i32, settings: &FileSettings) -> Self {
        let char_def = CharDefinition::new(settings);
        let initial_bb = BoundingBox::from_settings(&settings.main_direction, settings.char_size)
            .expand(settings.grid_size);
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
        }
    }

    /// Renders the character editor window. This method calls a variety of functions to show all its sections:
    ///
    /// - [comp_panel::show]
    /// - [details_panel::show]
    /// - [variant_panel::show_selector]
    /// - [variant_panel::show_options]
    /// - [StructureEditor::show]
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        library: &mut CharLibrary,
        settings: &FileSettings,
        project_modified: &mut bool,
    ) -> bool {
        let mut open = true;
        let mut force_close = false;
        let gui_id = egui::Id::new(format!("editor_window_{}", self.id));
        let focused = ctx.top_layer_id() == Some(egui::LayerId::new(egui::Order::Middle, gui_id));
        if focused && self.modified {
            ctx.input_mut(|i| {
                if i.consume_shortcut(&egui::KeyboardShortcut::new(
                    egui::Modifiers::COMMAND,
                    egui::Key::S,
                )) {
                    self.try_save = !self.save(library, false, project_modified);
                }
            });
        }
        egui::Window::new(format!(
            "Editing {}{}",
            self.char_name,
            if self.modified { " *" } else { "" }
        ))
        .id(gui_id)
        .interactable(!self.try_save)
        .open(&mut open)
        .min_width(700.0)
        .min_height(700.0)
        .show(ctx, |ui| {
            egui::TopBottomPanel::top(format!("editor_top_panel_{}", self.id)).show_inside(
                ui,
                |ui| {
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
                },
            );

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
                            self.try_save = !self.save(library, false, project_modified);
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
                Some(SelComponent::Component(idx)) => {
                    if let Some(comp) = self
                        .character
                        .variants
                        .get_mut(self.sel_variant)
                        .unwrap()
                        .structure
                        .components
                        .get_mut(idx)
                    {
                        Some(details_panel::DetailsComponent::Component(comp))
                    } else {
                        None
                    }
                }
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
            let path_command = details_panel::show(
                ui,
                self.id,
                details_component,
                &self.sel_component,
                &comp_names,
                settings,
                self.structure_edit.snap_increment(),
                &mut self.modified,
            );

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
                &settings,
                focused,
                &mut self.modified,
            );
        });
        if !open && self.modified {
            self.try_close = true;
            open = true;
        }
        if self.try_close {
            let modal = egui_modal::Modal::new(ctx, format!("editor_confirm_close_{}", self.id));
            modal.show(|ui| {
                modal.title(ui, "Confirm Close");
                ui.horizontal(|ui| {
                    modal.icon(ui, egui_modal::Icon::Warning);
                    modal.body(
                        ui,
                        "There are unsaved changes in this character, save before closing?",
                    )
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                    if modal.button(ui, "Save").clicked() {
                        self.try_save = !self.save(library, false, project_modified);
                        open = self.try_save;
                    }
                    if modal.suggested_button(ui, "Cancel").clicked() {
                        self.try_close = false;
                        self.try_save = false;
                    }
                    if modal.caution_button(ui, "Discard").clicked() {
                        open = false;
                    }
                });
            });
            modal.open();
        }
        if self.try_save {
            let modal = egui_modal::Modal::new(ctx, format!("editor_confirm_save_{}", self.id));
            modal.show(|ui| {
                modal.title(ui, "Confirm Save");
                ui.horizontal(|ui| {
                    modal.icon(ui, egui_modal::Icon::Warning);
                    modal.body(
                        ui,
                        format!(
                            "A character definition with the name {} exists, overwrite?",
                            self.char_name
                        ),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                    if modal.button(ui, "Save").clicked() {
                        self.save(library, true, project_modified);
                        self.try_save = false;
                        open = !self.try_close;
                    }
                    if modal.suggested_button(ui, "Cancel").clicked() {
                        self.try_close = false;
                        self.try_save = false;
                    }
                    if self.try_close {
                        if modal.caution_button(ui, "Discard").clicked() {
                            open = false;
                        }
                    }
                });
            });
            modal.open();
        }
        open && !force_close
    }

    /// Saves the character to the library. Returns `false` without saving if the write would overwrite another character
    /// unless `force` is set
    fn save(
        &mut self,
        library: &mut CharLibrary,
        force: bool,
        project_modified: &mut bool,
    ) -> bool {
        if !force
            && library.contains_key(&self.char_name)
            && self
                .prev_name
                .as_ref()
                .map_or(true, |n| *n != self.char_name)
        {
            false
        } else {
            if let Some(pn) = self.prev_name.as_ref() {
                library.remove(pn);
            }
            library.insert(self.char_name.clone(), self.character.clone());
            self.prev_name = Some(self.char_name.clone());
            self.modified = false;
            *project_modified = true;
            true
        }
    }

    /// Sets the `to_top` flag
    pub fn to_top(&mut self, ctx: &egui::Context) {
        let gui_id = egui::Id::new(format!("editor_window_{}", self.id));
        ctx.move_to_top(egui::LayerId::new(egui::Order::Middle, gui_id));
    }

    /// Returns the character name
    pub fn char_name(&self) -> &str {
        self.char_name.as_str()
    }
}
