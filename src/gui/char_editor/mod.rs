mod comp_panel;
mod cond_panel;
mod details_panel;
mod structure_edit;
mod variant_panel;

use structure_edit::StructureEditor;

use crate::character::*;
use crate::settings::FileSettings;

/// Representation of a component selection used by component panel and details panel
#[derive(PartialEq)]
enum SelComponent {
    Component(usize),
    Next(usize),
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
    /// Flag to bring the window to the top of the stack on the next update
    to_top: bool,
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
            to_top: false,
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
            to_top: false,
        }
    }

    /// Renders the character editor window. This method calls a variety of functions to show all its sections:
    /// 
    /// - [comp_panel::show]
    /// - [details_panel::show]
    /// - [variant_panel::show]
    /// - [StructureEditor::show]
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        library: &mut CharLibrary,
        settings: &FileSettings,
    ) -> bool {
        let mut open = true;
        let mut force_close = false;
        let gui_id = egui::Id::new(format!("editor_window_{}", self.id));
        egui::Window::new(format!("Editing {}", self.char_name))
            .id(gui_id)
            .interactable(!self.try_save)
            .open(&mut open)
            .min_width(700.0)
            .min_height(700.0)
            .show(ctx, |ui| {
                if self.to_top {
                    ui.ctx()
                        .move_to_top(egui::LayerId::new(egui::Order::Middle, gui_id));
                    self.to_top = false;
                }
                egui::TopBottomPanel::top(format!("editor_top_panel_{}", self.id)).show_inside(
                    ui,
                    |ui| {
                        ui.horizontal(|ui| {
                            if ui.text_edit_singleline(&mut self.char_name).changed() {
                                self.modified = true;
                            };
                            let mut swap = None;
                            let mut delete = None;
                            ui.menu_button(
                                &self.character.variants.get(self.sel_variant).unwrap().tag,
                                |ui| {
                                    let num_variants = self.character.variants.len();
                                    egui::Grid::new(format!("variant_selector_{}", self.id))
                                        .num_columns(4)
                                        .min_col_width(20.0)
                                        .show(ui, |ui| {
                                            for (idx, var) in
                                                self.character.variants.iter().enumerate()
                                            {
                                                let first = idx == 0;
                                                let last = idx == num_variants - 1;
                                                if ui
                                                    .add_enabled(!first, egui::Button::new("^"))
                                                    .clicked()
                                                {
                                                    swap = Some((idx, idx - 1));
                                                }
                                                if ui
                                                    .add_enabled(!last, egui::Button::new("v"))
                                                    .clicked()
                                                {
                                                    swap = Some((idx, idx + 1));
                                                }
                                                if ui
                                                    .add_enabled(
                                                        num_variants > 1,
                                                        egui::Button::new("🗑"),
                                                    )
                                                    .clicked()
                                                {
                                                    delete = Some(idx);
                                                }
                                                if ui
                                                    .selectable_label(
                                                        idx == self.sel_variant,
                                                        &var.tag,
                                                    )
                                                    .clicked()
                                                {
                                                    self.sel_variant = idx;
                                                }
                                                ui.end_row();
                                            }
                                        });
                                },
                            );
                            if let Some((a, b)) = swap {
                                self.character.variants.swap(a, b);
                                self.sel_variant = b;
                            }
                            if let Some(idx) = delete {
                                self.character.variants.remove(idx);
                                self.sel_variant = 0.min(idx - 1)
                            }
                            ui.menu_button("⚙", |ui| {
                                variant_panel::show(
                                    ui,
                                    self.character.variants.get_mut(self.sel_variant).unwrap(),
                                    self.id,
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
                );

                egui::TopBottomPanel::bottom(format!("editor_bottom_{}", self.id))
                    .min_height(25.0)
                    .show_inside(ui, |ui| {
                        ui.allocate_space((0.0, 5.0).into());
                        ui.horizontal(|ui| {
                            if ui.button("Save").clicked() {
                                self.try_save = !self.save(library, false);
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
                details_panel::show(
                    ui,
                    self.id,
                    details_component,
                    &comp_names,
                    settings,
                    self.structure_edit.snap_increment(),
                );

                self.structure_edit.show(
                    ui,
                    comp_panel_cmd,
                    &mut self
                        .character
                        .variants
                        .get_mut(self.sel_variant)
                        .unwrap()
                        .structure,
                    &mut self.sel_component,
                    &settings,
                );
            });
        if !open && (self.modified || self.prev_name.is_none()) {
            self.try_save = !self.save(library, false);
            self.try_close = self.try_save;
            open = self.try_save;
        }
        if self.try_save {
            egui::Window::new("Confirm Save")
                .id(egui::Id::new(format!("editor_confirm_{}", self.id)))
                .show(ctx, |ui| {
                    ui.label(format!(
                        "A character definition with the name {} exists, overwrite?",
                        self.char_name
                    ));
                    ui.horizontal(|ui| {
                        if self.try_close {
                            if ui.button("Discard").clicked() {
                                open = false;
                            }
                        }
                        if ui.button("Cancel").clicked() {
                            self.try_close = false;
                            self.try_save = false;
                        }
                        if ui.button("Save").clicked() {
                            self.save(library, true);
                            self.try_save = false;
                            open = !self.try_close;
                        }
                    })
                });
        }
        open && !force_close
    }

    /// Saves the character to the library. Returns `false` without saving if the write would overwrite another character
    /// unless `force` is set
    fn save(&mut self, library: &mut CharLibrary, force: bool) -> bool {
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
            true
        }
    }

    /// Sets the `to_top` flag
    pub fn to_top(&mut self) {
        self.to_top = true;
    }

    /// Returns the character name
    pub fn char_name(&self) -> &str {
        self.char_name.as_str()
    }
}
